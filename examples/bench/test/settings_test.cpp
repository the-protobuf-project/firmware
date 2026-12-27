// settings_test.cpp: the setting commands over the link: list, read, write, reset, the event, the secret, and every refusal of a value.
#include "settings_rig.hpp"

using namespace bench_test;

namespace {
constexpr pb_size_t kChanged = tpp_firmware_v1_PublishEventRequest_setting_changed_tag;  ///< The event "setting_changed".
constexpr int kOk = google_rpc_Code_OK;                                                  ///< The command did its job.
/// True when the bytes of thing hold the secret text.
template <class T>
bool Holds(const T& thing, const char* text) {
  const auto* p = reinterpret_cast<const char*>(&thing);
  for (std::size_t i = 0; i + std::strlen(text) <= sizeof thing; ++i) {
    if (std::memcmp(p + i, text, std::strlen(text)) == 0) return true;
  }
  return false;
}
}  // namespace

TEST(SettingCommands, AreSupportedAndListedFourAtATime) {
  auto k = OpenKept();
  const auto c = k->rig().Do(Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag)).reply.supported.commands;
  EXPECT_TRUE(c.setting_list && c.setting_read && c.setting_write && c.settings_reset && c.claim);
  const auto one = k->rig().Do(ListSettings(0)).reply.setting_list;
  EXPECT_EQ(one.status, google_rpc_Code_OK);
  ASSERT_EQ(one.entries_count, 4);
  EXPECT_EQ(one.next_number, kLabel);
  EXPECT_EQ(one.entries[0].number, kInterval);
  EXPECT_EQ(one.entries[0].value.value.signed_value, 30);
  EXPECT_EQ(one.entries[1].value.which_value, tpp_firmware_v1_SettingValue_flag_tag);
  EXPECT_EQ(one.entries[2].value.which_value, tpp_firmware_v1_SettingValue_unsigned_value_tag);
  EXPECT_EQ(one.entries[3].value.which_value, tpp_firmware_v1_SettingValue_bytes_value_tag);
  const auto two = k->rig().Do(ListSettings(one.next_number)).reply.setting_list;
  ASSERT_EQ(two.entries_count, 2);
  EXPECT_EQ(two.next_number, 0);
  EXPECT_EQ(two.entries[0].number, kPin);
  EXPECT_FALSE(two.entries[0].has_value);  // the secret: its number and no value
  EXPECT_EQ(two.entries[1].number, kHold);
  EXPECT_EQ(two.entries[1].value.value.unsigned_value, 5000);
  EXPECT_EQ(k->rig().Do(ListSettings(kHold)).reply.setting_list.entries_count, 0);
  EXPECT_EQ(k->rig().Do(ListSettings(-1)).reply.setting_list.status, google_rpc_Code_OUT_OF_RANGE);
}

TEST(SettingCommands, AWriteIsReadBackAndToldOnce) {
  auto k = OpenKept();
  EXPECT_EQ(k->write(kInterval, Signed(60)), kOk);
  EXPECT_EQ(k->write(kBeep, Flag(true)), kOk);
  EXPECT_EQ(k->write(kSerial, Unsigned(4294967295)), kOk);
  EXPECT_EQ(k->write(kLabel, Bytes("0123456789abcdef")), kOk);
  EXPECT_EQ(k->write(kHold, Unsigned(2000)), kOk);
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, 60);
  EXPECT_TRUE(k->read(kBeep).value.value.flag);
  EXPECT_EQ(k->read(kSerial).value.value.unsigned_value, 4294967295);
  EXPECT_EQ(k->read(kLabel).value.value.bytes_value.size, 16);
  EXPECT_EQ(k->device.claim.hold_ms(), 2000u);
  k->rig().RunFor(100);
  EXPECT_EQ(k->rig().host.count(kChanged), 5);
  EXPECT_EQ(k->rig().host.last(kChanged).event.setting_changed.number, kHold);
  EXPECT_EQ(k->write(kInterval, Signed(60)), kOk);  // the same again: no event
  k->rig().RunFor(100);
  EXPECT_EQ(k->rig().host.count(kChanged), 5);
  EXPECT_EQ(k->reset(), kOk);
  k->rig().RunFor(100);
  EXPECT_EQ(k->rig().host.count(kChanged), 10);
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, 30);
  EXPECT_EQ(k->read(kHold).value.value.unsigned_value, 5000);
}

