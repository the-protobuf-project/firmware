// host.hpp: the computer's end of Bench for the tests: the generated host side of Link (gen/test, role=host) over the other end of the wire in memory. It sends commands,
// keeps the last answer and the events. It is a stand-in for the real host program.
#ifndef BENCH_TEST_HOST_HPP_
#define BENCH_TEST_HOST_HPP_

#include <cstdint>
#include <optional>

#include "bench.app.hpp"  // the sizes and the key of the device
#include "link/drivers/memory/memory.hpp"
#include "tpp/firmware/device_codec.hpp"
#include "tpp/firmware/v1/DeviceHost.service.hpp"

namespace bench_test {

using Request = tpp::firmware::v1::ExecuteCommandRequest;    ///< One command.
using Response = tpp::firmware::v1::ExecuteCommandResponse;  ///< Its result.
using Event = tpp::firmware::v1::PublishEventRequest;        ///< One event.

/// Bytes that a test chooses, sent as a command: what a newer host would send.
struct Raw {
  std::uint8_t size = 0;    ///< How many bytes of data are sent.
  std::uint8_t data[240]{};  ///< The bytes, up to the largest message of the table.
};

/// The sizes of the host's link: the same table and channels.
inline constexpr tpp::link::Limits kHostLimits{.max_packet = 244, .mtu = 244, .channels = bench_host_table::kChannelsNeeded, .max_message = bench_host_table::kMaxMessage,
                                               .rx_slots = 1, .tx_slots = 1, .max_calls = 2, .handlers = bench_host_table::kHandlersNeeded, .stream = true, .stream_window = 0,
                                               .secure = ::bench::kLimits.secure};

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
  /// Opens the link over end and takes the service; false when any of it failed. The end is borrowed (Close leaves it open, so that Reopen can use it again).
  bool Start(tpp::link::memory::End end);
  /// Closes the link and opens a new one over the same end: a host that comes back. The events are kept. False when it failed.
  bool Reopen();
  /// Runs the link at time now.
  std::uint64_t pump(std::uint64_t now) const { return conn_.pump(now); }
  /// Sends a command. The result lands in answer. WouldBlock or NotOpen when it cannot go yet.
  tpp::link::Status send(const Request& request, std::uint64_t now);
  /// Sends raw bytes as a command.
  tpp::link::Status send_raw(const Raw& bytes, std::uint64_t now);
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
  tpp::link::memory::End end_;                                       ///< The end of the wire.
  tpp::link::Storage<kHostLimits> store_;                            ///< All the memory of the host's link.
  tpp::link::Connection conn_;                                       ///< The link.
  std::optional<tpp::firmware::v1::host_link::Device> service_;      ///< The service on the link.
  tpp::link::Call call_;                                             ///< The call in flight; dropping it would cancel it, so it is kept until done.
};

}  // namespace bench_test

/// The codec of Raw: the bytes as they are. Decoding is never used (a Raw is only sent).
template <>
struct tpp::link::CodecFor<bench_test::Raw> {
  /// Copies the bytes into out; BufferTooSmall when they do not fit.
  static Result<std::size_t> encode(const bench_test::Raw& v, std::span<std::byte> out) {
    if (v.size > out.size()) return Status(Status::BufferTooSmall);
    for (std::size_t i = 0; i < v.size; ++i) out[i] = static_cast<std::byte>(v.data[i]);
    return std::size_t{v.size};
  }
  /// Refuses: nothing sends a Raw to the host.
  static Result<bench_test::Raw> decode(std::span<const std::byte>) { return Status(Status::InvalidArgument); }
};

#endif  // BENCH_TEST_HOST_HPP_
