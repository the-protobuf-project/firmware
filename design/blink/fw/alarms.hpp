// alarms.hpp: the alarm table of the runner: a fixed set of alarms (a time the application asked to be called at), and what R20 adds for a deep sleep: each alarm armed in
// the start hook gets an order number, the table is written into a RetainedBlock, and at a wake an alarm armed in the start hook takes the due time of its row.
#ifndef TPP_FW_ALARMS_HPP_
#define TPP_FW_ALARMS_HPP_

#include <cstddef>
#include <cstdint>

#include "fw/hook.hpp"
#include "fw/retained.hpp"
#include "tpp/link.hpp"  // Status and Result of Link

namespace tpp::fw {

/// A handle on an alarm: its slot and a count that makes an old handle useless. 0 is no alarm.
using AlarmId = std::uint32_t;

/// The alarms. No heap; a plain array.
class AlarmTable {
 public:
  static constexpr std::size_t kMax = kRows;  ///< Alarms that can be set at once.

  /// Sets an alarm at when, repeating every period ms (0: once). WouldBlock when all are set. In the start hook it gets the next order number, and at a wake the due
  /// time of the row with that number replaces when. An alarm armed after cancel, or inside the run of an alarm that ran once, in the same step, takes the old order.
  link::Result<AlarmId> set(std::uint64_t when, std::uint64_t period, Hook<std::uint64_t> fn) {
    for (std::size_t i = 0; i < kMax; ++i) {
      Alarm& a = alarms_[i];
      if (a.used) continue;
      uses_ += 1;
      const std::uint8_t order = spare_ != kNoOrder ? spare_ : (booting_ && next_order_ < kRows ? next_order_++ : kNoOrder);
      spare_ = kNoOrder;
      if (order < kRows && ((restore_.used >> order) & 1u) != 0) when = restore_.when[order];
      a = Alarm{true, when, period, static_cast<AlarmId>(uses_ * kMax + i), fn, order};
      return a.id;
    }
    return link::Status::WouldBlock;
  }
  /// Cancels an alarm; NotFound when it is gone already.
  link::Status cancel(AlarmId id) {
    Alarm& a = alarms_[id % kMax];
    if (id == 0 || !a.used || a.id != id) return link::Status::NotFound;
    a.used = false;
    spare_ = a.order;
    return link::Status();
  }
  /// Calls every alarm that is due at now; a missed repeating alarm is not run twice to catch up.
  void run(std::uint64_t now) {
    for (Alarm& a : alarms_) {
      if (!a.used || a.when > now) continue;
      const Hook<std::uint64_t> fn = a.fn;
      if (a.period != 0) a.when += a.period * (1 + (now - a.when) / a.period);
      else (a.used = false, spare_ = a.order);
      fn(now);
      spare_ = kNoOrder;
    }
  }
  /// The due time that comes first (UINT64_MAX: none).
  std::uint64_t next() const {
    std::uint64_t next = UINT64_MAX;
    for (const Alarm& a : alarms_) next = a.used && a.when < next ? a.when : next;
    return next;
  }
  /// Ends a step: an order number that nobody took is dropped.
  void end_step() { spare_ = kNoOrder; }
  /// The start hook begins: from is the block to take due times from (valid, or null for none).
  void begin_boot(const RetainedBlock* from) {
    restore_ = from != nullptr ? *from : RetainedBlock{};
    booting_ = true;
    next_order_ = 0;
  }
  /// The start hook has ended.
  void end_boot() {
    booting_ = false;
    restore_.used = 0;
    spare_ = kNoOrder;
  }
  /// Writes the rows of out: every alarm that has an order number.
  void save(RetainedBlock& out) const {
    for (const Alarm& a : alarms_) {
      if (!a.used || a.order >= kRows) continue;
      out.used |= 1u << a.order;
      out.when[a.order] = a.when;
      out.period[a.order] = a.period;
    }
  }

 private:
  static constexpr std::uint8_t kNoOrder = 0xFF;  ///< An alarm that is not kept over a deep sleep.
  /// One alarm.
  struct Alarm {
    bool used = false;                   ///< Set.
    std::uint64_t when = 0, period = 0;  ///< Next time, and 0 for once.
    AlarmId id = 0;                      ///< The handle of this use of the slot.
    Hook<std::uint64_t> fn;              ///< What to call.
    std::uint8_t order = kNoOrder;       ///< Its row in the retained block.
  };
  Alarm alarms_[kMax];                 ///< The alarms.
  std::uint32_t uses_ = 0;             ///< Alarms set so far.
  RetainedBlock restore_;              ///< The rows of a wake, while the start hook runs.
  bool booting_ = false;               ///< The start hook is running.
  std::uint8_t next_order_ = 0;        ///< The order number of the next alarm of the start hook.
  std::uint8_t spare_ = kNoOrder;      ///< The order number of an alarm cancelled or run once in this step.
};

}  // namespace tpp::fw

#endif  // TPP_FW_ALARMS_HPP_
