// host.hpp: the computer's end of the parking sensor, on the two services that protoc-gen-link wrote for role=host (gen/host, own namespaces host_link): it subscribes
// to the topic ReportBay and keeps every report, and it calls GetBay and ExecuteCommand and keeps the last answer of each.
#ifndef TPP_FW_TEST_HOST_HPP_
#define TPP_FW_TEST_HOST_HPP_

#include <array>
#include <cstdio>
#include <optional>

#include "codecs.hpp"  // the device's generated headers and the codecs: the host uses the same ones
#include "link/drivers/memory/memory.hpp"
#include "parking/v1/ParkingHost.service.hpp"  // Link's output, role=host
#include "tpp/firmware/v1/DeviceHost.service.hpp"

namespace tpp_fw_test {

namespace hp = parking::v1::host_link;          ///< Link's generated names for the host side of Parking.
namespace hd = tpp::firmware::v1::host_link;    ///< Link's generated names for the host side of the standard service.
using CommandRequest = tpp::firmware::v1::ExecuteCommandRequest;
using CommandResult = tpp::firmware::v1::ExecuteCommandResponse;

/// The sizes of the host's link, from the numbers Link generated for it.
inline constexpr tpp::link::Limits kHostLimits{.max_packet = 244, .mtu = 244, .channels = link_host_table::kChannelsNeeded, .max_message = link_host_table::kMaxMessage,
                                               .rx_slots = 1, .tx_slots = 1, .max_calls = 2, .handlers = link_host_table::kHandlersNeeded, .stream_window = 0};
static_assert(link_host_table::Fits(kHostLimits) && hp::Parking::Fits(kHostLimits) && hd::Device::Fits(kHostLimits));
// would-generate/codecs.hpp takes the bounds of the messages from the device's headers, and the host's codecs are the same ones: the bounds must be equal.
static_assert(hp::kBayMaxSize == link_product::kBayMaxSize && hp::kGetBayRequestMaxSize == link_product::kGetBayRequestMaxSize &&
              hp::kReportBayRequestMaxSize == link_product::kReportBayRequestMaxSize);
static_assert(hd::kExecuteCommandRequestMaxSize == link_std::kExecuteCommandRequestMaxSize && hd::kExecuteCommandResponseMaxSize == link_std::kExecuteCommandResponseMaxSize);
static_assert(link_host_table::kSchemaDigest == link_table::kSchemaDigest && link_host_table::kNamesDigest == link_table::kNamesDigest);

/// What the host knows of its last GetBay.
struct BayAnswer {
  bool done = false;                                    ///< The call has ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How it ended.
  parking::v1::Bay bay{};                               ///< The reply (only when status is Ok).
};

/// What the host knows of its last ExecuteCommand.
struct CommandAnswer {
  bool done = false;                                    ///< The call has ended.
  tpp::link::Rpc status = tpp::link::Rpc::Unavailable;  ///< How it ended.
  CommandResult result{};                               ///< The reply (only when status is Ok).
};

/// The host: opens its end of the wire and keeps what came.
class Host {
 public:
  static constexpr std::size_t kReports = 64;  ///< Reports that are kept; later ones are counted.

  /// Opens the link over end (which it takes over), takes both services and subscribes to ReportBay; false when any of it failed.
  bool Start(tpp::link::memory::End end) {
    const tpp::link::Config config{.names = link_host_table::kNames, .schema_digest = link_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
    auto made = tpp::link::memory::Connect(store_, end, config);
    if (!made) return false;
    conn_ = made.value();
    parking_.emplace(hp::Parking::Use(conn_, hp::Parking::Codecs{}));
    device_.emplace(hd::Device::Use(conn_, hd::Device::Codecs{}));
    conn_->on_event([this](const tpp::link::Event& e) {
      opened = opened || e.code == tpp::link::Ev::Open;
      if (e.code == tpp::link::Ev::Open) ++opens;
    });
    const tpp::link::Status sub = parking_->ReportBay().Subscribe([this](const parking::v1::ReportBayRequest& report) {
      if (report_count < kReports) (reports[report_count] = report, heard_at[report_count] = heard_);
      ++report_count;
    });
    return parking_->status().ok() && device_->status().ok() && sub.ok();
  }
  /// Runs the link at time now; returns when to come back (UINT64_MAX: only an event).
  std::uint64_t pump(std::uint64_t now) {
    heard_ = now;
    return conn_.pump(now);
  }
  /// Calls GetBay for the bay called name. The reply lands in bay_answer.
  tpp::link::Status get_bay(const char* name, std::uint64_t now) {
    parking::v1::GetBayRequest request = parking_v1_GetBayRequest_init_zero;
    std::snprintf(request.name, sizeof request.name, "%s", name);
    bay_answer = BayAnswer{};
    auto c = parking_->GetBay().Call(request, [this](const tpp::link::Outcome<parking::v1::Bay>& o) { bay_answer = BayAnswer{true, o.status, o.value}; }, now);
    if (c) bay_call_ = std::move(c.value());
    return c.status();
  }
  /// Calls ExecuteCommand. The reply lands in command_answer.
  tpp::link::Status command(const CommandRequest& request, std::uint64_t now) {
    command_answer = CommandAnswer{};
    auto c = device_->ExecuteCommand().Call(request, [this](const tpp::link::Outcome<CommandResult>& o) { command_answer = CommandAnswer{true, o.status, o.value}; }, now);
    if (c) command_call_ = std::move(c.value());
    return c.status();
  }
  /// Closes the session only: a CLOSE goes to the device when the link is pumped; the wire stays. The device then sees its session end (Ev::Lost).
  tpp::link::Status end_session(std::uint64_t now) { return conn_->close(0, now); }
  /// Starts a new handshake over the same wire after end_session; nonce is not 0 and not the last one.
  tpp::link::Status begin_session(std::uint32_t nonce, std::uint64_t now) { return conn_->up(nonce, now); }
  /// Closes the link; the wire end goes with it.
  void close() { conn_.close(); }

  BayAnswer bay_answer;                                       ///< What the last GetBay got.
  CommandAnswer command_answer;                               ///< What the last ExecuteCommand got.
  std::array<parking::v1::ReportBayRequest, kReports> reports{};  ///< The reports, in the order they came.
  std::size_t report_count = 0;                               ///< How many came.
  std::array<std::uint64_t, kReports> heard_at{};             ///< The time of the pump in which each report came.
  bool opened = false;                                        ///< The session was opened (Ev::Open was seen).
  std::uint32_t opens = 0;                                    ///< How many times a session opened.

 private:
  std::uint64_t heard_ = 0;                   ///< The time of the latest pump.
  tpp::link::Storage<kHostLimits> store_;     ///< All the memory of the host's link.
  tpp::link::Connection conn_;                ///< The link.
  std::optional<hp::Parking> parking_;        ///< The product service on the link.
  std::optional<hd::Device> device_;          ///< The standard service on the link.
  tpp::link::Call bay_call_;                  ///< The GetBay in flight; dropping it would cancel the call, so it is kept.
  tpp::link::Call command_call_;              ///< The ExecuteCommand in flight.
};

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_HOST_HPP_
