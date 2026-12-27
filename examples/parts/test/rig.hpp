// rig.hpp: the device (the owner's App on a runner, over the simulated chip) and the host on one wire in memory, and a clock that a test moves.
#ifndef GADGET_TEST_RIG_HPP_
#define GADGET_TEST_RIG_HPP_

#include "app.hpp"
#include "gtest/gtest.h"
#include "host.hpp"
#include "link/drivers/memory/memory.hpp"
#include "tpp/hw_sim.hpp"
#include "tpp/hw_sim_analog.hpp"

namespace gadget_test {

inline constexpr std::uint32_t kButtonPin = ::gadget::kWiring[0].pin;  ///< The pin of the part "button", from firmware.yaml (through the generated table).
inline constexpr std::uint32_t kSensorPin = ::gadget::kWiring[1].pin;  ///< The pin of the part "sensor".
inline constexpr std::uint32_t kDimmerPin = ::gadget::kWiring[2].pin;  ///< The pin of the part "dimmer".

/// The device and the host on one wire. The wire states a byte stream (ORDERED only), as a serial line does: the device's limits ask for that.
struct Rig {
  tpp::link::memory::Wire<244> wire{TPP_LINK_T_ORDERED};  ///< The wire.
  gadget::v1::Store store;                                ///< The memory of the device's link.
  tpp::fw::Runner runner;                                 ///< The runner of the device.
  App app;                                                ///< The owner's application: the real one, on the GENERATED base.
  tpp::link::Connection device;                           ///< The device's link.
  Host host;                                              ///< The host.
  std::uint64_t now = 1000;                               ///< The clock in milliseconds.

  /// A rig whose runner has these times. The simulated chip is not reset: the test says what state it is in.
  explicit Rig(const tpp::fw::RunnerOptions& options = tpp::fw::RunnerOptions{}) : runner(options) {}
  /// Wires, boots, opens the device's end, binds and starts (Check, LinkWait); then the host's end. Nothing is pumped yet.
  bool Start() {
    if (!wire.status() || !app.wire(runner) || !runner.boot(now).ok()) return false;
    auto made = tpp::link::memory::Connect(store, wire.a(), gadget::v1::LinkConfig());
    if (!made) return false;
    device = made.value();
    return app.bind(device, runner).ok() && runner.start(now).ok() && host.Start(wire.b());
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
  /// Asks the device for its state over the link, as a computer does; done is false when no answer came. The tests are the same for an App in C++ and one in C
  /// (../../parts-c), so they never look at the owner's own variables.
  const Answer& State() {
    if (host.get(now).ok()) (void)RunAnswer();
    return host.answer;
  }
  /// Closes both ends before the wire goes.
  ~Rig() {
    host.Close();
    device.close();
  }
};

}  // namespace gadget_test

#endif  // GADGET_TEST_RIG_HPP_
