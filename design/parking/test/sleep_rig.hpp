// sleep_rig.hpp: a simulated chip whose deepest sleep ends in a restart (R20). A deep sleep here DESTROYS the application, the runner and the device's end of the wire, and
// keeps only what a real chip keeps: the retained block, the clock (it goes on) and the outside world (the host and the distances the parts see). Then it builds all
// of them again, as Boot does. Nothing here reads a real clock: time moves only when a test says so.
#ifndef TPP_FW_TEST_SLEEP_RIG_HPP_
#define TPP_FW_TEST_SLEEP_RIG_HPP_

#include <memory>
#include <vector>

#include "rig.hpp"

namespace tpp_fw_test {

/// What the two parts see: the world outside the chip, which a restart does not touch. Each part is given it again at every boot.
struct World {
  /// One level: the distance now, whether the part fails, and how often it was read in all (counted before each restart).
  struct Level {
    std::uint32_t mm = 1500;  ///< The distance; 1500 is far, so the level is free.
    bool fails = false;       ///< True: every read fails.
    std::size_t reads = 0;    ///< Reads of the parts that are gone.
  };
  Level upper, lower;  ///< The two levels.
};

/// Everything that exists only while the chip is awake. A deep sleep deletes it.
struct Awake {
  tpp::link::memory::Wire<244> wire;  ///< The wire to the host: the device's end goes with the chip.
  parking::v1::Store store;           ///< The memory of the device's link.
  tpp::fw::Runner runner;             ///< The runner.
  App app;                            ///< The owner's application.
  tpp::link::Connection device;       ///< The device's link.
  ~Awake() { device.close(); }
};

/// The chip, the gateway and the world. Awake after PowerOn and after every Wake.
class SleepRig {
 public:
  static constexpr std::uint64_t kWakeMs = 100;       ///< Time from the alarm to the first line of Boot: the clock goes on (R20 d); the alarm is due already.
  static constexpr std::uint64_t kDeepMinMs = 5000;   ///< A next alarm nearer than this is waited for awake, with the session open (deep_sleep_min_ms, a build value).
  static constexpr std::uint64_t kAwakeMs = 50;       ///< How long the chip stays awake after Boot, and after an alarm, so that the reports go.

  Host host;                       ///< The gateway; it keeps its reports across the sleeps.
  World world;                     ///< The distances of the parts.
  tpp::fw::RetainedBlock block;    ///< The retained block: the only memory of the chip that a deep sleep keeps.
  std::uint64_t now = 1000;        ///< The clock; the chip's first boot is at this time.
  std::size_t boots = 0;           ///< How many times the chip was built.
  std::size_t napped = 0;          ///< Waits for a near alarm, awake.
  std::vector<std::uint64_t> planned;   ///< For each deep sleep, the time of the alarm it slept for.
  std::vector<std::uint64_t> woke_at;   ///< For each boot, the clock at its first line.

  /// Power on: the retained block is blank (all zero), so it fails its check; builds the chip and stays awake kAwakeMs.
  bool PowerOn() {
    block = tpp::fw::RetainedBlock{};
    return Boot();
  }
  /// The world changes: the part of a level gives mm (or fails), now and at every later boot.
  void Set(bool upper, std::uint32_t mm, bool fails = false) {
    World::Level& l = upper ? world.upper : world.lower;
    l = World::Level{mm, fails, l.reads};
    if (awake_) Give(upper ? awake_->app.parts.upper : awake_->app.parts.lower, l);
  }
  /// The application, while awake.
  App& app() { return awake_->app; }
  /// True while the chip is built.
  bool awake() const { return awake_ != nullptr; }
  /// How many times the part of a level was read, in all boots.
  std::size_t reads(bool upper) const {
    const World::Level& l = upper ? world.upper : world.lower;
    return l.reads + (awake_ ? (upper ? awake_->app.parts.upper.reads() : awake_->app.parts.lower.reads()) : 0);
  }
  /// The runner of the awake chip (to ask what a start did).
  const tpp::fw::Runner& runner() const { return awake_->runner; }

  /// Awake: waits for the alarms that are near, then (when the next one is far) sleeps deep until it and wakes. False when the chip has no alarm at all.
  bool Cycle() {
    while (awake_->runner.next_alarm() != UINT64_MAX && awake_->runner.next_alarm() - now < kDeepMinMs) {
      RunTo(awake_->runner.next_alarm() + kAwakeMs);
      ++napped;
    }
    return Sleep() && Wake();
  }
  /// Cycles while the next alarm is due at or before t; then waits awake until t. Returns false when a boot failed.
  bool CycleTo(std::uint64_t t) {
    while (awake_->runner.next_alarm() <= t) {
      if (!Cycle()) return false;
    }
    RunTo(t);
    return true;
  }
  /// The device closes its session (R4), the runner saves the block, and everything of the chip is deleted. False when no alarm is armed.
  bool Sleep() {
    awake_->device->close(0, now);
    RunTo(now + 20);  // the CLOSE reaches the host
    const std::uint64_t due = awake_->runner.next_alarm();
    awake_->runner.save_retained(block);
    world.upper.reads += awake_->app.parts.upper.reads();
    world.lower.reads += awake_->app.parts.lower.reads();
    host.close();
    awake_.reset();
    planned.push_back(due);
    return due != UINT64_MAX;
  }
  /// The alarm rings: the clock is at the alarm plus kWakeMs, and Boot runs again.
  bool Wake() {
    now = planned.back() + kWakeMs;
    return Boot();
  }
  /// Runs the device's round and the host's pump until t, each at the time it asked for (as Rig::RunTo does).
  void RunTo(std::uint64_t t) {
    while (now < t) {
      const std::uint64_t next = std::min(awake_->runner.run_due(now), host.pump(now));
      now = std::min(std::max(next, now + 1), t);
    }
    awake_->runner.run_due(now);
    host.pump(now);
  }
  ~SleepRig() { host.close(); }

 private:
  /// Builds the chip again from the retained block: link, application, parts, runner start, a new session with the host; then kAwakeMs of rounds.
  bool Boot() {
    awake_ = std::make_unique<Awake>();
    Awake& a = *awake_;
    woke_at.push_back(now);
    ++boots;
    auto made = tpp::link::memory::Connect(a.store, a.wire.a(), parking::v1::LinkConfig());
    if (!a.wire.status() || !made) return false;
    a.device = made.value();
    if (!a.app.bind(a.device, a.runner)) return false;
    Give(a.app.parts.upper, world.upper);
    Give(a.app.parts.lower, world.lower);
    if (!a.runner.start_from(block, now).ok()) return false;
    host.opened = false;
    if (!host.Start(a.wire.b())) return false;
    for (int i = 0; i < 300 && !(a.device->state() == tpp::link::State::Open && host.opened); ++i, ++now) {  // the gateway is there: the session opens before the first alarm
      a.device.pump(now);
      host.pump(now);
    }
    if (!host.opened) return false;
    RunTo(now + kAwakeMs);
    return true;
  }
  /// The world gives the part its distance again.
  static void Give(tpp::fw::sim::ScriptedDistance& part, const World::Level& level) {
    if (level.fails) part.hold_failure();
    else part.hold(level.mm);
  }
  std::unique_ptr<Awake> awake_;  ///< The chip while awake; null while it sleeps.
};

/// The i-th report that the host got.
inline const pv::ReportBayRequest& Report(const SleepRig& r, std::size_t i) { return r.host.reports[i]; }

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_SLEEP_RIG_HPP_
