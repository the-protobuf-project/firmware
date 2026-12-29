// host.hpp: the computer's end of Dial for the tests: the generated host side of Link (gen/test, role=host) over the other end of the wire in memory. It sends commands,
// keeps the last answer and the events. It is a stand-in for the real host program.
#ifndef DIAL_TEST_HOST_HPP_
#define DIAL_TEST_HOST_HPP_

#include <cstdint>
#include <optional>

#include "dial.app.hpp"  // the sizes and the key of the device
#include "link/drivers/memory/memory.hpp"
#include "tpp/firmware/device_codec.hpp"
#include "tpp/firmware/v1/DeviceHost.service.hpp"

namespace dial_test {

using Request = tpp::firmware::v1::ExecuteCommandRequest;    ///< One command.
using Response = tpp::firmware::v1::ExecuteCommandResponse;  ///< Its result.
using Event = tpp::firmware::v1::PublishEventRequest;        ///< One event.

/// The sizes of the host's link: the same table and channels.
inline constexpr tpp::link::Limits kHostLimits{.max_packet = 244, .mtu = 244, .channels = dial_host_table::kChannelsNeeded, .max_message = dial_host_table::kMaxMessage,
                                               .rx_slots = 1, .tx_slots = 1, .max_calls = 2, .handlers = dial_host_table::kHandlersNeeded, .stream = true, .stream_window = 0,
                                               .secure = ::dial::v1::kLimits.secure};

/// What the host knows of the last command it sent.
struct Answer {
  bool done = false;                                    ///< The call has ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How it ended.
  Response value = tpp_firmware_v1_ExecuteCommandResponse_init_zero;  ///< The result, when the status is Ok.
};

/// The host: opens its end of the wire, sends commands, and keeps what came back.
class Host {
 public:
  static constexpr std::size_t kEvents = 32;  ///< Events that are kept.
  /// Opens the link over end and takes the service; false when any of it failed. The end is borrowed.
  bool Start(tpp::link::memory::End end);
  /// Runs the link at time now.
  std::uint64_t pump(std::uint64_t now) const { return conn_.pump(now); }
  /// Sends a command. The result lands in answer. WouldBlock or NotOpen when it cannot go yet.
  tpp::link::Status send(const Request& request, std::uint64_t now);
  /// Closes the link; the wire end stays.
  void Close() { conn_.close(); }
  /// How many events of this member (a tag of PublishEventRequest) came.
  int count(pb_size_t tag) const;
  /// The newest event of this member; a zero event when none came.
  Event last(pb_size_t tag) const;

  Answer answer;            ///< What the last command got.
  Event events[kEvents]{};  ///< The events, in the order they came.
  std::size_t nevents = 0;  ///< How many.
  bool opened = false;      ///< The session was opened (Ev::Open was seen).

 private:
  /// Keeps what a call ended with.
  void Take(const tpp::link::Outcome<Response>& o) { answer = Answer{true, o.status, o.value}; }
  tpp::link::Storage<kHostLimits> store_;                            ///< All the memory of the host's link.
  tpp::link::Connection conn_;                                       ///< The link.
  std::optional<tpp::firmware::v1::host_link::Device> service_;      ///< The service on the link.
  tpp::link::Call call_;                                             ///< The call in flight; dropping it would cancel it, so it is kept until done.
};

}  // namespace dial_test

#endif  // DIAL_TEST_HOST_HPP_
