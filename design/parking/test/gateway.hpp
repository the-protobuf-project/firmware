// gateway.hpp: the host plays the gateway (R21). It connects only after the device asked for the link, kConnectMs later, as a radio connection takes time; with no
// gateway in range it never connects. Once a session is open it may send one command it has ready (a setting_write), which is what the quiet window of R21 d is for.
#ifndef TPP_FW_TEST_GATEWAY_HPP_
#define TPP_FW_TEST_GATEWAY_HPP_

#include <algorithm>
#include <optional>

#include "host.hpp"

namespace tpp_fw_test {

/// The behaviour of the host as a gateway. The host's own link is built at each boot; this decides when it is pumped.
class Gateway {
 public:
  static constexpr std::uint64_t kConnectMs = 100;  ///< Time from "the device wants the link" to "the gateway answers".

  bool present = true;                  ///< False: no gateway in range, nobody ever connects.
  std::optional<CommandRequest> ready;  ///< A command it sends in the first session that opens, until it has been answered.

  /// A new boot of the device: the host's link was built again and is not pumped yet.
  void Boot() { on_ = was_wanted_ = asked_ = false, connect_at_ = 0; }
  /// How many times it connected, in all boots.
  std::uint32_t connects() const { return connects_; }

  /// One step at time now; wanted says whether the device asks for the link; device_up() tells the device's link that the transport is connected again (a memory wire
  /// starts a link only once; a real transport says it at each connection). Returns when to come back (UINT64_MAX: nothing to wait for).
  template <class F>
  std::uint64_t Step(Host& host, bool wanted, std::uint64_t now, const F& device_up) {
    if (wanted && !was_wanted_ && present) connect_at_ = now + kConnectMs;
    was_wanted_ = wanted;
    if (connect_at_ != 0 && now >= connect_at_) {
      connect_at_ = 0;
      ++connects_;
      if (on_) (host.begin_session(host.opens + 1000, now), device_up());  // a second session in the same boot: both ends of the wire connect again  // a second session in the same boot: a new handshake over the same wire
      on_ = true;
    }
    std::uint64_t next = connect_at_ != 0 ? connect_at_ : UINT64_MAX;
    if (!on_) return next;
    if (ready && host.opened && !asked_) asked_ = host.command(*ready, now).ok();
    if (asked_ && host.command_answer.done) ready.reset();  // taken: not sent again
    return std::min(next, host.pump(now));
  }

 private:
  bool on_ = false;                 ///< The host is connected in this boot: it is pumped.
  bool was_wanted_ = false;         ///< The device wanted the link at the last step.
  bool asked_ = false;              ///< The ready command was sent in this boot.
  std::uint64_t connect_at_ = 0;    ///< When it will connect (0: not waiting).
  std::uint32_t connects_ = 0;      ///< Connections made, in all boots.
};

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_GATEWAY_HPP_
