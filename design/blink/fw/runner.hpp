// runner.hpp: the runner owns the one wait of the program and calls the application. It keeps no clock: run_due(now) takes the time, and only run() reads it.
// Fixed arrays, no heap. The application sets alarms (a time it asked to be called at) and parts register to be started; the runner pumps Link's Connection.
// Deep sleep (R20): save_retained writes the alarm table, the application's "kept" bytes and its settings into a RetainedBlock; start_from puts them back before started() runs.
// Session on demand (R21): want_link starts the transport and keeps the chip awake (linkwant.hpp); a chip that keeps a session open never needs it.
#ifndef TPP_FW_RUNNER_HPP_
#define TPP_FW_RUNNER_HPP_

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstring>

#include "fw/alarms.hpp"
#include "fw/hook.hpp"
#include "fw/linkwant.hpp"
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
  link::Status keep(void* where, std::size_t size) { return place(kept_, where, size, kKeptMax); }
  /// Says where the application's decoded settings are (at most kSettingsMax bytes, R20 h); call before start. Put back at a wake, so the defaults stay at power on.
  link::Status keep_settings(void* where, std::size_t size) { return place(settings_, where, size, kSettingsMax); }
  /// Writes the retained block before a deep sleep: the rows of the alarms, the bytes of "kept" and of the settings, the check value.
  void save_retained(RetainedBlock& out) const {
    std::memset(&out, 0, sizeof out);
    out.magic = kMagic;
    alarms_.save(out);
    out.kept_size = static_cast<std::uint16_t>(kept_.size);
    out.settings_size = static_cast<std::uint16_t>(settings_.size);
    if (kept_.size != 0) std::memcpy(out.kept, kept_.where, kept_.size);
    if (settings_.size != 0) std::memcpy(out.settings, settings_.where, settings_.size);
    out.check = retained_check(out);
  }
  /// True when the last start put a retained block back; false at power on and after a block that failed its check.
  bool restored() const { return restored_; }
  /// The due time of the alarm that comes first (UINT64_MAX: none): when a deep sleep should wake the chip.
  std::uint64_t next_alarm() const { return alarms_.next(); }

  /// The chip says the transport runs only on demand (R21): call before start. Without it the transport always runs and want_link does nothing.
  void link_on_demand(bool on) { link_.on_demand(on); }
  /// The application has a report to send and no session: start the transport and keep awake for at most LinkWant::kWaitMs (R21 b). link_up() runs when a session opens.
  void want_link() { link_.want(now_); }
  /// The application sent something or served a request: the session stays up LinkWant::kQuietMs more (R21 d).
  void traffic() { link_.touch(now_); }
  /// True while the transport is asked for: the radio is on.
  bool link_wanted() const { return link_.wanted(); }
  /// The time before which the chip must not sleep deep because of the link (0: no reason): a wait for a session, or the quiet time of one.
  std::uint64_t awake_until() const { return link_.awake_until(); }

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
    std::uint64_t next = link_.pumping() ? conn_.pump(now) : UINT64_MAX;
    if (link_.done(conn_.open() && conn_->state() == link::State::Open, now) && conn_.open()) {  // quiet, ended, or none in time: the device closes (R21 d)
      conn_->close(0, now);
      next = conn_.pump(now);  // the CLOSE goes out
    }
    alarms_.end_step();
    next = next < alarms_.next() ? next : alarms_.next();
    next = next < link_.deadline() ? next : link_.deadline();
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
    restored_ = b != nullptr && retained_valid(*b) && b->kept_size == kept_.size && b->settings_size == settings_.size;
    if (restored_ && kept_.size != 0) std::memcpy(kept_.where, b->kept, kept_.size);
    if (restored_ && settings_.size != 0) std::memcpy(settings_.where, b->settings, settings_.size);
    if (!restored_ && kept_.size != 0) std::memset(kept_.where, 0, kept_.size);  // the settings keep what the application made them at its start: the defaults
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
  /// Remembers a place to save; InvalidArgument for no place, a size of 0 or more than max.
  static link::Status place(Keep& k, void* where, std::size_t size, std::size_t max) {
    if (where == nullptr || size == 0 || size > max) return link::Status::InvalidArgument;
    k = Keep{where, size};
    return link::Status();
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
  Keep kept_, settings_;                    ///< The application's "kept" struct and its decoded settings, if it has them.
  LinkWant link_;                           ///< The wish for a session (R21).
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
