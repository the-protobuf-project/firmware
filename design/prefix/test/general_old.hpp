// general_old.hpp: the Traits of a tool that uses the OLDER general proto (the one the device has): the same messages in every world that includes it.
#ifndef TPP_PREFIX_TEST_GENERAL_OLD_HPP_
#define TPP_PREFIX_TEST_GENERAL_OLD_HPP_

#include "general_tool.hpp"

namespace prefix {

/// Svc is the generated General of the world, Table its table unit.
template <class SvcT, class Table>
struct OldGeneral {
  using Svc = SvcT;
  using Req = ::tpp::general::v1::ExecuteCommandRequest;
  using Rep = ::tpp::general::v1::ExecuteCommandResponse;
  using EvReq = ::tpp::general::v1::DeviceEventRequest;
  static constexpr tpp::link::Names kNames = Table::kNames;
  static constexpr std::uint32_t kSchema = Table::kSchemaDigest;
  /// The table of the world, as numbers.
  static TableInfo table() {
    return {static_cast<std::uint32_t>(Table::kTableSize), Table::kNamesDigest, Table::kSchemaDigest,
            std::vector<std::uint32_t>(Table::kPrefixDigests.begin(), Table::kPrefixDigests.end())};
  }
  /// Sets the member c of the command oneof; false for a member this proto does not have.
  static bool fill(Req& r, Cmd c, std::uint32_t value) {
    switch (c) {
      case Cmd::Reboot: r.which_command = tpp_general_v1_ExecuteCommandRequest_reboot_tag, r.command.reboot.hard = value != 0; return true;
      case Cmd::SetLogLevel: r.which_command = tpp_general_v1_ExecuteCommandRequest_set_log_level_tag, r.command.set_log_level.level = value; return true;
      default: return false;
    }
  }
  /// The member of the event oneof that is set.
  static EventSeen see(const EvReq& e) {
    if (e.which_event == tpp_general_v1_DeviceEventRequest_started_tag) return {Member::Started, e.event.started.reason};
    if (e.which_event == tpp_general_v1_DeviceEventRequest_battery_low_tag) return {Member::BatteryLow, e.event.battery_low.millivolts};
    return {Member::None, 0};
  }
};

}  // namespace prefix

#endif  // TPP_PREFIX_TEST_GENERAL_OLD_HPP_
