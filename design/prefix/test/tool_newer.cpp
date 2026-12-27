// tool_newer.cpp: the tool built from the NEWER general proto: same two rows, one more member in the command oneof (identify). Only the generated headers of "tn".
#include "general.service.hpp"  // gen/tn
#include "general_tool.hpp"

namespace prefix {
namespace {
/// The Traits of the newer proto: its messages have their own C prefix (tpp_general_newv1_), nanopb only; the wire is the same.
struct Newer {
  using Svc = w_tn::general::General;
  using Req = ::tpp::general::v1::ExecuteCommandRequest;
  using Rep = ::tpp::general::v1::ExecuteCommandResponse;
  using EvReq = ::tpp::general::v1::DeviceEventRequest;
  static constexpr tpp::link::Names kNames = tn_table::kNames;
  static constexpr std::uint32_t kSchema = tn_table::kSchemaDigest;
  static TableInfo table() {
    return {static_cast<std::uint32_t>(tn_table::kTableSize), tn_table::kNamesDigest, tn_table::kSchemaDigest,
            std::vector<std::uint32_t>(tn_table::kPrefixDigests.begin(), tn_table::kPrefixDigests.end())};
  }
  static bool fill(Req& r, Cmd c, std::uint32_t value) {
    switch (c) {
      case Cmd::Reboot: r.which_command = tpp_general_newv1_ExecuteCommandRequest_reboot_tag, r.command.reboot.hard = value != 0; return true;
      case Cmd::SetLogLevel: r.which_command = tpp_general_newv1_ExecuteCommandRequest_set_log_level_tag, r.command.set_log_level.level = value; return true;
      case Cmd::Identify: r.which_command = tpp_general_newv1_ExecuteCommandRequest_identify_tag, r.command.identify.seconds = value; return true;
      default: return false;
    }
  }
  static EventSeen see(const EvReq& e) {
    if (e.which_event == tpp_general_newv1_DeviceEventRequest_started_tag) return {Member::Started, e.event.started.reason};
    if (e.which_event == tpp_general_newv1_DeviceEventRequest_battery_low_tag) return {Member::BatteryLow, e.event.battery_low.millivolts};
    return {Member::None, 0};
  }
};
static_assert(tn_table::Fits(kLimits) && w_tn::general::General::Fits(kLimits), "the limits must fit the table and the service");
}  // namespace

std::unique_ptr<Tool> MakeToolNewer() { return std::make_unique<GeneralTool<Newer>>(); }

}  // namespace prefix
