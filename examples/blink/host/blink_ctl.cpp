// blink_ctl: the computer's end of Blink, a stand-in for the later fwctl. "blink_ctl PORT get|on|off" opens the serial port, waits for Link's handshake (an
// ESP32 may print boot text first and may reset when the port opens), calls GetLed or SwitchLed with a deadline and prints one line: "led on" or "led off".
// Exit 0 on success; 1 with one sentence on stderr when the port cannot be opened, nothing answers, or the call fails; 2 for a wrong call.
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <optional>
#include <thread>

#include "blink.codec.hpp"
#include "blink/v1/BlinkHost.service.hpp"
#include "link/drivers/serial/serial.hpp"

namespace {
namespace hl = blink::v1::host_link;
using Clock = std::chrono::steady_clock;

constexpr std::uint64_t kOpenWaitMs = 8000;  ///< How long the handshake may take (a board that resets on open needs a few seconds).
constexpr std::uint64_t kCallWaitMs = 3000;  ///< How long the call may take once the session is open.

/// The sizes of the host's link: the table's channels, a stream line, one call at a time.
constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = blink_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                    .tx_slots = 1, .max_calls = 2, .handlers = blink_host_table::kRetired.size(), .stream = true, .stream_window = 0};

/// Milliseconds on a clock that only goes forward.
std::uint64_t Now() { return static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now().time_since_epoch()).count()); }

/// Prints one sentence to stderr and returns the failing exit code.
int Fail(const char* sentence) {
  std::fprintf(stderr, "blink_ctl: %s\n", sentence);
  return 1;
}

/// What the call ended with.
struct Answer {
  bool done = false;                                    ///< The call ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How.
  bool on = false;                                      ///< The LED in the reply.
};
}  // namespace

/// Runs one command against the device on the port named by argv[1].
int main(int argc, char** argv) {
  if (argc != 3 || (std::strcmp(argv[2], "get") != 0 && std::strcmp(argv[2], "on") != 0 && std::strcmp(argv[2], "off") != 0)) {
    std::fputs("usage: blink_ctl PORT get|on|off\n", stderr);
    return 2;
  }
  const bool get = std::strcmp(argv[2], "get") == 0;
  static tpp::link::Storage<kLimits> store;
  const tpp::link::Config settings{.names = blink_host_table::kNames, .schema_digest = blink_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
  int os_error = 0;
  auto made = tpp::link::serial::Connect(store, argv[1], settings, tpp::link::serial::Options{.os_error = &os_error});
  if (!made) {
    std::fprintf(stderr, "blink_ctl: cannot open the port %s (%s)\n", argv[1], os_error != 0 ? std::strerror(os_error) : "see the port's name and rights");
    return 1;
  }
  tpp::link::Connection conn = made.value();
  auto service = hl::Blink::Use(conn, hl::Blink::Codecs{});
  if (!service.status().ok()) return Fail("cannot use the Blink service on the link");
  bool opened = false;
  conn->on_event([&opened](const tpp::link::Event& e) { opened = opened || e.code == tpp::link::Ev::Open; });

  const std::uint64_t start = Now();
  while (!opened && Now() - start < kOpenWaitMs) {
    conn.pump(Now());
    std::this_thread::sleep_for(std::chrono::milliseconds(1));
  }
  if (!opened) return Fail("nothing answered on the port: no Link handshake (is the device on, and is this its Link port?)");

  Answer answer;
  auto take = [&answer](const tpp::link::Outcome<blink::v1::Led>& o) {
    answer.done = true;
    answer.status = o.status;
    answer.on = o.value.on;
  };
  tpp::link::Call call;
  tpp::link::Status sent = tpp::link::Status(tpp::link::Status::Ok);
  if (get) {
    blink::v1::GetLedRequest request = blink_v1_GetLedRequest_init_zero;
    std::memcpy(request.name, "led", 4);
    auto c = service.GetLed().Call(request, take, Now());
    sent = c.status();
    if (c) call = std::move(c.value());
  } else {
    blink::v1::SwitchLedRequest request = blink_v1_SwitchLedRequest_init_zero;
    std::memcpy(request.name, "led", 4);
    request.on = std::strcmp(argv[2], "on") == 0;
    auto c = service.SwitchLed().Call(request, take, Now());
    sent = c.status();
    if (c) call = std::move(c.value());
  }
  if (!sent.ok()) return Fail("the call could not be sent");
  const std::uint64_t sent_at = Now();
  while (!answer.done && Now() - sent_at < kCallWaitMs) {
    conn.pump(Now());
    std::this_thread::sleep_for(std::chrono::milliseconds(1));
  }
  if (!answer.done) return Fail("the device did not answer the call in time");
  if (answer.status != tpp::link::Rpc::Ok) return Fail("the device refused or failed the call");
  std::printf("led %s\n", answer.on ? "on" : "off");
  conn.close();
  return 0;
}
