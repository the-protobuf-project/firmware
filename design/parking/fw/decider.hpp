// decider.hpp: decides "free" or "occupied" from a stream of distances, with two thresholds, a count of equal readings and a limit of failed readings in a row.
// New shared runtime piece: it knows no proto and no chip (it takes the answer of a distance part, which is a Link Result), so any product with a "near and far"
// sensor can use it. Its future home is the firmware capability of runtime-cpp.
#ifndef TPP_FW_DECIDER_HPP_
#define TPP_FW_DECIDER_HPP_

#include <cstdint>

#include "fw/distance.hpp"  // Result (the part's answer); from the sketch design/blink

namespace tpp::fw {

/// What a level is, as far as the decider knows.
enum class LevelState : std::uint8_t {
  Unknown,   ///< No decision yet: just after start.
  Free,      ///< Confirmed above the far threshold.
  Occupied,  ///< Confirmed below the near threshold.
};

/// The numbers that decide. The caller gives them with every reading, so a change of settings takes effect at once.
struct Thresholds {
  std::uint32_t occupied_below_mm = 0;  ///< A reading below this says Occupied.
  std::uint32_t free_above_mm = 0;      ///< A reading above this says Free. A reading between the two says nothing.
  std::uint32_t confirm = 1;            ///< How many equal readings in a row change the state.
  std::uint32_t fail_limit = 0;         ///< How many failed readings in a row make the level Unknown. 0 means never: the part is trusted for ever.
};

/// One level: its state, its last distance, and since when it has this state.
class Decider {
 public:
  /// Starts in Unknown at time now (milliseconds).
  explicit constexpr Decider(std::uint64_t now = 0) : since_(now) {}

  /// Takes one reading at time now. True when the state changed.
  /// - One failed reading counts for nothing: the state, the run of equal readings and the last distance stay as they were.
  /// - `fail_limit` failed readings in a row (a good reading ends the run of failures) make the level Unknown, and that is a change, reported once: it is true
  ///   at the reading that reaches the limit, and false for every failure after it. A level that was Unknown already has no change to report. The run of equal
  ///   readings is dropped too, so from Unknown the level needs `confirm` equal readings again. The last distance stays.
  /// - A reading between the two thresholds, or one that agrees with the state, keeps the state and ends a run toward the other.
  /// - Only `confirm` equal readings in a row, both beyond a threshold, change the state.
  bool feed(const Result<std::uint32_t>& reading, const Thresholds& t, std::uint64_t now) {
    if (!reading) return failed(t, now);
    fails_ = 0;
    last_mm_ = reading.value();
    const LevelState seen = classify(last_mm_, t);
    if (seen == LevelState::Unknown || seen == state_) {
      run_ = 0;
      return false;
    }
    run_ = (seen == run_of_) ? run_ + 1 : 1;
    run_of_ = seen;
    if (run_ < t.confirm) return false;
    state_ = seen;
    since_ = now;
    run_ = 0;
    return true;
  }

  /// The state.
  LevelState state() const { return state_; }
  /// The last distance that was measured, in millimetres; 0 when none yet.
  std::uint32_t last_mm() const { return last_mm_; }
  /// The time at which the state began (the start, for Unknown), in milliseconds.
  std::uint64_t since() const { return since_; }

 private:
  /// One failed reading: counts it, and at the limit makes the level Unknown. True when that changed the state.
  bool failed(const Thresholds& t, std::uint64_t now) {
    if (t.fail_limit == 0 || fails_ >= t.fail_limit || ++fails_ < t.fail_limit) return false;  // never; or reported already; or not yet
    run_ = 0;
    if (state_ == LevelState::Unknown) return false;
    state_ = LevelState::Unknown;
    since_ = now;
    return true;
  }
  /// What one distance says: Occupied below the near threshold, Free above the far one, Unknown (nothing) in between.
  static LevelState classify(std::uint32_t mm, const Thresholds& t) {
    if (mm < t.occupied_below_mm) return LevelState::Occupied;
    if (mm > t.free_above_mm) return LevelState::Free;
    return LevelState::Unknown;
  }
  LevelState state_ = LevelState::Unknown;   ///< What is decided.
  LevelState run_of_ = LevelState::Unknown;  ///< Which state the run of equal readings points to.
  std::uint32_t run_ = 0;                    ///< How long the run is.
  std::uint32_t fails_ = 0;                  ///< How many readings in a row failed (stops at the limit).
  std::uint32_t last_mm_ = 0;                ///< The last distance.
  std::uint64_t since_ = 0;                  ///< When the state began.
};

}  // namespace tpp::fw

#endif  // TPP_FW_DECIDER_HPP_
