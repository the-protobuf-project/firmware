// rig.hpp: the device (the owner's App on a runner, over the simulated chip) and the host on one wire in memory, and a clock that a test moves.
#ifndef BLINK_TEST_RIG_HPP_
#define BLINK_TEST_RIG_HPP_

#include "app.hpp"
#include "gtest/gtest.h"
#include "host.hpp"
#include "link/drivers/memory/memory.hpp"
#include "tpp/hw_sim.hpp"

namespace blink_test {

inline constexpr std::uint32_t kLedPin = ::blink::kWiring[0].pin;  ///< The pin of the part "led", from the wiring file of the build.

/// True when the LED is lit, whatever its kind: the last colour of an RGB LED, else the level of its pin (the wiring of Blink is active high).
inline bool LedLit() {
  return tpp::fw::sim::rgb_written(kLedPin) ? tpp::fw::sim::rgb(kLedPin) != 0 : tpp::fw::sim::level(kLedPin) == 1;
}

/// The device and the host on one wire. The wire states a byte stream (ORDERED only), as a serial line does: the device's limits ask for that.
struct Rig {
  tpp::link::memory::Wire<244> wire{TPP_LINK_T_ORDERED};  ///< The wire.
  blink::v1::Store store;                                  ///< The memory of the device's link.
  tpp::fw::Runner runner;                                  ///< The runner of the device.
  App app;                                                 ///< The owner's application: the real one.
  tpp::link::Connection device;                            ///< The device's link.
  Host host;                                               ///< The host.
  std::uint64_t now = 1000;                                ///< The clock in milliseconds.

  /// A rig whose runner has these times. The simulated chip is not reset: the test says what state it is in (sim::reset, power_loss, warm_restart).
  explicit Rig(const tpp::fw::RunnerOptions& options = tpp::fw::RunnerOptions{}) : runner(options) {}
  /// Opens the device's end of the wire and binds the app to it and to the runner. Nothing has run: the life is Boot. False when any of it failed.
  bool Bind() {
    if (!wire.status() || !app.wire(runner)) return false;
    auto made = tpp::link::memory::Connect(store, wire.a(), blink::v1::LinkConfig());
    if (!made) return false;
    device = made.value();
    return app.bind(device, runner).ok();
  }
  /// Bind, then starts the runner (Boot, Check, LinkWait), then the host's end when with_host. Nothing is pumped yet.
  bool Start(bool with_host = true) {
    if (!Bind() || !runner.start(now).ok()) return false;
    return !with_host || host.Start(wire.b());
  }
  /// Runs the device's round and the host's pump one millisecond at a time until done() or ms have passed.
  template <class F>
  bool RunUntil(const F& done, std::uint32_t ms = 5000) {
    for (std::uint32_t i = 0; i < ms && !done(); ++i, ++now) {
      runner.run_due(now);
      host.pump(now);
    }
    return done();
  }
  /// Runs for ms milliseconds.
  void RunFor(std::uint32_t ms) {
    for (std::uint32_t i = 0; i < ms; ++i, ++now) {
      runner.run_due(now);
      host.pump(now);
    }
  }
  /// Runs until the session is open on both sides and the device serves.
  bool RunOpen() { return RunUntil([this] { return runner.life() == tpp::fw::Life::Running && host.opened; }); }
  /// Runs until the last call of the host has ended.
  bool RunAnswer() { return RunUntil([this] { return host.answer.done; }); }
  /// Closes both ends before the wire goes.
  ~Rig() {
    host.Close();
    device.close();
  }
};

/// The event counters of a link.
inline tpp_link_counters CountersOf(const tpp::link::Connection& c) {
  tpp_link_counters k{};
  k.struct_size = sizeof k;
  (void)c->counters(k);
  return k;
}

}  // namespace blink_test

#endif  // BLINK_TEST_RIG_HPP_
