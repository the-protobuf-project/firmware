// rig.hpp: the device and the host on one wire in memory, and a clock that a test moves.
#ifndef TPP_FW_TEST_RIG_HPP_
#define TPP_FW_TEST_RIG_HPP_

#include "app.hpp"
#include "blank.hpp"
#include "host.hpp"
#include "link/drivers/memory/memory.hpp"  // the program that starts the device chooses the transport
#include "sim/sim.hpp"

namespace tpp_fw_test {

/// The device (the owner's app on a runner), the host, and the wire between them. AppT is App or BlankApp.
template <class AppT>
struct Rig {
  tpp::link::memory::Wire<244> wire;       ///< The wire.
  blink::v1::Store store;                  ///< The memory of the device's link.
  tpp::fw::Runner runner;                  ///< The runner of the device.
  AppT app;                                ///< The owner's application.
  tpp::link::Connection device;            ///< The device's link.
  Host host;                               ///< The host.
  std::uint64_t now = 1000;                ///< The clock in milliseconds.
  tpp::link::Status started;               ///< The result of the runner's start.

  /// Wires the simulated board, opens both ends, binds the app and starts the runner. Nothing is pumped yet: no message has gone. False when any of it failed.
  bool Start() {
    tpp::fw::sim::reset();
    for (const tpp::fw::Wired& w : blink::v1::kWiring) tpp::fw::sim::wire(w.pin);
    if (!wire.status()) return false;
    auto made = tpp::link::memory::Connect(store, wire.a(), blink::v1::LinkConfig());
    if (!made) return false;
    device = made.value();
    if (!app.bind(device, runner)) return false;
    started = runner.start(now);
    return started.ok() && host.Start(wire.b());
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
  /// Runs one millisecond at a time until both the device's round and the host's pump say UINT64_MAX (only something from outside); false if that takes ms.
  bool RunIdle(std::uint32_t ms = 5000) {
    for (std::uint32_t i = 0; i < ms; ++i, ++now) {
      const std::uint64_t d = runner.run_due(now), h = host.pump(now);
      if (d == UINT64_MAX && h == UINT64_MAX) return true;
    }
    return false;
  }
  /// Runs until the session is open on both sides.
  bool RunOpen() { return RunUntil([this] { return device->state() == tpp::link::State::Open && host.opened; }); }
  /// Closes both ends before the wire goes.
  ~Rig() {
    host.Close();
    device.close();
  }
};

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_RIG_HPP_
