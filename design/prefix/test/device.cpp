// device.cpp: the product device: general + product (4 rows), as the product's firmware would serve them. Includes only the generated headers of "dev".
#include <optional>

#include "general.service.hpp"  // gen/dev
#include "iface.hpp"
#include "parking.service.hpp"

namespace prefix {
namespace {
namespace gen = w_dev::general;
namespace par = w_dev::parking;
static_assert(dev_table::Fits(kLimits) && gen::General::Fits(kLimits) && par::Parking::Fits(kLimits), "the limits must fit the table and the services");

/// The status that the device answers when no member of the command oneof is set after decoding (an unknown member was skipped): the sketch's choice, not Link's.
constexpr tpp::link::Rpc kNoMember = tpp::link::Rpc::Unimplemented;

class ProductDevice final : public Device {
 public:
  bool start(tpp::link::memory::End end) override {
    table = {static_cast<std::uint32_t>(dev_table::kTableSize), dev_table::kNamesDigest, dev_table::kSchemaDigest,
             std::vector<std::uint32_t>(dev_table::kPrefixDigests.begin(), dev_table::kPrefixDigests.end())};
    const tpp::link::Config config{.names = dev_table::kNames, .schema_digest = dev_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
    if (!open_link(end, config)) return false;
    general_.emplace(gen::General::Use(conn(), gen::General::Codecs{}));
    parking_.emplace(par::Parking::Use(conn(), par::Parking::Codecs{}));
    if (!general_->status().ok() || !parking_->status().ok()) return false;
    tpp::link::Status s = general_->ExecuteCommand().Serve([this](const ::tpp::general::v1::ExecuteCommandRequest& q, tpp::link::Reply<::tpp::general::v1::ExecuteCommandResponse> reply) {
      return Execute(q, reply);
    });
    if (s) s = parking_->GetDistance().Serve([this](const ::acme::parking::v1::GetDistanceRequest&, tpp::link::Reply<::acme::parking::v1::GetDistanceResponse> reply) {
      ++product_calls;
      return reply.ok({.millimetres = 420}).ok() ? tpp::link::Status(tpp::link::Status::Ok) : tpp::link::Status(tpp::link::Status::Busy);
    });
    if (s) s = parking_->SetThreshold().Serve([this](const ::acme::parking::v1::SetThresholdRequest& q, tpp::link::Reply<::acme::parking::v1::SetThresholdResponse> reply) {
      ++product_calls;
      return reply.ok({.millimetres = q.millimetres}).ok() ? tpp::link::Status(tpp::link::Status::Ok) : tpp::link::Status(tpp::link::Status::Busy);
    });
    return s.ok();
  }
  tpp::link::Status send_event(Member m, std::uint32_t value, std::uint64_t now) override {
    ::tpp::general::v1::DeviceEventRequest e{};
    if (m == Member::Started) e.which_event = tpp_general_v1_DeviceEventRequest_started_tag, e.event.started.reason = value;
    if (m == Member::BatteryLow) e.which_event = tpp_general_v1_DeviceEventRequest_battery_low_tag, e.event.battery_low.millivolts = value;
    return general_->DeviceEvent().Send(e, now);
  }
  tpp::link::Status send_on_id(std::uint32_t id, std::uint64_t now) override {
    return conn()->publish(tpp::link::Topic<::tpp::general::v1::DeviceEventRequest>{.id = id, .channel = 1}, ::tpp::general::v1::DeviceEventRequest{}, now);
  }

 private:
  /// Answers ExecuteCommand from what nanopb decoded: the member that is set, or none.
  tpp::link::Status Execute(const ::tpp::general::v1::ExecuteCommandRequest& q, const tpp::link::Reply<::tpp::general::v1::ExecuteCommandResponse>& reply) {
    ::tpp::general::v1::ExecuteCommandResponse rep{};
    if (q.which_command == tpp_general_v1_ExecuteCommandRequest_reboot_tag) {
      commands.push_back(Cmd::Reboot), rep.accepted = true, rep.detail = q.command.reboot.hard ? 1 : 0;
    } else if (q.which_command == tpp_general_v1_ExecuteCommandRequest_set_log_level_tag) {
      commands.push_back(Cmd::SetLogLevel), rep.accepted = true, rep.detail = q.command.set_log_level.level;
    } else {
      commands.push_back(Cmd::None);
      return reply.fail(kNoMember).ok() ? tpp::link::Status(tpp::link::Status::Ok) : tpp::link::Status(tpp::link::Status::Busy);
    }
    return reply.ok(rep).ok() ? tpp::link::Status(tpp::link::Status::Ok) : tpp::link::Status(tpp::link::Status::Busy);
  }
  std::optional<gen::General> general_;  ///< The general service on the link.
  std::optional<par::Parking> parking_;  ///< The product service on the link.
};
}  // namespace

std::unique_ptr<Device> MakeDevice() { return std::make_unique<ProductDevice>(); }

}  // namespace prefix
