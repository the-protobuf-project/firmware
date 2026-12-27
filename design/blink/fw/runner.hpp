// runner.hpp: the runner owns the one wait of the program and calls the application. It keeps no clock: run_due(now) takes the time, and only run() reads it.
// Fixed arrays, no heap. The application sets alarms (a time it asked to be called at) and parts register to be started; the runner pumps Link's Connection.
#ifndef TPP_FW_RUNNER_HPP_
#define TPP_FW_RUNNER_HPP_

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <new>
#include <type_traits>

#include "fw/parts.hpp"
#include "link/drivers/conn/conn.hpp"
#include "link/platforms/os/os.h"
#include "tpp/link.hpp"

namespace tpp::fw {

/// A small callable kept in place, no heap: trivially copyable and at most three pointers big, like Link's own handlers. Called with one Arg.
template <class Arg>
class Hook {
 public:
  /// An empty hook; calling it does nothing.
  constexpr Hook() = default;
  /// Keeps a copy of f, a callable taking Arg (a lambda that captures this, for example).
  template <class F>
    requires(!std::is_same_v<F, Hook>)
  Hook(const F& f) : fn_([](const void* s, Arg a) { (*static_cast<const F*>(s))(a); }) {
    static_assert(sizeof(F) <= sizeof store_ && std::is_trivially_copyable_v<F>, "a hook is at most three pointers and trivially copyable");
    ::new (static_cast<void*>(store_)) F(f);
  }
  /// True when a callable is kept.
  explicit operator bool() const { return fn_ != nullptr; }
  /// Calls it; does nothing when empty.
  void operator()(Arg a) const {
    if (fn_ != nullptr) fn_(store_, a);
  }

 private:
  void (*fn_)(const void*, Arg) = nullptr;                   ///< How to call the kept callable.
  alignas(void*) unsigned char store_[3 * sizeof(void*)]{};  ///< The kept callable.
};

/// What an interrupt or another task hands to the application: what happened and one number.
struct Record {
  std::uint32_t what = 0;   ///< What happened; the application's own numbers.
  std::uint32_t value = 0;  ///< One number that goes with it.
};

/// A handle on an alarm: its slot and a count that makes an old handle useless. 0 is no alarm.
using AlarmId = std::uint32_t;

/// The runner: parts to start, alarms, posted records and the Connection to pump. Not copyable; one per program.
class Runner {
 public:
  static constexpr std::size_t kMaxParts = 4;    ///< Parts that can be added.
  static constexpr std::size_t kMaxAlarms = 4;   ///< Alarms that can be set at once.
  static constexpr std::size_t kMaxPosted = 8;   ///< Records that can wait; the ring keeps one slot free.

  /// Makes the signal that run() sleeps on.
  Runner() { signal_ok_ = tpp_os_signal_init(&signal_) == 0; }
  /// Releases the signal. Not while run() is running.
  ~Runner() { tpp_os_signal_deinit(&signal_); }
  Runner(const Runner&) = delete;             ///< Not copyable.
  Runner& operator=(const Runner&) = delete;  ///< Not assignable.

  /// Adds a part that start() will start; WouldBlock when kMaxParts are added already.
  link::Status add(Part& p) { return nparts_ < kMaxParts ? (parts_[nparts_++] = &p, link::Status()) : link::Status(link::Status::WouldBlock); }
  /// Sets the Connection that run_due pumps and run() waits on (a closed or empty one means nothing to pump).
  void attach(link::Connection c) { conn_ = c; }
  /// Sets what start() calls after the parts are started; the application's started() is called from it.
  void on_start(Hook<std::uint64_t> h) { start_ = h; }
  /// Sets what run_due calls for each posted record.
  void on_record(Hook<const Record&> h) { record_ = h; }
  /// Starts every part (its safe level) and then calls the start hook, before the first message. The first failure of a part, or Ok.
  link::Status start(std::uint64_t now) {
    now_ = now;
    int32_t first = 0;
    for (std::size_t i = 0; i < nparts_; ++i) {
      const int32_t rc = parts_[i]->start();
      if (first == 0) first = rc;
    }
    start_(now);
    return link::Status::from_c(first);
  }

  /// Asks to be called once at time when (the runner's milliseconds). WouldBlock when kMaxAlarms are set.
  template <class F>
  link::Result<AlarmId> once(std::uint64_t when, const F& f) { return set(when, 0, f); }
  /// Asks to be called every period milliseconds, the first time period after now(). InvalidArgument for 0.
  template <class F>
  link::Result<AlarmId> every(std::uint64_t period, const F& f) { return period == 0 ? link::Result<AlarmId>(link::Status::InvalidArgument) : set(now_ + period, period, f); }
  /// Cancels an alarm; NotFound when it is gone already (an alarm of kind once is gone after it ran).
  link::Status cancel(AlarmId id) {
    Alarm& a = alarms_[id % kMaxAlarms];
    if (id == 0 || !a.used || a.id != id) return link::Status::NotFound;
    a.used = false;
    return link::Status();
  }
  /// The time of the last run_due or start; what every() counts from.
  std::uint64_t now() const { return now_; }

