// rig.hpp: the device and the host on one wire in memory, and the clock that the test owns: nothing here reads a real clock, time moves only when a test says so.
#ifndef TPP_FW_TEST_RIG_HPP_
#define TPP_FW_TEST_RIG_HPP_

#include <algorithm>

#include "host.hpp"
#include "link/drivers/memory/memory.hpp"  // the program that starts the device chooses the transport
#include "parking.hpp"                       // the owner's app

namespace tpp_fw_test {

/// The device (the owner's app on a runner), the host, and the wire between them.
struct Rig {
  tpp::link::memory::Wire<244> wire;  ///< The wire.
  parking::v1::Store store;           ///< The memory of the device's link.
  tpp::fw::Runner runner;             ///< The runner of the device.
  App app;                            ///< The owner's application.
  tpp::link::Connection device;       ///< The device's link.
  Host host;                          ///< The host.
  std::uint64_t now = 1000;           ///< The clock in milliseconds. The device starts at this time.

  /// Opens both ends, binds the app and starts the runner. Nothing is pumped yet: no message has gone. False when any of it failed.
  bool Start() {
    if (!wire.status()) return false;
    auto made = tpp::link::memory::Connect(store, wire.a(), parking::v1::LinkConfig());
    if (!made) return false;
    device = made.value();
    if (!app.bind(device, runner)) return false;
    return runner.start(now).ok() && host.Start(wire.b());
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
  /// Moves the clock to t and runs every round that falls due on the way, each at the time it asked for (a quiet link is crossed in a few rounds), then one at t.
  void RunTo(std::uint64_t t) {
    while (now < t) {
      const std::uint64_t next = std::min(runner.run_due(now), host.pump(now));
      now = std::min(std::max(next, now + 1), t);
    }
    runner.run_due(now);
    host.pump(now);
  }
  /// Runs until the session is open on both sides.
  bool RunOpen() { return RunUntil([this] { return device->state() == tpp::link::State::Open && host.opened; }); }
  /// The host closes the session and opens a new one over the same wire (the wire is never closed): true when both sides are Open again.
  bool Reopen() {
    const std::uint32_t before = host.opens;
    if (!host.end_session(now).ok()) return false;
    RunTo(now + 200);  // the CLOSE reaches the device, which loses its session
    if (device->state() == tpp::link::State::Open || !host.begin_session(host.opens + 1000, now).ok()) return false;
    return RunUntil([this, before] { return device->state() == tpp::link::State::Open && host.opens > before; });
  }
  /// Calls GetBay and runs until the answer is there; false when it did not come.
  bool GetBay(const char* name = "bay") {
    return host.get_bay(name, now).ok() && RunUntil([this] { return host.bay_answer.done; }, 1000);
  }
  /// Calls ExecuteCommand and runs until the answer is there; false when it did not come.
  bool Command(const CommandRequest& request) {
    return host.command(request, now).ok() && RunUntil([this] { return host.command_answer.done; }, 1000);
  }
  /// Closes both ends before the wire goes.
  ~Rig() {
    host.close();
    device.close();
  }
};

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_RIG_HPP_
