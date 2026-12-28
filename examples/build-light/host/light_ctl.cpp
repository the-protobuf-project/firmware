// light_ctl: tries the light from a computer without a gateway. "light_ctl PORT get|running|passed|failed|clear [SECONDS]" opens the serial port, waits for Link's handshake,
// makes one call and prints one line, such as "light passed". The light shows a report only while it hears the computer, so the program stays for SECONDS after a
// report (5 when not given) and then leaves. Exit 0; 1 with one sentence on stderr when the port cannot be opened, nothing answers, or the call fails; 2 for a wrong call.
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <thread>

#include "buildlight.codec.hpp"
#include "buildlight/v1/BuildLightHost.service.hpp"
#include "link/drivers/serial/serial.hpp"
#include "tpp/firmware/app.hpp"  // NumberOf

namespace {
namespace hl = buildlight::v1::host_link;
using buildlight::v1::Light;
using Clock = std::chrono::steady_clock;

constexpr std::uint64_t kOpenWaitMs = 8000;  ///< How long the handshake may take (a board that resets on open needs a few seconds).
constexpr std::uint64_t kCallWaitMs = 3000;  ///< How long the call may take once the session is open.
constexpr unsigned long kMaxStay = 86400;    ///< The longest stay, in seconds: a day.

/// The words of the command line, at the number of their phase; 0 is get.
constexpr const char* kWords[] = {"get", "running", "passed", "failed", "clear"};

/// The sizes of the host's link: the table's channels, a stream line, one call at a time.
constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = buildlight_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                    .tx_slots = 1, .max_calls = 2, .handlers = buildlight_host_table::kRetired.size(), .stream = true, .stream_window = 0};

/// Milliseconds on a clock that only goes forward.
std::uint64_t Now() { return static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now().time_since_epoch()).count()); }

/// Prints one sentence to stderr and returns the failing exit code.
int Fail(const char* sentence) {
  std::fprintf(stderr, "light_ctl: %s\n", sentence);
  return 1;
}

/// The number of a word, or -1.
int PhaseOf(const char* word) {
  for (int i = 0; i < 5; ++i) {
    if (std::strcmp(word, kWords[i]) == 0) return i;
  }
  return -1;
}

/// What the call ended with.
struct Answer {
  bool done = false;                                    ///< The call ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How.
  int phase = 0;                                        ///< What the light shows.
};

/// Pumps the link until done() or for ms; what done() said.
template <class F>
bool PumpUntil(const tpp::link::Connection& conn, std::uint64_t ms, const F& done) {
  for (const std::uint64_t start = Now(); !done() && Now() - start < ms;) {
    conn.pump(Now());
    std::this_thread::sleep_for(std::chrono::milliseconds(1));
  }
  return done();
}
}  // namespace

/// Runs one command against the device on the port named by argv[1].
int main(int argc, char** argv) {
  const int phase = argc == 3 || argc == 4 ? PhaseOf(argv[2]) : -1;
  char* rest = nullptr;
  const unsigned long stay = argc == 4 ? std::strtoul(argv[3], &rest, 10) : phase > 0 ? 5 : 0;
  if (phase < 0 || stay > kMaxStay || (argc == 4 && (argv[3][0] < '0' || argv[3][0] > '9' || *rest != 0))) {
    std::fputs("usage: light_ctl PORT get|running|passed|failed|clear [SECONDS]   (SECONDS: how long the light goes on showing it, 5 when not given)\n", stderr);
    return 2;
  }
  static tpp::link::Storage<kLimits> store;
  const tpp::link::Config settings{.names = buildlight_host_table::kNames, .schema_digest = buildlight_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
  int os_error = 0;
  auto made = tpp::link::serial::Connect(store, argv[1], settings, tpp::link::serial::Options{.os_error = &os_error});
  if (!made) {
    std::fprintf(stderr, "light_ctl: cannot open the port %s (%s)\n", argv[1], os_error != 0 ? std::strerror(os_error) : "see the port's name and rights");
    return 1;
  }
  tpp::link::Connection conn = made.value();
  auto service = hl::BuildLight::Use(conn, hl::BuildLight::Codecs{});
  if (!service.status().ok()) return Fail("cannot use the BuildLight service on the link");
  bool opened = false;
  bool lost = false;
  conn->on_event([&opened, &lost](const tpp::link::Event& e) {
    opened = opened || e.code == tpp::link::Ev::Open;
    lost = lost || e.code == tpp::link::Ev::Lost;
  });
  if (!PumpUntil(conn, kOpenWaitMs, [&opened] { return opened; })) return Fail("nothing answered on the port: no Link handshake (is the device on, and is this its Link port?)");

  Answer answer;
  const auto take = [&answer](const tpp::link::Outcome<Light>& o) { answer = Answer{true, o.status, tpp::fw::NumberOf(o.value.phase)}; };
  tpp::link::Call call;
  const auto keep = [&call](auto made_call) {
    if (made_call) call = std::move(made_call.value());
    return made_call.status().ok();
  };
  bool sent = false;
  if (phase == 0) {
    buildlight::v1::GetLightRequest request = buildlight_v1_GetLightRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    sent = keep(service.GetLight().Call(request, take, Now()));
  } else {
    buildlight::v1::ReportBuildRequest request = buildlight_v1_ReportBuildRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    std::memcpy(request.build, "light_ctl", 10);
    request.phase = static_cast<buildlight_v1_Light_Phase>(phase);
    sent = keep(service.ReportBuild().Call(request, take, Now()));
  }
  if (!sent) return Fail("the call could not be sent");
  if (!PumpUntil(conn, kCallWaitMs, [&answer] { return answer.done; })) return Fail("the device did not answer the call in time");
  if (answer.status != tpp::link::Rpc::Ok) return Fail("the device refused or failed the call");
  std::printf("light %s\n", answer.phase == 4 ? "cleared" : answer.phase > 0 && answer.phase < 4 ? kWords[answer.phase] : "unknown");
  std::fflush(stdout);
  if (PumpUntil(conn, stay * 1000, [&lost] { return lost; })) return Fail("the device is gone");
  conn.close();
  return 0;
}
