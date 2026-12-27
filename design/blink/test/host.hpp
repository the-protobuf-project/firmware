// host.hpp: the computer's end of Blink, on the service that protoc-gen-link wrote for role=host (gen/host, its own namespace blink::v1::host_link).
#ifndef TPP_FW_TEST_HOST_HPP_
#define TPP_FW_TEST_HOST_HPP_

#include <cstring>

#include "blink/v1/blink_host.service.hpp"  // Link's output, role=host
#include "link/drivers/memory/memory.hpp"

namespace tpp_fw_test {

namespace hl = blink::v1::host_link;  ///< Link's generated names for the host side.

/// The sizes of the host's link, from the numbers Link generated for it.
inline constexpr tpp::link::Limits kHostLimits{.max_packet = 244, .mtu = 244, .channels = blink_host_table::kChannelsNeeded, .max_message = blink_host_table::kMaxMessage,
                                               .rx_slots = 1, .tx_slots = 1, .max_calls = 2, .handlers = blink_host_table::kHandlersNeeded, .stream_window = 0};
static_assert(blink_host_table::Fits(kHostLimits) && hl::Blink::Fits(kHostLimits));

/// What the host knows of the last call it made.
struct Answer {
  bool done = false;                                 ///< The call has ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How it ended.
  bool on = false;                                   ///< The state of the LED in the reply (only when status is Ok).
  char name[9] = {};                                 ///< The name in the reply.
};

/// The host: opens its end of the wire, calls GetLed and SwitchLed, and keeps what came back.
class Host {
 public:
  /// Opens the link over end (which it takes over) and takes the service; false when any of it failed.
  bool Start(tpp::link::memory::End end) {
    const tpp::link::Config settings{.names = blink_host_table::kNames, .schema_digest = blink_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
    auto made = tpp::link::memory::Connect(store_, end, settings);
    if (!made) return false;
    conn_ = made.value();
    service_.emplace(hl::Blink::Use(conn_, hl::Blink::Codecs{}));
    conn_->on_event([this](const tpp::link::Event& e) { opened = opened || e.code == tpp::link::Ev::Open; });
    return service_->status().ok();
  }
  /// Runs the link at time now; returns when to come back (UINT64_MAX: only an event).
  std::uint64_t pump(std::uint64_t now) const { return conn_.pump(now); }
  /// Calls GetLed. The reply lands in answer. WouldBlock or NotOpen when it cannot go yet; call again.
  tpp::link::Status get_led(std::uint64_t now) {
    blink::v1::GetLedRequest req = blink_v1_GetLedRequest_init_zero;
    std::memcpy(req.name, "led", 4);
    answer = Answer{};
    auto c = service_->GetLed().Call(req, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
    if (c) call_ = std::move(c.value());
    return c.status();
  }
  /// Calls SwitchLed with on. The reply lands in answer.
  tpp::link::Status switch_led(bool on, std::uint64_t now) {
    blink::v1::SwitchLedRequest req = blink_v1_SwitchLedRequest_init_zero;
    std::memcpy(req.name, "led", 4);
    req.on = on;
    answer = Answer{};
    auto c = service_->SwitchLed().Call(req, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
    if (c) call_ = std::move(c.value());
    return c.status();
  }
  /// Closes the link; the wire end goes with it.
  void Close() { conn_.close(); }
  /// The connection, for a test that looks at the link.
  const tpp::link::Connection& conn() const { return conn_; }
  Answer answer;        ///< What the last call got.
  bool opened = false;  ///< The session was opened (Ev::Open was seen).

 private:
  /// Keeps what a call ended with.
  void Take(const tpp::link::Outcome<blink::v1::Led>& o) {
    answer.done = true, answer.status = o.status, answer.on = o.value.on;
    std::memcpy(answer.name, o.value.name, sizeof answer.name);
  }
  tpp::link::Storage<kHostLimits> store_;          ///< All the memory of the host's link.
  tpp::link::Connection conn_;                     ///< The link.
  std::optional<hl::Blink> service_;               ///< The service on the link.
  tpp::link::Call call_;                           ///< The call in flight; dropping it would cancel the call, so it is kept until done.
};

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_HOST_HPP_
