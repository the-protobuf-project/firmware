// device_link.cpp: see device_link.hpp.
#include "device_link.hpp"

#include <sys/stat.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <optional>
#include <thread>
#include <utility>

#include "buildlight.codec.hpp"
#include "buildlight/v1/BuildLightHost.service.hpp"
#include "link/drivers/serial/serial.hpp"
#include "tpp/firmware/app.hpp"  // NumberOf

namespace {
namespace hl = buildlight::v1::host_link;
using buildlight::v1::Light;
using Clock = std::chrono::steady_clock;
constexpr std::uint64_t kSessionWaitMs = 3000;  ///< How long a call waits for a session before it answers Unavailable.
constexpr std::uint64_t kAnswerWaitMs = 6000;   ///< A little more than Link's own deadline of the methods (5 s), which normally ends the call.
constexpr std::uint64_t kLookMs = 500;          ///< Between two looks at the port.
constexpr std::uint64_t kPingMs = 2000;         ///< Between two questions whether the board is there.
constexpr std::uint64_t kStuckMs = 15000;       ///< A port with no session for so long is closed and opened again.

/// The sizes of the link: a serial line is a stream.
constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = buildlight_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                    .tx_slots = 1, .max_calls = 2, .handlers = buildlight_host_table::kRetired.size(), .stream = true, .stream_window = 0};

/// Milliseconds on a clock that only goes forward.
std::uint64_t Now() { return static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now().time_since_epoch()).count()); }
}  // namespace

/// The state behind DeviceLink. mu guards all of it: Link has no locks of its own.
struct DeviceLink::Impl {
  std::string path;                   ///< The port.
  std::mutex mu;                      ///< Held for one pump, never while sleeping.
  std::mutex one_call;                ///< One call at a time.
  tpp::link::Storage<kLimits> store;  ///< The memory of the link.
  tpp::link::Connection conn;         ///< The link, while the port is open.
  std::optional<hl::BuildLight> service;  ///< The generated client; set while the port is open.
  tpp::link::Call call;               ///< The call in flight. Close drops it before the link goes.
  std::uint32_t opens = 0;            ///< How often the port was opened: a call belongs to one of them.
  struct stat port{};                 ///< Which device the path was when it was opened.
  std::uint64_t alive_at = 0;         ///< When a session was last open.
  std::uint64_t ping_at = 0;          ///< When the next question is due.
  bool there = false;                 ///< The light was there at the last look.
  std::atomic<bool> stop{false};      ///< Ends the thread.
  std::thread thread;                 ///< Keeps the link alive.

