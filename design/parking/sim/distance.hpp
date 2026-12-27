// distance.hpp: the simulated distance part. It gives the distance a test scripted, or a failure, and counts how often it was read. Thrown away when a real part exists:
// the same application code then runs on the part of one chip.
#ifndef TPP_FW_SIM_DISTANCE_HPP_
#define TPP_FW_SIM_DISTANCE_HPP_

#include <cstddef>
#include <cstdint>

#include "fw/distance.hpp"  // the interface of a distance part; from the sketch design/blink

namespace tpp::fw::sim {

/// A distance part that a test drives. Each read takes the next scripted reading; when the script is used up it repeats the held one.
class ScriptedDistance final : public Distance {
 public:
  static constexpr std::size_t kScript = 32;  ///< Readings that can wait in the script.

  /// A real part puts its chip in a safe state here; this one only counts.
  int32_t start() override {
    ++starts_;
    return 0;
  }
  /// The next scripted reading, or the held one; a failure is Io, as a real part would answer when the chip does not.
  Result<std::uint32_t> read_mm() override {
    ++reads_;
    const Reading r = count_ > 0 ? pop() : held_;
    return r.fails ? Result<std::uint32_t>(link::Status(link::Status::Io)) : Result<std::uint32_t>(r.mm);
  }

  /// From now on, once the script is used up, every read gives mm.
  void hold(std::uint32_t mm) { held_ = Reading{mm, false}; }
  /// From now on, once the script is used up, every read fails.
  void hold_failure() { held_ = Reading{0, true}; }
  /// Puts one reading at the end of the script: false when the script is full.
  bool then(std::uint32_t mm) { return push(Reading{mm, false}); }
  /// Puts one failed reading at the end of the script: false when the script is full.
  bool then_failure() { return push(Reading{0, true}); }

  /// How many times read_mm was called.
  std::size_t reads() const { return reads_; }
  /// How many times start was called.
  std::size_t starts() const { return starts_; }

 private:
  /// One reading: a distance, or a failure.
  struct Reading {
    std::uint32_t mm = 0;  ///< The distance in millimetres.
    bool fails = false;    ///< True when the part fails instead.
  };
  /// Adds to the end of the script.
  bool push(Reading r) {
    if (count_ == kScript) return false;
    script_[(head_ + count_++) % kScript] = r;
    return true;
  }
  /// Takes the first of the script.
  Reading pop() {
    const Reading r = script_[head_];
    head_ = (head_ + 1) % kScript;
    --count_;
    return r;
  }
  Reading script_[kScript];  ///< The scripted readings, as a ring.
  std::size_t head_ = 0;     ///< Where the first one is.
  std::size_t count_ = 0;    ///< How many wait.
  Reading held_{1500, false};  ///< What a read gives when the script is empty: 1500 mm, far, so the level is free.
  std::size_t reads_ = 0;    ///< Reads so far.
  std::size_t starts_ = 0;   ///< Starts so far.
};

}  // namespace tpp::fw::sim

#endif  // TPP_FW_SIM_DISTANCE_HPP_
