// device_link.cpp: see device_link.hpp. The transport is chosen in Open and nowhere else: everything after it works on a Connection.
#include "device_link.hpp"

#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <mutex>
#include <optional>
#include <thread>
#include <utility>

#include "blink.codec.hpp"
#include "blink/v1/BlinkHost.service.hpp"
#include "link/drivers/serial/serial.hpp"
#include "link/drivers/udp/udp.hpp"

namespace {
namespace hl = blink::v1::host_link;
using Clock = std::chrono::steady_clock;
constexpr std::uint64_t kSessionWaitMs = 3000;  ///< How long a call waits for a session before it answers Unavailable.
constexpr std::uint64_t kAnswerWaitMs = 6000;   ///< A little more than Link's own deadline of the methods (5 s), which normally ends the call.

/// The sizes of the link: the same for both transports. A serial line needs .stream; UDP does not use it.
constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = blink_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                    .tx_slots = 1, .max_calls = 2, .handlers = blink_host_table::kRetired.size(), .stream = true, .stream_window = 0};

/// Milliseconds on a clock that only goes forward.
std::uint64_t Now() { return static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now().time_since_epoch()).count()); }
}  // namespace

/// The state behind DeviceLink. mu guards all of it: Link has no locks of its own.
struct DeviceLink::Impl {
  std::mutex mu;                               ///< Held for one pump, never while sleeping.
  std::mutex one_call;                         ///< One call at a time.
  tpp::link::Storage<kLimits> store;           ///< The memory of the link.
  tpp::link::Connection conn;                  ///< The link, after Open.
  std::optional<hl::Blink> service;            ///< The generated client of the service, after Open.
  std::atomic<bool> stop{false};               ///< Ends the thread.
  std::thread pump;                            ///< Keeps the link alive.

  /// Moves bytes once.
  void Pump() {
    const std::lock_guard<std::mutex> hold(mu);
    conn.pump(Now());
  }

  /// Runs one call: start sends it with the callback that it is given.
  template <class Start>
  DeviceAnswer Run(Start start) {
    const std::lock_guard<std::mutex> turn(one_call);
    DeviceAnswer answer;
    bool done = false;
    const auto take = [&answer, &done](const tpp::link::Outcome<blink::v1::Led>& o) {
      answer.code = static_cast<unsigned>(o.status);
      answer.on = o.value.on;
      done = true;
    };
    tpp::link::Call call;
    bool sent = false;
    std::uint64_t until = Now() + kSessionWaitMs;
    while (Now() < until) {
      {
        const std::lock_guard<std::mutex> hold(mu);
        if (!sent && conn->state() == tpp::link::State::Open) {
          auto started = start(*service, take);
          if (!started) return answer;
          call = std::move(started.value());
          sent = true;
          until = Now() + kAnswerWaitMs;
        }
        conn.pump(Now());
        if (done) return answer;
      }
      std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    const std::lock_guard<std::mutex> hold(mu);
    call = tpp::link::Call();  // cancels a call that is still running, under the lock, before take's captures end
    if (!done && sent) answer.code = 4;  // DeadlineExceeded
    return answer;
  }
};

DeviceLink::DeviceLink() : impl_(std::make_unique<Impl>()) {}

DeviceLink::~DeviceLink() {
  impl_->stop = true;
  if (impl_->pump.joinable()) impl_->pump.join();
}

std::string DeviceLink::Open(const std::string& target) {
  Impl& d = *impl_;
  const tpp::link::Config settings{.names = blink_host_table::kNames, .schema_digest = blink_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
  if (target.rfind("serial:", 0) == 0) {
    auto made = tpp::link::serial::Connect(d.store, target.c_str() + 7, settings);
    if (!made) return "cannot open the serial port of " + target;
    d.conn = made.value();
  } else if (target.rfind("udp:", 0) == 0) {
    char* rest = nullptr;
    const unsigned long port = std::strtoul(target.c_str() + 4, &rest, 10);
    if (port == 0 || port > 65535 || *rest != ':') return "want udp:LOCAL_PORT:DEVICE_IP:DEVICE_PORT, got " + target;
    auto made = tpp::link::udp::Connect(d.store, rest + 1, settings, tpp::link::udp::Options{.bind_port = static_cast<std::uint16_t>(port)});
    if (!made) return "cannot open the UDP socket of " + target;
    d.conn = made.value();
  } else {
    return "the target starts with serial: or udp:, got " + target;
  }
  d.service.emplace(hl::Blink::Use(d.conn, hl::Blink::Codecs{}));
  if (!d.service->status().ok()) return "cannot use the Blink service on the link";
  d.pump = std::thread([&d] {
    while (!d.stop) {
      d.Pump();
      std::this_thread::sleep_for(std::chrono::milliseconds(2));
    }
  });
  return "";
}

DeviceAnswer DeviceLink::GetLed() {
  return impl_->Run([](hl::Blink& service, const auto& take) {
    blink::v1::GetLedRequest request = blink_v1_GetLedRequest_init_zero;
    std::memcpy(request.name, "led", 4);
    return service.GetLed().Call(request, take, Now());
  });
}

DeviceAnswer DeviceLink::SwitchLed(bool on) {
  return impl_->Run([on](hl::Blink& service, const auto& take) {
    blink::v1::SwitchLedRequest request = blink_v1_SwitchLedRequest_init_zero;
    std::memcpy(request.name, "led", 4);
    request.on = on;
    return service.SwitchLed().Call(request, take, Now());
  });
}