TEST(SettingCommands, WhatIsRefusedIsNotWritten) {
  auto k = OpenKept();
  const std::uint32_t steps = sim::store_steps();
  for (const std::int32_t n : {0, -1, 3, 18999, 19001, 536870911, INT32_MAX}) {
    EXPECT_EQ(k->write(n, Signed(1)), google_rpc_Code_NOT_FOUND) << n;
    EXPECT_EQ(k->read(n).status, google_rpc_Code_NOT_FOUND) << n;
  }
  for (const std::int32_t n : {0, -1, 3601}) EXPECT_EQ(k->write(kInterval, Signed(n)), google_rpc_Code_OUT_OF_RANGE) << n;
  for (const std::int64_t n : {std::int64_t{-1}, std::int64_t{4294967296}, INT64_MIN}) EXPECT_EQ(k->write(kSerial, Unsigned(n)), google_rpc_Code_OUT_OF_RANGE);
  for (const std::int64_t n : {0, 999, 60001}) EXPECT_EQ(k->write(kHold, Unsigned(n)), google_rpc_Code_OUT_OF_RANGE) << n;
  EXPECT_EQ(k->write(kPin, Bytes("abc")), google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(k->write(kInterval, Unsigned(5)), google_rpc_Code_INVALID_ARGUMENT);
  EXPECT_EQ(k->write(kBeep, Signed(1)), google_rpc_Code_INVALID_ARGUMENT);
  EXPECT_EQ(k->write(kLabel, Flag(true)), google_rpc_Code_INVALID_ARGUMENT);
  Request none = WriteSetting(kInterval, Signed(5));
  none.command.setting_write.value.which_value = 0;
  EXPECT_EQ(k->rig().Do(none).reply.setting_write.status, google_rpc_Code_INVALID_ARGUMENT);
  none.command.setting_write.has_value = false;
  EXPECT_EQ(k->rig().Do(none).reply.setting_write.status, google_rpc_Code_INVALID_ARGUMENT);
  EXPECT_EQ(sim::store_steps(), steps);
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeySettings));
  k->rig().RunFor(100);
  EXPECT_EQ(k->rig().host.count(kChanged), 0);
}

TEST(SettingCommands, ASecretGoesInAndNeverComesOut) {
  auto k = OpenKept();
  constexpr const char* kSecret = "s3cr3t!x";
  Rig& r = k->rig();
  EXPECT_EQ(k->write(kPin, Bytes(kSecret)), kOk);
  EXPECT_FALSE(Holds(r.host.answer.value, kSecret));
  const Response read = r.Do(ReadSetting(kPin));
  EXPECT_EQ(read.reply.setting_read.status, google_rpc_Code_PERMISSION_DENIED);
  EXPECT_FALSE(read.reply.setting_read.has_value || Holds(read, kSecret));
  EXPECT_FALSE(Holds(r.Do(ListSettings(0)), kSecret) || Holds(r.Do(ListSettings(kLabel)), kSecret));
  EXPECT_EQ(k->write(kPin, Bytes("another1")), kOk);
  EXPECT_EQ(k->write(kPin, Signed(4)), google_rpc_Code_INVALID_ARGUMENT);
  EXPECT_EQ(k->reset(), kOk);
  r.RunFor(200);
  EXPECT_EQ(r.host.count(kChanged), 0);
  EXPECT_FALSE(Holds(r.host.events, kSecret) || Holds(r.app.device.log, kSecret));
}

TEST(SettingCommands, WorkInABatch) {
  auto k = OpenKept();
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  auto& b = q.command.batch;
  b.steps_count = 4;
  b.steps[0].which_command = tpp_firmware_v1_BatchStep_setting_write_tag;
  b.steps[0].command.setting_write = WriteSetting(kLabel, Bytes("0123456789abcdef")).command.setting_write;
  b.steps[1].which_command = tpp_firmware_v1_BatchStep_setting_read_tag;
  b.steps[1].command.setting_read.number = kLabel;
  b.steps[2].which_command = tpp_firmware_v1_BatchStep_settings_reset_tag;
  b.steps[3].which_command = tpp_firmware_v1_BatchStep_setting_read_tag;
  b.steps[3].command.setting_read.number = kLabel;
  const auto a = k->rig().Do(q).reply.batch;
  ASSERT_EQ(a.results_count, 4);
  EXPECT_EQ(a.results[0].reply.setting_write.status, google_rpc_Code_OK);
  EXPECT_EQ(a.results[1].reply.setting_read.value.value.bytes_value.size, 16);
  EXPECT_EQ(a.results[2].reply.settings_reset.status, google_rpc_Code_OK);
  EXPECT_EQ(a.results[3].reply.setting_read.value.value.bytes_value.size, 0);
}
