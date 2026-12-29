// host.hpp: the computer's end for the tests: the generated host side of Link (gen/test, role=host) over the other end of the wire in memory. Not part of the device.
#ifndef BUILDLIGHT_TEST_HOST_HPP_
#define BUILDLIGHT_TEST_HOST_HPP_

#include <cstdint>
#include <optional>

#include "buildlight.app.hpp"  // the sizes and the key of the device
#include "buildlight/v1/BuildLightHost.service.hpp"
#include "link/drivers/memory/memory.hpp"

namespace buildlight_test {

/// Bytes that a test chooses, sent as the payload of a call (a request of any shape).
struct Raw {
  std::uint8_t size = 0;    ///< How many bytes of data are sent.
  std::uint8_t data[64]{};  ///< The bytes.
};

/// The sizes of the host's link: the same table and channels, and room for a larger message than the device accepts, so that the host can try to send it.
inline constexpr tpp::link::Limits kHostLimits{.max_packet = 244, .mtu = 244, .channels = buildlight_host_table::kChannelsNeeded, .max_message = 64, .rx_slots = 1,
                                               .tx_slots = 1, .max_calls = 2, .handlers = buildlight_host_table::kRetired.size(), .stream = true, .stream_window = 0,
                                               .secure = buildlight::v1::kLimits.secure};

/// The same for a host that has no key (keyless): it speaks plain to a device with encryption.
inline constexpr tpp::link::Limits kKeylessLimits = [] {
  tpp::link::Limits l = kHostLimits;
  l.secure = false;
  return l;
}();

/// What the host knows of the last call it made.
struct Answer {
  bool done = false;                                       ///< The call has ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;     ///< How it ended.
  buildlight::v1::Light light = buildlight_v1_Light_init_zero;  ///< The light in the reply.
};

/// The host: opens its end of the wire, calls the methods, and keeps what came back.
class Host {
 public:
  /// Opens the link over end and takes the service; false when any of it failed. The end is borrowed, so that Reopen can use it again.
  bool Start(tpp::link::memory::End end);
  /// Closes the link and opens a new one over the same end: a host that comes back. False when it failed.
  bool Reopen();
  /// Runs the link at time now.
  void pump(std::uint64_t now) const { conn_.pump(now); }
  /// Calls ReportBuild; the reply lands in answer. The name is that of the light unless the test gives another.
  tpp::link::Status report(int phase, const char* build, std::uint64_t now, const char* name = "light");
  /// Calls GetLight.
  tpp::link::Status get(std::uint64_t now);
  /// Calls ShowColor.
  tpp::link::Status color(std::int32_t hue, std::int32_t saturation, std::int32_t brightness, std::uint64_t now, const char* name = "light");
  /// Calls ShowColor with raw bytes, which need not be a request.
  tpp::link::Status color_raw(const Raw& bytes, std::uint64_t now);
  /// Calls ReportBuild with raw bytes, which need not be a request.
  tpp::link::Status report_raw(const Raw& bytes, std::uint64_t now);
  /// Closes the link; the wire end stays.
  void Close() { conn_.close(); }
  Answer answer;        ///< What the last call got.
  bool opened = false;  ///< The session was opened (Ev::Open was seen).
  bool keyless = false; ///< Set before Start: the host has no key, also when the device has one (config/encryption.ini).

 private:
  /// Keeps what a call ended with.
  void Take(const tpp::link::Outcome<buildlight::v1::Light>& o) { answer = Answer{true, o.status, o.value}; }
  tpp::link::memory::End end_;                                  ///< The end of the wire.
  tpp::link::Storage<kHostLimits> store_;                       ///< All the memory of the host's link.
  tpp::link::Storage<kKeylessLimits> keyless_store_;            ///< The same without a key.
  tpp::link::Connection conn_;                                  ///< The link.
  std::optional<buildlight::v1::host_link::BuildLight> service_;  ///< The service on the link.
  tpp::link::Call call_;                                        ///< The call in flight; dropping it would cancel it, so it is kept until done.
};

}  // namespace buildlight_test

/// The codec of Raw: the bytes as they are. Decoding is never used (a Raw is only sent).
template <>
struct tpp::link::CodecFor<buildlight_test::Raw> {
  /// Copies the bytes into out; BufferTooSmall when they do not fit.
  static Result<std::size_t> encode(const buildlight_test::Raw& v, std::span<std::byte> out) {
    if (v.size > out.size()) return Status(Status::BufferTooSmall);
    for (std::size_t i = 0; i < v.size; ++i) out[i] = static_cast<std::byte>(v.data[i]);
    return std::size_t{v.size};
  }
  /// Refuses: nothing is decoded into a Raw.
  static Result<buildlight_test::Raw> decode(std::span<const std::byte>) { return Status(Status::InvalidArgument); }
};

#endif  // BUILDLIGHT_TEST_HOST_HPP_
