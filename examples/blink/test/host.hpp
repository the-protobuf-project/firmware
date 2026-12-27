// host.hpp: the computer's end of Blink for the tests: the generated host side of Link (gen/test, role=host) over the other end of the wire in memory, and the calls that
// a bad host would make. It is a stand-in for the real host program; it is not part of the device.
#ifndef BLINK_TEST_HOST_HPP_
#define BLINK_TEST_HOST_HPP_

#include <cstdint>
#include <optional>

#include "blink.codec.hpp"
#include "blink/v1/BlinkHost.service.hpp"
#include "link/drivers/memory/memory.hpp"

namespace blink_test {

/// Bytes that a test chooses, sent as the payload of a call (a request of any shape).
struct Raw {
  std::uint8_t size = 0;      ///< How many bytes of data are sent.
  std::uint8_t data[32]{};    ///< The bytes.
};

/// The sizes of the host's link: the same table and channels, and room for a larger message than the device accepts, so that the host can try to send it.
inline constexpr tpp::link::Limits kHostLimits{.max_packet = 244, .mtu = 244, .channels = blink_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                               .tx_slots = 1, .max_calls = 2, .handlers = blink_host_table::kRetired.size(), .stream = true, .stream_window = 0};

/// What the host knows of the last call it made.
struct Answer {
  bool done = false;                                    ///< The call has ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How it ended.
  bool on = false;                                      ///< The state of the LED in the reply.
  char name[9]{};                                       ///< The name in the reply.
};

/// The host: opens its end of the wire, calls the methods of Blink, and keeps what came back.
class Host {
 public:
  /// Opens the link over end and takes the service; false when any of it failed. The end is borrowed (Close leaves it open, so that Reopen can use it again).
  bool Start(tpp::link::memory::End end);
  /// Closes the link and opens a new one over the same end: a host that comes back. False when it failed.
  bool Reopen();
  /// Runs the link at time now; returns when to come back (UINT64_MAX: only an event).
  std::uint64_t pump(std::uint64_t now) const { return conn_.pump(now); }
  /// Calls SwitchLed for the LED named "led". The reply lands in answer. WouldBlock or NotOpen when it cannot go yet.
  tpp::link::Status switch_led(bool on, std::uint64_t now);
  /// Calls GetLed for the LED named "led".
  tpp::link::Status get_led(std::uint64_t now);
  /// Calls SwitchLed for a LED with another name (at most 8 bytes).
  tpp::link::Status switch_named(const char* name, std::uint64_t now);
  /// Calls id 32 (Device.ExecuteCommand), the standard service that this build does not implement. The request is an empty GetLedRequest: the payload is not read.
  tpp::link::Status call_standard(std::uint64_t now);
  /// Calls an id that is not in the table: Link refuses it before anything is sent (UnknownId).
  tpp::link::Status call_unknown_id(std::uint64_t now);
  /// Calls SwitchLed (id 35) with the raw bytes, which need not be a request.
  tpp::link::Status call_raw(const Raw& bytes, std::uint64_t now);
  /// Closes the link; the wire end stays.
  void Close() { conn_.close(); }
  /// The connection, for a test that looks at the link.
  const tpp::link::Connection& conn() const { return conn_; }
  Answer answer;        ///< What the last call got.
  bool opened = false;  ///< The session was opened (Ev::Open was seen).

 private:
  /// Keeps what a call ended with.
  void Take(const tpp::link::Outcome<blink::v1::Led>& o);
  tpp::link::memory::End end_;                                   ///< The end of the wire.
  tpp::link::Storage<kHostLimits> store_;                        ///< All the memory of the host's link.
  tpp::link::Connection conn_;                                   ///< The link.
  std::optional<blink::v1::host_link::Blink> service_;           ///< The service on the link.
  tpp::link::Call call_;                                         ///< The call in flight; dropping it would cancel it, so it is kept until done.
};

}  // namespace blink_test

/// The codec of Raw: the bytes as they are. Decoding is never used (a Raw is only sent).
template <>
struct tpp::link::CodecFor<blink_test::Raw> {
  /// Copies the bytes into out; BufferTooSmall when they do not fit.
  static Result<std::size_t> encode(const blink_test::Raw& v, std::span<std::byte> out) {
    if (v.size > out.size()) return Status(Status::BufferTooSmall);
    for (std::size_t i = 0; i < v.size; ++i) out[i] = static_cast<std::byte>(v.data[i]);
    return std::size_t{v.size};
  }
  /// Gives the bytes back in a Raw; InvalidArgument when there are more than a Raw holds.
  static Result<blink_test::Raw> decode(std::span<const std::byte> in) {
    blink_test::Raw v;
    if (in.size() > sizeof v.data) return Status(Status::InvalidArgument);
    for (std::size_t i = 0; i < in.size(); ++i) v.data[i] = static_cast<std::uint8_t>(in[i]);
    v.size = static_cast<std::uint8_t>(in.size());
    return v;
  }
};

#endif  // BLINK_TEST_HOST_HPP_
