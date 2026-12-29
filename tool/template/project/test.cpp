// @NAME@_test.cpp: your app on the simulated chip of this computer, and a host at the other end of a wire in memory. Yours to change; run it with: fw test
#include <cstring>
#include <optional>

#include "app.hpp"  // your app; it brings the messages that the next header needs

#include "@NAME@/v1/@CAMEL@Host.service.hpp"
#include "gtest/gtest.h"
#include "link/drivers/memory/memory.hpp"
#include "tpp/hw_sim.hpp"

namespace {
namespace host = @NAME@::v1::host_link;
using tpp::link::Rpc;

/// The sizes of the host's link.
constexpr tpp::link::Limits kHost{.max_packet = 244, .mtu = 244, .channels = @NAME@_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                  .tx_slots = 1, .max_calls = 2, .handlers = @NAME@_host_table::kRetired.size(), .stream = true, .stream_window = 0,
                                  .secure = @NAME@::v1::kLimits.secure};

/// The device and a host that calls it. Time is a number that the test moves.
struct Desk {
  tpp::link::memory::Wire<244> wire{TPP_LINK_T_ORDERED};  ///< A serial line, in memory.
  @NAME@::v1::Store device_store;                         ///< The memory of the device's link.
  tpp::link::Storage<kHost> host_store;                   ///< The memory of the host's link.
  tpp::fw::Runner runner;                                 ///< Runs the app.
  App app;                                                ///< Your app.
  tpp::fw::TransportChoice choice{tpp::fw::Transport::Wire};  ///< What use_bluetooth() changes. A device has it with enabled = switchable.
  tpp::link::Connection device, computer;                 ///< The two ends.
  std::optional<host::@CAMEL@> service;                   ///< What the host calls.
  tpp::link::Call call;                                   ///< The call that is on its way.
  tpp::link::Outcome<@NAME@::v1::Led> answer;             ///< The last answer.
  std::uint64_t now = 1000;                               ///< Milliseconds.

  /// Starts both ends and waits for the session.
  bool Start() {
    tpp::fw::sim::reset();
    if (!wire.status() || !app.wire(runner) || !runner.boot(now)) return false;
    auto made = tpp::link::memory::Connect(device_store, wire.a(), @NAME@::v1::LinkConfig());
    if (!made) return false;
    device = made.value();
    if (!app.bind(device, runner) || !runner.start(now)) return false;
    auto met = tpp::link::memory::Use(host_store, wire.b(), {.names = @NAME@_host_table::kNames, .schema_digest = @NAME@_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf},
                                                               .security = @NAME@::v1::LinkSecurity()});  // the same key as the device, when config/encryption.ini says yes
    if (!met) return false;
    computer = met.value();
    service.emplace(host::@CAMEL@::Use(computer, host::@CAMEL@::Codecs{}));
    return service->status().ok() && Run([this] { return runner.serving() && computer.open(); });
  }
  /// Lets the time pass until done(), at most five seconds.
  template <class F>
  bool Run(const F& done) {
    for (int i = 0; i < 5000 && !done(); ++i, ++now) {
      runner.run_due(now);
      computer.pump(now);
    }
    return done();
  }
  /// Switches the LED from the host and waits for the answer.
  bool Switch(bool on) {
    @NAME@::v1::SwitchLedRequest request = @NAME@_v1_SwitchLedRequest_init_zero;
    std::memcpy(request.name, "led", 4);
    request.on = on;
    bool done = false;
    auto sent = service->SwitchLed().Call(request, [&](const tpp::link::Outcome<@NAME@::v1::Led>& o) { answer = o; done = true; }, now);
    if (!sent) return false;
    call = std::move(sent.value());
    return Run([&] { return done; });
  }
  /// Both ends close before the wire goes.
  ~Desk() {
    computer.close();
    device.close();
  }
};

/// True when the LED is lit: the last colour of an RGB LED, or the level of a plain one.
bool Lit() {
  constexpr std::uint32_t kPin = @NAME@::kWiring[0].pin;
  return tpp::fw::sim::rgb_written(kPin) ? tpp::fw::sim::rgb(kPin) != 0 : tpp::fw::sim::level(kPin) == 1;
}
}  // namespace

TEST(@CAMEL@, AHostSwitchesTheLed) {
  Desk d;
  ASSERT_TRUE(d.Start());
  EXPECT_FALSE(Lit());
  for (const bool on : {true, false}) {
    ASSERT_TRUE(d.Switch(on));
    EXPECT_EQ(d.answer.status, Rpc::Ok);
    EXPECT_EQ(d.answer.value.on, on);
    EXPECT_EQ(Lit(), on);
  }
}
