// helpers.hpp: what the tests of the parking sensor share: the times of a fresh device, a script for a part, the standard commands setting_read and setting_write,
// and the times at which a part was read. Times are milliseconds. The device starts at 1000; with the defaults (30 s) it measures at 31000, 61000, 91000, ... and the third
// equal reading (at 91000) decides.
#ifndef TPP_FW_TEST_HELPERS_HPP_
#define TPP_FW_TEST_HELPERS_HPP_

#include <cstdint>
#include <cstring>
#include <initializer_list>
#include <vector>

#include "check.hpp"
#include "rig.hpp"

namespace tpp_fw_test {

using tpp::link::Rpc;
namespace pv = parking::v1;

inline constexpr std::uint64_t kPeriod = 30000;       ///< The measuring interval of the defaults.
inline constexpr std::uint64_t kSettled = 91500;      ///< After the third reading of a fresh device, and before the fourth.
inline constexpr std::uint64_t kHeartbeat = 991000;   ///< The heartbeat after the change at 91000: 900 s later.

inline constexpr std::uint32_t kFail = UINT32_MAX;  ///< In a script: a reading that fails.

/// The next readings of a part, one for each alarm, then every one the same (hold_mm). A reading of kFail fails.
inline void Script(tpp::fw::sim::ScriptedDistance& part, std::initializer_list<std::uint32_t> readings, std::uint32_t hold_mm) {
  for (const std::uint32_t mm : readings) EXPECT_TRUE(mm == kFail ? part.then_failure() : part.then(mm));
  part.hold(hold_mm);
}

/// The i-th report that the host got.
inline const pv::ReportBayRequest& Report(const Rig& r, std::size_t i) { return r.host.reports[i]; }

/// A command with the member set (the union stays zero).
inline CommandRequest Member(pb_size_t tag) {
  CommandRequest q = tpp_firmware_v1_ExecuteCommandRequest_init_zero;
  q.which_command = tag;
  return q;
}

/// What a setting command answered.
struct Setting {
  bool answered = false;       ///< The call returned Ok and the reply is the member that was asked for.
  int code = -1;               ///< The google.rpc.Code of the reply.
  std::int32_t value = 0;      ///< The value (setting_read, when it has one).
  char text[25] = {};          ///< The text of the reply.
};

/// Reads the setting number by the standard command setting_read.
inline Setting ReadSetting(Rig& r, std::int32_t number) {
  CommandRequest q = Member(tpp_firmware_v1_ExecuteCommandRequest_setting_read_tag);
  q.command.setting_read.number = number;
  Setting s;
  if (!r.Command(q) || r.host.command_answer.status != Rpc::Ok) return s;
  const auto& reply = r.host.command_answer.result;
  s.answered = reply.which_reply == tpp_firmware_v1_ExecuteCommandResponse_setting_read_tag;
  s.code = reply.reply.setting_read.status;
  s.value = reply.reply.setting_read.value.value.signed_value;
  std::strcpy(s.text, reply.reply.setting_read.text);
  return s;
}

/// The standard command setting_write for the setting number; member is the member of SettingValue (the signed one is the right one).
inline CommandRequest SettingWrite(std::int32_t number, std::int32_t value, pb_size_t member = tpp_firmware_v1_SettingValue_signed_value_tag) {
  CommandRequest q = Member(tpp_firmware_v1_ExecuteCommandRequest_setting_write_tag);
  q.command.setting_write.number = number;
  q.command.setting_write.has_value = true;
  q.command.setting_write.value.which_value = member;
  q.command.setting_write.value.value.signed_value = value;
  return q;
}

/// Writes the setting number through the rig and reads what the device answered.
inline Setting WriteSetting(Rig& r, std::int32_t number, std::int32_t value, pb_size_t member = tpp_firmware_v1_SettingValue_signed_value_tag) {
  const CommandRequest q = SettingWrite(number, value, member);
  Setting s;
  if (!r.Command(q) || r.host.command_answer.status != Rpc::Ok) return s;
  const auto& reply = r.host.command_answer.result;
  s.answered = reply.which_reply == tpp_firmware_v1_ExecuteCommandResponse_setting_write_tag;
  s.code = reply.reply.setting_write.status;
  std::strcpy(s.text, reply.reply.setting_write.text);
  return s;
}

/// Moves the clock one millisecond at a time for ms and gives the times at which the upper part was read.
inline std::vector<std::uint64_t> ReadTimes(Rig& r, std::uint32_t ms) {
  std::vector<std::uint64_t> times;
  std::size_t seen = r.app.parts.upper.reads();
  for (std::uint32_t i = 0; i < ms; ++i) {
    r.RunTo(r.now + 1);
    if (r.app.parts.upper.reads() != seen) times.push_back(r.now);
    seen = r.app.parts.upper.reads();
  }
  return times;
}

/// A fresh device, open, and settled: both levels Free at 1500 mm. Reports so far: the start report and one change (at 91000).
inline bool Settled(Rig& r) {
  if (!r.Start() || !r.RunOpen()) return false;
  r.RunTo(kSettled);
  return r.host.report_count == 2;
}

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_HELPERS_HPP_
