// host.hpp: the computer's end of the gadget for the tests: the generated host side of Link (gen/test, role=host) over the other end of the wire in memory.
#ifndef GADGET_TEST_HOST_HPP_
#define GADGET_TEST_HOST_HPP_

#include <cstdint>
#include <optional>

#include "gadget.app.hpp"  // the sizes and the key of the device
#include "gadget/v1/GadgetHost.service.hpp"
#include "link/drivers/memory/memory.hpp"

namespace gadget_test {

/// The sizes of the host's link: the same table and channels as the device's, one call at a time.
inline constexpr tpp::link::Limits kHostLimits{.max_packet = 244, .mtu = 244, .channels = gadget_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                               .tx_slots = 1, .max_calls = 2, .handlers = gadget_host_table::kRetired.size(), .stream = true, .stream_window = 0,
                                               .secure = gadget::v1::kLimits.secure};

/// What the host knows of the last call it made.
struct Answer {
  bool done = false;                                    ///< The call has ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How it ended.
  std::int32_t presses = 0;                            ///< presses of the reply.
  std::int32_t releases = 0;                           ///< releases of the reply.
  std::int32_t sensor_mv = 0;                          ///< sensor_mv of the reply.
  std::int32_t dim_permille = 0;                       ///< dim_permille of the reply.
};

/// The host: opens its end of the wire, calls the methods of the gadget, and keeps what came back.
class Host {
 public:
  /// Opens the link over end and takes the service; false when any of it failed.
  bool Start(tpp::link::memory::End end);
  /// Runs the link at time now; returns when to come back (UINT64_MAX: only an event).
  std::uint64_t pump(std::uint64_t now) const { return conn_.pump(now); }
  /// Calls GetGadgetState for the state named "gadgetState". The reply lands in answer.
  tpp::link::Status get(std::uint64_t now);
  /// Calls AdjustDimmer to permille.
  tpp::link::Status adjust_dimmer(std::int32_t permille, std::uint64_t now);
  /// Closes the link; the wire end stays.
  void Close() { conn_.close(); }
  Answer answer;        ///< What the last call got.
  bool opened = false;  ///< The session was opened (Ev::Open was seen).

 private:
  /// Keeps what a call ended with.
  void Take(const tpp::link::Outcome<gadget::v1::GadgetState>& o);
  tpp::link::Storage<kHostLimits> store_;                      ///< All the memory of the host's link.
  tpp::link::Connection conn_;                                 ///< The link.
  std::optional<gadget::v1::host_link::Gadget> service_;       ///< The service on the link.
  tpp::link::Call call_;                                       ///< The call in flight; dropping it would cancel it, so it is kept until done.
};

}  // namespace gadget_test

#endif  // GADGET_TEST_HOST_HPP_
