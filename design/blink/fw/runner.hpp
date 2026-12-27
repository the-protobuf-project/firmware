// runner.hpp: the runner owns the one wait of the program and calls the application. It keeps no clock: run_due(now) takes the time, and only run() reads it.
// Fixed arrays, no heap. The application sets alarms (a time it asked to be called at) and parts register to be started; the runner pumps Link's Connection.
// Deep sleep (R20): save_retained writes the alarm table and the application's "kept" bytes into a RetainedBlock; start_from puts them back before started() runs.
#ifndef TPP_FW_RUNNER_HPP_
#define TPP_FW_RUNNER_HPP_

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstring>

#include "fw/alarms.hpp"
#include "fw/hook.hpp"
#include "fw/parts.hpp"
#include "fw/retained.hpp"
#include "link/drivers/conn/conn.hpp"
#include "link/platforms/os/os.h"
#include "tpp/link.hpp"

namespace tpp::fw {

/// The runner: parts to start, alarms, posted records and the Connection to pump. Not copyable; one per program.
class Runner {
 public:
  static constexpr std::size_t kMaxParts = 4;    ///< Parts that can be added.
  static constexpr std::size_t kMaxAlarms = AlarmTable::kMax;  ///< Alarms that can be set at once.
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
  link::Status start(std::uint64_t now) { return begin(now, nullptr); }
  /// The same after a deep sleep: when b is valid (written by save_retained, no byte changed, the same size of "kept"), "kept" is put back and an alarm armed in the start
  /// hook takes the due time of the row with its order number. When it is not valid the start is clean, as at power on; restored() says which.
  link::Status start_from(const RetainedBlock& b, std::uint64_t now) { return begin(now, &b); }
  /// Says where the application's "kept" struct is (at most kKeptMax bytes); call before start. InvalidArgument for a size of 0 or too big.
  link::Status keep(void* where, std::size_t size) {
    if (where == nullptr || size == 0 || size > kKeptMax) return link::Status::InvalidArgument;
    kept_ = where;
    kept_size_ = size;
    return link::Status();
  }
  /// Writes the retained block before a deep sleep: the rows of the alarms, the bytes of "kept", the check value.
  void save_retained(RetainedBlock& out) const {
    std::memset(&out, 0, sizeof out);
    out.magic = kMagic;
    alarms_.save(out);
    out.kept_size = static_cast<std::uint32_t>(kept_size_);
    if (kept_size_ != 0) std::memcpy(out.kept, kept_, kept_size_);
    out.check = retained_check(out);
  }
  /// True when the last start put a retained block back; false at power on and after a block that failed its check.
  bool restored() const { return restored_; }
  /// The due time of the alarm that comes first (UINT64_MAX: none): when a deep sleep should wake the chip.
  std::uint64_t next_alarm() const { return alarms_.next(); }

  /// Asks to be called once at time when (the runner's milliseconds). WouldBlock when kMaxAlarms are set.
  template <class F>
  link::Result<AlarmId> once(std::uint64_t when, const F& f) { return alarms_.set(when, 0, f); }
  /// Asks to be called every period milliseconds, the first time period after now(). InvalidArgument for 0.
  template <class F>
  link::Result<AlarmId> every(std::uint64_t period, const F& f) { return period == 0 ? link::Result<AlarmId>(link::Status::InvalidArgument) : alarms_.set(now_ + period, period, f); }
  /// Cancels an alarm; NotFound when it is gone already (an alarm of kind once is gone after it ran).
  link::Status cancel(AlarmId id) { return alarms_.cancel(id); }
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
    alarms_.run(now);
    std::uint64_t next = conn_.pump(now);
    alarms_.end_step();
    next = next < alarms_.next() ? next : alarms_.next();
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
  /// Starts the parts and the start hook; b is the retained block to start from, or null for a clean start.
  link::Status begin(std::uint64_t now, const RetainedBlock* b) {
    now_ = now;
    restored_ = b != nullptr && retained_valid(*b) && b->kept_size == kept_size_;
    if (restored_ && kept_size_ != 0) std::memcpy(kept_, b->kept, kept_size_);
    if (!restored_ && kept_size_ != 0) std::memset(kept_, 0, kept_size_);
    int32_t first = 0;
    for (std::size_t i = 0; i < nparts_; ++i) {
      const int32_t rc = parts_[i]->start();
      if (first == 0) first = rc;
    }
    alarms_.begin_boot(restored_ ? b : nullptr);
    start_(now);
    alarms_.end_boot();
    return link::Status::from_c(first);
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
  AlarmTable alarms_;                       ///< The alarms.
  void* kept_ = nullptr;                    ///< The application's "kept" struct, if it has one.
  std::size_t kept_size_ = 0;               ///< Its size in bytes.
  bool restored_ = false;                   ///< The last start put a retained block back.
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
