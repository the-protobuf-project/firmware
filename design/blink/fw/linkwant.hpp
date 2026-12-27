// linkwant.hpp: R21, the session on demand. A chip that sleeps deep does not start its transport at a wake. The application asks (Runner::want_link), the runner then
// starts the transport, keeps the chip awake for at most link_wait_s until a session opens, and ends the session link_quiet_ms after the last traffic. No clock here: every
// function takes the time. A chip that keeps RAM and holds a session open leaves on_demand false: then want_link does nothing and the transport always runs (R21 e).
#ifndef TPP_FW_LINKWANT_HPP_
#define TPP_FW_LINKWANT_HPP_

#include <cstdint>

namespace tpp::fw {

/// What the runner knows of the wish for a session, in a few flags.
class LinkWant {
 public:
  static constexpr std::uint64_t kWaitMs = 5000;   ///< link_wait_s of R21 b, in ms: how long to wait for a session to open (a build value, first value 5 s [assumed]).
  static constexpr std::uint64_t kQuietMs = 300;   ///< link_quiet_ms of R21 d: the session ends this long after the last traffic (first value 300 ms [assumed]).

  /// True: the transport runs only while the application wants a session (set by the chip before the start). False, the default: it always runs.
  void on_demand(bool on) { on_ = on; }
  /// The application asks for a session at time now. Does nothing when the transport always runs, or when it is asked for already.
  void want(std::uint64_t now) {
    if (!on_ || wanted_) return;
    wanted_ = true;
    opened_ = false;
    since_ = touched_ = now;
  }
  /// Something was sent or served: the quiet time counts from now.
  void touch(std::uint64_t now) { touched_ = wanted_ ? now : touched_; }
  /// The transport is asked for (the chip and the rig read it: the radio is on).
  bool wanted() const { return wanted_; }
  /// True when the runner must pump the transport.
  bool pumping() const { return !on_ || wanted_; }
  /// Called after each round with whether the session is open. True when the wish is over now: the session was open and has been quiet, or has ended, or none opened in time.
  bool done(bool open, std::uint64_t now) {
    if (!wanted_) return false;
    if (open && !opened_) (opened_ = true, touched_ = now);
    if (opened_ ? open && now < touched_ + kQuietMs : now < since_ + kWaitMs) return false;
    wanted_ = false;
    return true;
  }
  /// When done must run next (UINT64_MAX: not wanted).
  std::uint64_t deadline() const { return !wanted_ ? UINT64_MAX : opened_ ? touched_ + kQuietMs : since_ + kWaitMs; }
  /// The time before which the chip must not sleep deep (0: nothing keeps it awake): the keep awake of R21 b.
  std::uint64_t awake_until() const { return wanted_ ? deadline() : 0; }

 private:
  bool on_ = false;       ///< The transport runs on demand.
  bool wanted_ = false;   ///< A session is wanted now.
  bool opened_ = false;   ///< It opened since it was wanted.
  std::uint64_t since_ = 0, touched_ = 0;  ///< When it was wanted; the last traffic.
};

}  // namespace tpp::fw

#endif  // TPP_FW_LINKWANT_HPP_
