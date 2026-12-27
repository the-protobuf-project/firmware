// parking.hpp: ALL the code the owner writes for the parking sensor.
#pragma once

#include <algorithm>
#include <cstdint>
#include <cstring>

#include "fw/decider.hpp"
#include "parking.app.hpp"

/// The owner's application: it measures both levels on an alarm, decides, reports a change, and answers GetBay. A report it cannot send waits in "kept" (R21 c).
struct App : parking::v1::ParkingApp<App> {
  static constexpr std::uint32_t kFailLimit = 10;  ///< Failed readings in a row after which a level is Unknown (a decision of the design, not a setting).

  /// What must survive a deep sleep (R20): all zero at power on. Everything else of the App is lost at a wake. Plain data: it is saved as bytes.
  struct Kept {
    tpp::fw::Decider upper, lower;  ///< The two levels.
    std::int32_t sequence = 0;      ///< The number of the last report that was sent.
    bool began = false;             ///< The levels have been made (not at a wake).
    parking::v1::Reason owed = parking::v1::kReasonNone;  ///< The reason of the report that is owed and not sent yet (R21 c); unspecified: none.
  };
  Kept kept;

  /// The device started, at power on or at a wake: the two alarms are armed, always the same two in the same order (a wake gives them their due times back).
  /// Only at power on are both levels Unknown from now, and the start report is owed. A report that is owed from before the sleep is tried again now.
  void started() {
    if (!kept.began) {
      kept = Kept{tpp::fw::Decider(runner().now()), tpp::fw::Decider(runner().now()), 0, true, parking::v1::kReasonStart};
    }
    arm_measure();
    arm_heartbeat();
    send_owed();
  }

  /// The link opened: the report that is owed goes out (the start report at power on, or what a wake found), once.
  void link_up() { send_owed(); }

  /// A setting was written and stored: both alarms follow the new values.
  void settings_changed() {
    arm_measure();
    arm_heartbeat();
  }

  /// Asked before a setting is stored: the far distance must stay larger than the near one.
  bool settings_allowed(const parking::v1::Settings& next) const { return next.free_above_mm > next.occupied_below_mm; }

  /// Answers GetBay: the bay as it is now.
  tpp::link::Rpc GetBay(const parking::v1::GetBayRequest&, parking::v1::Bay& bay) {
    fill(bay, runner().now());
    return tpp::link::Rpc::Ok;
  }

 private:
  /// The measuring alarm: reads both parts, decides each level, and reports when one of them changed.
  /// One failed reading changes nothing; kFailLimit in a row make the level Unknown, which is a change.
  void measure(std::uint64_t now) {
    const tpp::fw::Thresholds limits = thresholds();
    const bool upper_changed = kept.upper.feed(parts.upper.read_mm(), limits, now);
    const bool lower_changed = kept.lower.feed(parts.lower.read_mm(), limits, now);
    if (upper_changed || lower_changed) {
      owe(parking::v1::kReasonChange);
    }
    send_owed();
  }

  /// Owes a report. One reason wins over another by rank: start, then change, then heartbeat. The report carries the state of that time, so one report pays all debts.
  void owe(parking::v1::Reason reason) {
    if (rank(reason) > rank(kept.owed)) {
      kept.owed = reason;
    }
  }

  /// How much a reason weighs when two are owed: start 3, change 2, heartbeat 1, none 0.
  static int rank(parking::v1::Reason reason) {
    switch (reason) {
      case parking::v1::kReasonStart: return 3;
      case parking::v1::kReasonChange: return 2;
      case parking::v1::kReasonHeartbeat: return 1;
      default: break;
    }
    return 0;
  }

  /// Sends what is owed, if anything: at once when the session is open, else it asks for the link and tries again at the next wake or alarm (R21 b, c).
  void send_owed() {
    if (kept.owed == parking::v1::kReasonNone) {
      return;
    }
    if (report(kept.owed).ok()) {
      kept.owed = parking::v1::kReasonNone;
    } else {
      runner().want_link();
    }
  }

  /// The two distances and the confirm count of the settings, and the limit of failures, as the decider takes them.
  tpp::fw::Thresholds thresholds() const {
    return {static_cast<std::uint32_t>(settings.occupied_below_mm),
            static_cast<std::uint32_t>(settings.free_above_mm),
            static_cast<std::uint32_t>(settings.confirm_count), kFailLimit};
  }

  /// Sends the bay with its reason and the next number. The number is taken, and the count to the heartbeat restarted, only when the report is really sent.
  tpp::link::Status report(parking::v1::Reason reason) {
    parking::v1::ReportBayRequest request = parking_v1_ReportBayRequest_init_zero;
    request.has_bay = true;
    fill(request.bay, runner().now());
    request.reason = reason;
    request.sequence = (kept.sequence == INT32_MAX) ? 1 : kept.sequence + 1;
    const tpp::link::Status sent = ReportBay(request);
    if (sent.ok()) {
      kept.sequence = request.sequence;
      arm_heartbeat();
    }
    return sent;
  }

  /// Sets the measuring alarm to the interval of the settings, in place of the old one.
  void arm_measure() {
    runner().cancel(measure_alarm_);  // NotFound when there is none yet: nothing to do
    const std::uint64_t period_ms = 1000ull * static_cast<std::uint64_t>(settings.measure_interval_s);
    measure_alarm_ = runner().every(period_ms, [this](std::uint64_t now) { measure(now); }).value_or(0);
  }

  /// Sets the heartbeat alarm to one heartbeat after now, in place of the old one.
  void arm_heartbeat() {
    runner().cancel(heartbeat_alarm_);
    const std::uint64_t when = runner().now() + 1000ull * static_cast<std::uint64_t>(settings.heartbeat_s);
    const auto beat = [this](std::uint64_t) {
      arm_heartbeat();  // armed again in its own step: it keeps its row
      owe(parking::v1::kReasonHeartbeat);
      send_owed();
    };
    heartbeat_alarm_ = runner().once(when, beat).value_or(0);
  }

  /// Writes the bay, both levels, as of time now.
  void fill(parking::v1::Bay& bay, std::uint64_t now) const {
    std::memcpy(bay.name, parking::v1::kBayName, sizeof parking::v1::kBayName);
    bay.has_upper = true;
    bay.has_lower = true;
    fill(bay.upper, kept.upper, now);
    fill(bay.lower, kept.lower, now);
  }

  /// Writes one level, as of time now.
  static void fill(parking::v1::BayLevel& level, const tpp::fw::Decider& decider, std::uint64_t now) {
    const std::uint64_t age_ms = now - decider.since();
    level.state = state_of(decider.state());
    const std::uint32_t mm = std::min<std::uint32_t>(decider.last_mm(), 10000);  // parking.proto: 0 to 10000
    level.distance_mm = static_cast<std::int32_t>(mm);
    level.has_state_age = true;
    level.state_age.seconds = static_cast<std::int64_t>(age_ms / 1000);
    level.state_age.nanos = static_cast<std::int32_t>(age_ms % 1000 * 1000000);
  }

  /// The state of the proto for the state of the decider.
  static parking::v1::State state_of(tpp::fw::LevelState state) {
    switch (state) {
      case tpp::fw::LevelState::Free: return parking::v1::kStateFree;
      case tpp::fw::LevelState::Occupied: return parking::v1::kStateOccupied;
      case tpp::fw::LevelState::Unknown: break;
    }
    return parking::v1::kStateUnknown;
  }

  tpp::fw::AlarmId measure_alarm_ = 0;     ///< The measuring alarm.
  tpp::fw::AlarmId heartbeat_alarm_ = 0;   ///< The heartbeat alarm.
};