  /// Hands a record over from an interrupt or another task and wakes run(); WouldBlock when the ring is full.
  /// SKETCH: a ring of kMaxPosted with one producer and one consumer. The real one is Link's hand-over queue (link/drivers/shared/handover.h): many producers, one consumer.
  link::Status post(const Record& r) {
    const std::uint32_t head = head_.load(std::memory_order_relaxed);
    const std::uint32_t next = (head + 1) % kMaxPosted;
    if (next == tail_.load(std::memory_order_acquire)) return link::Status::WouldBlock;
    ring_[head] = r;
    head_.store(next, std::memory_order_release);
    tpp_os_signal_wake(&signal_);
    return link::Status();
  }

  /// One round at time now: takes the posted records, runs the alarms that are due, pumps the Connection. Returns when to come back (UINT64_MAX: only something from outside).
  std::uint64_t run_due(std::uint64_t now) {
    now_ = now;
    rounds_.fetch_add(1, std::memory_order_relaxed);
    for (Record r; take(r);) record_(r);
    for (Alarm& a : alarms_) {
      if (!a.used || a.when > now) continue;
      const Hook<std::uint64_t> fn = a.fn;
      if (a.period == 0) a.used = false;
      else a.when += a.period * (1 + (now - a.when) / a.period);  // a missed alarm is not run twice to catch up
      fn(now);
    }
    std::uint64_t next = conn_.pump(now);
    for (const Alarm& a : alarms_) next = a.used && a.when < next ? a.when : next;
    return head_.load(std::memory_order_acquire) != tail_.load(std::memory_order_relaxed) ? now : next;
  }
  /// The only place that reads the clock and sleeps: run_due(tpp_os_now_ms()), then one wait until the time it gives, until stop(). The wait is Link's own when the transport has one, else the signal of post.
  void run() {
    if (!signal_ok_) return;  // the OS refused the signal: nothing can sleep
    while (!stop_.load(std::memory_order_acquire)) {
      const std::uint64_t next = run_due(tpp_os_now_ms());
      if (stop_.load(std::memory_order_acquire)) break;
      if (!conn_.wait(next)) tpp_os_signal_wait(&signal_, next);  // Unsupported (memory): sleep on the signal, which post wakes
    }
    stop_.store(false);
  }
  /// Ends run() from another task and wakes it.
  void stop() {
    stop_.store(true, std::memory_order_release);
    tpp_os_signal_wake(&signal_);
  }
  /// How many rounds run_due has done: a task that sleeps does not count.
  std::uint64_t rounds() const { return rounds_.load(std::memory_order_relaxed); }

 private:
  /// One alarm.
  struct Alarm {
    bool used = false;               ///< Set.
    std::uint64_t when = 0, period = 0;  ///< Next time, and 0 for once.
    AlarmId id = 0;                  ///< The handle of this use of the slot.
    Hook<std::uint64_t> fn;          ///< What to call.
  };
  /// Takes a free slot; the handle is the count of uses times kMaxAlarms plus the slot, so it is never 0.
  link::Result<AlarmId> set(std::uint64_t when, std::uint64_t period, Hook<std::uint64_t> fn) {
    for (std::size_t i = 0; i < kMaxAlarms; ++i) {
      Alarm& a = alarms_[i];
      if (a.used) continue;
      uses_ += 1;
      a = Alarm{true, when, period, static_cast<AlarmId>(uses_ * kMaxAlarms + i), fn};
      return a.id;
    }
    return link::Status::WouldBlock;
  }
  /// Takes the oldest posted record.
  bool take(Record& r) {
    const std::uint32_t tail = tail_.load(std::memory_order_relaxed);
    if (tail == head_.load(std::memory_order_acquire)) return false;
    r = ring_[tail];
    tail_.store((tail + 1) % kMaxPosted, std::memory_order_release);
    return true;
  }
  Part* parts_[kMaxParts]{};                ///< The parts to start.
  std::size_t nparts_ = 0;                  ///< How many.
  Alarm alarms_[kMaxAlarms];                ///< The alarms.
  std::uint32_t uses_ = 0;                  ///< Alarms set so far.
  Record ring_[kMaxPosted];                 ///< The posted records.
  std::atomic<std::uint32_t> head_{0}, tail_{0};  ///< Where post writes and where run_due reads.
  std::atomic<std::uint64_t> rounds_{0};    ///< Rounds done.
  std::atomic<bool> stop_{false};           ///< True asks run() to end.
  tpp_os_signal signal_{};                  ///< What run() sleeps on when the transport has no wait.
  bool signal_ok_ = false;                  ///< The signal was made.
  link::Connection conn_;                   ///< The link to pump.
  Hook<std::uint64_t> start_;               ///< Called by start().
  Hook<const Record&> record_;              ///< Called for each posted record.
  std::uint64_t now_ = 0;                   ///< The time of the last round.
};

}  // namespace tpp::fw

#endif  // TPP_FW_RUNNER_HPP_
