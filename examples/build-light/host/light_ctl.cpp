// light_ctl: tries the light from a computer without a gateway. "light_ctl PORT get|running|passed|failed|clear [SECONDS]", or "light_ctl PORT color HUE
// [SATURATION BRIGHTNESS [SECONDS]]", opens the serial port, waits for Link's handshake, makes one call and prints one line, such as "light passed" or "light color 200 100 60". The light shows what it was told only while it hears the computer, so the program stays for SECONDS
// after it (5 when not given) and then leaves. Exit 0; 1 with one sentence on stderr when the port cannot be opened, nothing answers, or the call fails; 2 for a wrong call.
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <thread>

#include "buildlight.codec.hpp"
#include "buildlight/v1/BuildLightHost.service.hpp"
#include "link/drivers/serial/serial.hpp"
#include "link_key.hpp"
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

/// The number that text is, or -1 when it is none or more than most.
long NumberIn(const char* text, unsigned long most) {
  char* rest = nullptr;
  const unsigned long number = text[0] >= '0' && text[0] <= '9' ? std::strtoul(text, &rest, 10) : most + 1;
  return number <= most && *rest == 0 ? static_cast<long>(number) : -1;
}

/// What the command line asks for.
struct Wish {
  int phase = -1;                                                            ///< The phase to report; 0: only look; -1: a wrong command line.
  bool chosen = false;                                                       ///< Show color instead.
  buildlight_v1_Light_Color color = buildlight_v1_Light_Color_init_zero;  ///< The color.
  long stay = 0;                                                             ///< How long to stay, in seconds.
};

/// Reads the command line.
Wish Read(int argc, char** argv) {
  Wish wish;
  if (argc >= 4 && argc <= 7 && argc != 5 && std::strcmp(argv[2], "color") == 0) {
    const long hue = NumberIn(argv[3], 359), saturation = argc > 5 ? NumberIn(argv[4], 100) : 100, brightness = argc > 5 ? NumberIn(argv[5], 100) : 100;
    wish.stay = argc == 7 ? NumberIn(argv[6], kMaxStay) : 5;
    wish.chosen = true;
    wish.color = {static_cast<std::int32_t>(hue), static_cast<std::int32_t>(saturation), static_cast<std::int32_t>(brightness)};
    wish.phase = hue < 0 || saturation < 0 || brightness < 0 || wish.stay < 0 ? -1 : 0;
  } else if (argc == 3 || argc == 4) {
    wish.phase = PhaseOf(argv[2]);
    wish.stay = argc == 4 ? NumberIn(argv[3], kMaxStay) : wish.phase > 0 ? 5 : 0;
    if (wish.stay < 0) wish.phase = -1;
  }
  return wish;
}

/// What the call ended with.
struct Answer {
  bool done = false;                                    ///< The call ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How.
  int phase = 0;                                        ///< The phase that the light shows.
  bool chosen = false;                                  ///< It shows color instead.
  buildlight_v1_Light_Color color{};                    ///< The color that a person chose.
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
  static light_ctl::Key key;  // it must outlive the link
  key = light_ctl::TakeKey(argc, argv);
  if (key.wrong != nullptr) {
    std::fprintf(stderr, "light_ctl: %s\n", key.wrong);
    return 2;
  }
  const Wish wish = Read(argc, argv);
  if (wish.phase < 0) {
    std::fputs("usage: light_ctl PORT get|running|passed|failed|clear [SECONDS]\n"
               "       light_ctl PORT color HUE [SATURATION BRIGHTNESS [SECONDS]]   (HUE 0 to 359: 0 red, 120 green, 240 blue; the others 0 to 100, 100 when not given)\n"
               "SECONDS: how long the light goes on showing it, 5 when not given\n"
               "--key-file PATH [--key-id N]: for a device with encryption: the file that \"fw key new\" wrote, and the number of the key (1 when not given)\n", stderr);
    return 2;
  }
  const tpp::link::Config settings{.names = buildlight_host_table::kNames, .schema_digest = buildlight_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
  int os_error = 0;
  auto made = light_ctl::Open<kLimits>(argv[1], settings, key, os_error);
  if (!made) {
    std::fprintf(stderr, "light_ctl: cannot open the port %s (%s)\n", argv[1], os_error != 0 ? std::strerror(os_error) : "see the port's name and rights");
    return 1;
  }
  tpp::link::Connection conn = made.value();
  auto service = hl::BuildLight::Use(conn, hl::BuildLight::Codecs{});
  if (!service.status().ok()) return Fail("cannot use the BuildLight service on the link");
  bool opened = false;
  bool lost = false;
  const char* closed = nullptr;
  conn->on_event([&opened, &lost, &closed](const tpp::link::Event& e) {
    if (closed == nullptr) closed = light_ctl::WhyClosed(e);
    opened = opened || e.code == tpp::link::Ev::Open;
    lost = lost || e.code == tpp::link::Ev::Lost;
  });
  if (!PumpUntil(conn, kOpenWaitMs, [&opened, &closed] { return opened || closed != nullptr; }) || !opened) {
    return Fail(closed != nullptr ? closed : "nothing answered on the port: no Link handshake (is the device on, is this its Link port, and does it have encryption?)");
  }

  Answer answer;
  const auto take = [&answer](const tpp::link::Outcome<Light>& o) { answer = Answer{true, o.status, tpp::fw::NumberOf(o.value.phase), o.value.has_color, o.value.color}; };
  tpp::link::Call call;
  const auto keep = [&call](auto made_call) {
    if (made_call) call = std::move(made_call.value());
    return made_call.status().ok();
  };
  bool sent = false;
  if (wish.chosen) {
    buildlight::v1::ShowColorRequest request = buildlight_v1_ShowColorRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    request.has_color = true;
    request.color = wish.color;
    sent = keep(service.ShowColor().Call(request, take, Now()));
  } else if (wish.phase == 0) {
    buildlight::v1::GetLightRequest request = buildlight_v1_GetLightRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    sent = keep(service.GetLight().Call(request, take, Now()));
  } else {
    buildlight::v1::ReportBuildRequest request = buildlight_v1_ReportBuildRequest_init_zero;
    std::memcpy(request.name, "light", 6);
    std::memcpy(request.build, "light_ctl", 10);
    request.phase = static_cast<buildlight_v1_Light_Phase>(wish.phase);
    sent = keep(service.ReportBuild().Call(request, take, Now()));
  }
  if (!sent) return Fail("the call could not be sent");
  if (!PumpUntil(conn, kCallWaitMs, [&answer] { return answer.done; })) return Fail("the device did not answer the call in time");
  if (answer.status != tpp::link::Rpc::Ok) return Fail("the device refused or failed the call");
  if (answer.chosen) std::printf("light color %d %d %d\n", static_cast<int>(answer.color.hue_degrees), static_cast<int>(answer.color.saturation_percent), static_cast<int>(answer.color.brightness_percent));
  else std::printf("light %s\n", answer.phase == 4 ? "cleared" : answer.phase > 0 && answer.phase < 4 ? kWords[answer.phase] : "unknown");
  std::fflush(stdout);
  if (PumpUntil(conn, static_cast<std::uint64_t>(wish.stay) * 1000, [&lost] { return lost; })) return Fail("the device is gone");
  conn.close();
  return 0;
}
