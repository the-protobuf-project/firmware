// rig.hpp: the device (the owner's App on a runner, over the simulated chip) and the host on one wire in memory, and a clock that a test moves.
#ifndef BUILDLIGHT_TEST_RIG_HPP_
#define BUILDLIGHT_TEST_RIG_HPP_

#include "app.hpp"
#include "gtest/gtest.h"
#include "host.hpp"
#include "link/drivers/memory/memory.hpp"
#include "tpp/hw_sim.hpp"

namespace buildlight_test {

inline constexpr std::uint32_t kLedPin = ::buildlight::kWiring[0].pin;  ///< The pin of the part "led", from the wiring file of the build.

// The phases, by the numbers of the proto.
inline constexpr int kRunning = buildlight_v1_Light_Phase_RUNNING;  ///< A build runs.
inline constexpr int kPassed = buildlight_v1_Light_Phase_PASSED;    ///< It passed.
inline constexpr int kFailed = buildlight_v1_Light_Phase_FAILED;    ///< It failed.
inline constexpr int kCleared = buildlight_v1_Light_Phase_CLEARED;  ///< Nothing is known.

// What the LED must send, as 0xRRGGBB.
inline constexpr std::uint32_t kDark = 0x000000;   ///< Nothing is known.
inline constexpr std::uint32_t kGreen = 0x001C00;  ///< Passed.
inline constexpr std::uint32_t kRed = 0x2C0000;    ///< Failed.
inline constexpr std::uint32_t kAlone = 0x060606;  ///< The device hears no computer.

/// The colour of the LED now.
inline std::uint32_t Led() { return tpp::fw::sim::rgb(kLedPin); }

/// The device and the host on one wire. The wire states a byte stream (ORDERED only), as a serial line does: the device's limits ask for that.
struct Rig {
  tpp::link::memory::Wire<244> wire{TPP_LINK_T_ORDERED};  ///< The wire.
  buildlight::v1::Store store;                                  ///< The memory of the device's link.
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
    auto made = tpp::link::memory::Connect(store, wire.a(), buildlight::v1::LinkConfig());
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
  /// Reports a phase and lets the change of colour end. False when it was not answered with Ok.
  bool Report(int phase, const char* build = "") {
    if (!host.report(phase, build, now).ok() || !RunAnswer() || host.answer.status != tpp::link::Rpc::Ok) return false;
    RunFor(1100);
    return true;
  }
  /// Closes both ends before the wire goes.
  ~Rig() {
    host.Close();
    device.close();
  }
};

}  // namespace buildlight_test

#endif  // BUILDLIGHT_TEST_RIG_HPP_
