// rig.hpp: the device (the empty App with the standard service on a runner, over the simulated chip) and the host on one wire in memory, a clock that a test moves, and
// short ways to write a command.
#ifndef BENCH_TEST_RIG_HPP_
#define BENCH_TEST_RIG_HPP_

#include <initializer_list>
#include <memory>

#include "app.hpp"
#include "gtest/gtest.h"
#include "host.hpp"
#include "tpp/hw_sim.hpp"

namespace bench_test {

namespace sim = tpp::fw::sim;
inline constexpr std::int32_t kLedPin = static_cast<std::int32_t>(::bench::kWiring[0].pin);  ///< The pin of the part "led".
inline constexpr std::int32_t kFreePin = 4;                                                  ///< A pin of the board that nothing uses.

inline constexpr std::uint32_t kFrame = static_cast<std::uint32_t>(tpp::link::tx_bytes(::bench::kLimits));  ///< The largest frame: a packet of 244 with its check value, framed.

/// An empty command of this member (a tag of ExecuteCommandRequest).
inline Request Command(pb_size_t tag) {
  Request q = tpp_firmware_v1_ExecuteCommandRequest_init_zero;
  q.which_command = tag;
  return q;
}
/// pin_setup.
inline Request Setup(std::int32_t pin, tpp_firmware_v1_PinMode mode, tpp_firmware_v1_Level safe = tpp_firmware_v1_Level_LEVEL_UNSPECIFIED) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_pin_setup_tag);
  q.command.pin_setup.pin = pin;
  q.command.pin_setup.mode = mode;
  q.command.pin_setup.safe_level = safe;
  return q;
}
/// pin_write; hold_ms below 0 sends no hold.
inline Request Write(std::int32_t pin, bool high, std::int64_t hold_ms = -1) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_pin_write_tag);
  q.command.pin_write.pin = pin;
  q.command.pin_write.level = high ? tpp_firmware_v1_Level_LEVEL_HIGH : tpp_firmware_v1_Level_LEVEL_LOW;
  q.command.pin_write.has_hold = hold_ms >= 0;
  if (hold_ms >= 0) q.command.pin_write.hold = {hold_ms / 1000, static_cast<std::int32_t>(hold_ms % 1000) * 1000000};
  return q;
}
/// pin_read.
inline Request Read(std::int32_t pin) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_pin_read_tag);
  q.command.pin_read.pin = pin;
  return q;
}
/// pin_watch.
inline Request Watch(std::int32_t pin, bool on) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_pin_watch_tag);
  q.command.pin_watch.pin = pin;
  q.command.pin_watch.enabled = on;
  return q;
}
/// restart; delay_ms below 0 sends no delay.
inline Request Restart(std::int64_t delay_ms = -1) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_restart_tag);
  q.command.restart.has_delay = delay_ms >= 0;
  if (delay_ms >= 0) q.command.restart.delay = {delay_ms / 1000, static_cast<std::int32_t>(delay_ms % 1000) * 1000000};
  return q;
}

/// The device and the host on one wire. The wire states a byte stream (ORDERED only), as a serial line does.
struct Rig {
  tpp::link::memory::Wire<kFrame> wire{TPP_LINK_T_ORDERED};  ///< The wire.
  bench::Store store;                                      ///< The memory of the device's link.
  tpp::fw::Runner runner;                                  ///< The runner of the device.
  App app;                                                 ///< The application: the real, empty one.
  tpp::link::Connection device;                            ///< The device's link.
  Host host;                                               ///< The host.
  std::uint64_t now = 1000;                                ///< The clock in milliseconds.
  std::uint32_t restarts = sim::restart_requests();        ///< The restarts asked for before this run.

  /// Starts the device in the order of its entry, and the host. The simulated chip is not reset: the test says what state it is in.
  bool Start(tpp::fw::Reach reach = tpp::fw::Reach::Cable) {
    if (!wire.status() || !app.wire(runner) || !runner.boot(now)) return false;
    auto made = tpp::link::memory::Connect(store, wire.a(), bench::LinkConfig());
    if (!made) return false;
    device = made.value();
    return app.bind(device, runner, reach).ok() && runner.start(now).ok() && host.Start(wire.b());
  }
  /// Runs the device's round and the host's pump one millisecond at a time until done() or ms have passed.
  template <class F>
  bool RunUntil(const F& done, std::uint32_t ms = 5000) {
    for (std::uint32_t i = 0; i < ms && !done(); ++i, ++now) {
      if (sim::restart_requests() == restarts) runner.run_due(now);  // the chip has gone after a restart
      host.pump(now);
    }
    return done();
  }
  /// Runs for ms milliseconds.
  void RunFor(std::uint32_t ms) {
    (void)RunUntil([] { return false; }, ms);
  }
  /// Runs until the session is open on both sides and the event "started" has come.
  bool RunOpen() {
    return RunUntil([this] { return host.opened && host.count(tpp_firmware_v1_PublishEventRequest_started_tag) > 0; });
  }
  /// Sends a command, runs until it ends and gives the result. The test fails when it could not be sent, did not end, or ended with another status than Ok.
  const Response& Do(const Request& q) {
    EXPECT_TRUE(host.send(q, now).ok());
    EXPECT_TRUE(RunUntil([this] { return host.answer.done; }));
    EXPECT_EQ(host.answer.status, tpp::link::Rpc::Ok);
    return host.answer.value;
  }
  /// Closes both ends before the wire goes.
  ~Rig() {
    host.Close();
    device.close();
  }
};

/// A device on a new chip, with the session open.
inline std::unique_ptr<Rig> Open(tpp::fw::Reach reach = tpp::fw::Reach::Cable) {
  sim::reset();
  auto r = std::make_unique<Rig>();
  EXPECT_TRUE(r->Start(reach));
  EXPECT_TRUE(r->RunOpen());
  return r;
}

}  // namespace bench_test

#endif  // BENCH_TEST_RIG_HPP_