  /// Opens the port when it is there. A port that is not there yet is no error: the next look tries again.
  void Open() {
    if (stat(path.c_str(), &port) != 0) return;
    const tpp::link::Config settings{.names = buildlight_host_table::kNames, .schema_digest = buildlight_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
    auto made = tpp::link::serial::Connect(store, path.c_str(), settings);
    if (!made) return;
    conn = made.value();
    service.emplace(hl::BuildLight::Use(conn, hl::BuildLight::Codecs{}));
    ++opens;
    alive_at = ping_at = Now();
  }

  /// Closes the port. The call goes first: a handle of an old link must not touch a new one in the same memory.
  void Close() {
    call = tpp::link::Call{};
    conn.close();
    service.reset();
  }

  /// True when the path names no device now, or another one than was opened: the board was unplugged. Reading does not tell: a serial line that is gone reads as silence.
  bool Unplugged() const {
    struct stat now{};
    return stat(path.c_str(), &now) != 0 || now.st_dev != port.st_dev || now.st_ino != port.st_ino || now.st_rdev != port.st_rdev;
  }

  /// Looks after the port, twice a second.
  void Look() {
    const std::uint64_t now = Now();
    if (service && (Unplugged() || now - alive_at > kStuckMs)) Close();
    if (!service) Open();
    const bool open = service && conn->state() == tpp::link::State::Open;
    if (open) alive_at = now;
    if (open && now >= ping_at) {  // Link ends the session when the board does not answer, and then shakes hands again
      ping_at = now + kPingMs;
      (void)conn->ping([](tpp::link::Rpc) {}, now);
    }
    if (open != there) std::fprintf(stderr, "light_gateway: the light is %s\n", open ? "there" : "gone");
    there = open;
  }

  /// Runs one call: start sends it with the callback that it is given.
  template <class Start>
  LightAnswer Run(Start start) {
    const std::lock_guard<std::mutex> turn(one_call);
    LightAnswer answer;
    bool done = false;
    const auto take = [&answer, &done](const tpp::link::Outcome<Light>& o) {
      answer.code = static_cast<unsigned>(o.status);
      answer.phase = tpp::fw::NumberOf(o.value.phase);
      answer.build = o.value.build;
      answer.chosen = o.value.has_color;
      answer.hue = o.value.color.hue_degrees;
      answer.saturation = o.value.color.saturation_percent;
      answer.brightness = o.value.color.brightness_percent;
      done = true;
    };
    std::uint32_t sent = 0;  // the opening of the port that the call went out on
    for (std::uint64_t until = Now() + kSessionWaitMs; Now() < until;) {
      {
        const std::lock_guard<std::mutex> hold(mu);
        if (sent != 0 && (!service || sent != opens)) return LightAnswer{};  // the port was closed: the call is gone with that link
        if (sent == 0 && service && conn->state() == tpp::link::State::Open) {
          auto started = start(*service, take);
          if (!started) return answer;
          call = std::move(started.value());
          sent = opens;
          until = Now() + kAnswerWaitMs;
        }
        if (service) conn.pump(Now());
        if (done) return answer;
      }
      std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    const std::lock_guard<std::mutex> hold(mu);
    call = tpp::link::Call{};  // cancels a call that is still running, under the lock, before take's captures end
    if (sent != 0) answer.code = 4;  // DeadlineExceeded
    return answer;
  }
};

DeviceLink::DeviceLink(const std::string& path) : impl_(std::make_unique<Impl>()) {
  Impl& d = *impl_;
  d.path = path;
  d.thread = std::thread([&d] {
    for (std::uint64_t look_at = 0; !d.stop;) {
      {
        const std::lock_guard<std::mutex> hold(d.mu);
        if (Now() >= look_at) {
          d.Look();
          look_at = Now() + kLookMs;
        }
        if (d.service) d.conn.pump(Now());
      }
      std::this_thread::sleep_for(std::chrono::milliseconds(2));
    }
  });
}

DeviceLink::~DeviceLink() {
  impl_->stop = true;
  impl_->thread.join();
  impl_->Close();
}

LightAnswer DeviceLink::GetLight() {
  return impl_->Run([](hl::BuildLight& service, const auto& take) {
    buildlight::v1::GetLightRequest request = buildlight_v1_GetLightRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    return service.GetLight().Call(request, take, Now());
  });
}

LightAnswer DeviceLink::ReportBuild(int phase, const std::string& build) {
  return impl_->Run([phase, &build](hl::BuildLight& service, const auto& take) {
    buildlight::v1::ReportBuildRequest request = buildlight_v1_ReportBuildRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    std::memcpy(request.build, build.c_str(), std::min(build.size(), sizeof request.build - 1));
    request.phase = static_cast<buildlight_v1_Light_Phase>(phase);
    return service.ReportBuild().Call(request, take, Now());
  });
}

LightAnswer DeviceLink::ShowColor(int hue, int saturation, int brightness) {
  return impl_->Run([hue, saturation, brightness](hl::BuildLight& service, const auto& take) {
    buildlight::v1::ShowColorRequest request = buildlight_v1_ShowColorRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    request.has_color = true;
    request.color = {hue, saturation, brightness};
    return service.ShowColor().Call(request, take, Now());
  });
}
