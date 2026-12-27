// settings_test.cpp: the settings, over the standard service: a new interval, a value out of range, an order that must hold, and the members that are not served.
#include "check.hpp"
#include "helpers.hpp"

using namespace tpp_fw_test;

// (4) A new interval arrives as setting_write number 1 of the standard service, and the alarm then runs at it: before, 30 s apart; after, 5 s apart.
TEST(Parking, NewIntervalTakesEffect) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  const std::vector<std::uint64_t> before = ReadTimes(r, 65000);  // readings at 121000 and 151000
  ASSERT_EQ(before.size(), 2u);
  EXPECT_EQ(before[1] - before[0], kPeriod);
  const Setting write = WriteSetting(r, 1, 5);
  ASSERT_TRUE(write.answered);
  EXPECT_EQ(write.code, google_rpc_Code_OK);
  const std::uint64_t written = r.now;
  EXPECT_EQ(r.app.settings.measure_interval_s, 5);
  EXPECT_EQ(ReadSetting(r, 1).value, 5);
  const std::vector<std::uint64_t> after = ReadTimes(r, 16000);
  ASSERT_EQ(after.size(), 3u);
  EXPECT_GE(after[0] - written, 4980u);  // the first reading is one new interval after the write
  EXPECT_LE(after[0] - written, 5020u);
  EXPECT_EQ(after[1] - after[0], 5000u);
  EXPECT_EQ(after[2] - after[1], 5000u);
  EXPECT_EQ(r.host.report_count, 2u);  // the readings are the same: the new interval reports nothing
}

// (9) A setting out of range is refused with OUT_OF_RANGE, nothing changes (not the value, not the alarms), and the table of ranges is the one of parking.proto.
TEST(Parking, SettingOutOfRangeIsRefusedAndNothingChanges) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  struct Row { std::int32_t number, min, max, def; };
  const Row rows[] = {{1, 1, 3600, 30}, {2, 10, 86400, 900}, {3, 50, 4000, 600}, {4, 100, 4000, 900}, {5, 1, 10, 3}};
  for (const Row& row : rows) {
    for (const std::int32_t bad : {row.min - 1, row.max + 1, -5}) {
      const Setting w = WriteSetting(r, row.number, bad);
      ASSERT_TRUE(w.answered);
      EXPECT_EQ(w.code, google_rpc_Code_OUT_OF_RANGE);
      EXPECT_STREQ(w.text, "out of range");
      const Setting back = ReadSetting(r, row.number);
      EXPECT_EQ(back.code, google_rpc_Code_OK);
      EXPECT_EQ(back.value, row.def);  // as it was
    }
  }
  const std::vector<std::uint64_t> times = ReadTimes(r, 95000);  // the alarm still runs every 30 s, as before the refused writes
  ASSERT_EQ(times.size(), 3u);
  EXPECT_EQ(times[1] - times[0], kPeriod);
  EXPECT_EQ(times[2] - times[1], kPeriod);
  r.RunTo(kHeartbeat);  // and the heartbeat is still 900 s after the last report (the refused heartbeat_s of 9 changed nothing)
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonHeartbeat);
}

// (10) Two settings that must keep an order: a write that breaks it is refused (FAILED_PRECONDITION); in range is not enough. And the other refusals of setting_write.
TEST(Parking, SettingThatBreaksTheOrderIsRefused) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  EXPECT_EQ(WriteSetting(r, 4, 500).code, google_rpc_Code_FAILED_PRECONDITION);   // free above 500 is not above occupied below 600
  EXPECT_EQ(WriteSetting(r, 3, 1000).code, google_rpc_Code_FAILED_PRECONDITION);  // occupied below 1000 is not below free above 900
  EXPECT_EQ(ReadSetting(r, 3).value, 600);
  EXPECT_EQ(ReadSetting(r, 4).value, 900);
  EXPECT_EQ(WriteSetting(r, 4, 1200).code, google_rpc_Code_OK);  // widen first, then the other one is allowed
  EXPECT_EQ(WriteSetting(r, 3, 1000).code, google_rpc_Code_OK);
  EXPECT_EQ(ReadSetting(r, 3).value, 1000);
  EXPECT_EQ(WriteSetting(r, 99, 1).code, google_rpc_Code_NOT_FOUND);
  EXPECT_EQ(ReadSetting(r, 99).code, google_rpc_Code_NOT_FOUND);
  EXPECT_EQ(WriteSetting(r, 1, 7, tpp_firmware_v1_SettingValue_flag_tag).code, google_rpc_Code_INVALID_ARGUMENT);  // not the member of an int32
  EXPECT_EQ(ReadSetting(r, 1).value, 30);
  EXPECT_EQ(ReadSetting(r, 2).value, 900);
  EXPECT_EQ(ReadSetting(r, 5).value, 3);
}

// (12) Every member of the standard service other than setting_read and setting_write answers UNKNOWN with UNIMPLEMENTED, as device.proto says; so does a request with no member.
TEST(Parking, OtherMembersOfTheStandardServiceAnswerUnknown) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  const pb_size_t tags[] = {0,
                            tpp_firmware_v1_ExecuteCommandRequest_describe_tag,
                            tpp_firmware_v1_ExecuteCommandRequest_supported_tag,
                            tpp_firmware_v1_ExecuteCommandRequest_pin_write_tag,
                            tpp_firmware_v1_ExecuteCommandRequest_setting_list_tag,
                            tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag,
                            tpp_firmware_v1_ExecuteCommandRequest_health_tag,
                            tpp_firmware_v1_ExecuteCommandRequest_restart_tag,
                            tpp_firmware_v1_ExecuteCommandRequest_batch_tag};
  for (const pb_size_t tag : tags) {
    ASSERT_TRUE(r.Command(Member(tag)));
    EXPECT_EQ(r.host.command_answer.status, Rpc::Ok);
    EXPECT_EQ(r.host.command_answer.result.which_reply, tpp_firmware_v1_ExecuteCommandResponse_unknown_tag);
    EXPECT_EQ(r.host.command_answer.result.reply.unknown.status, google_rpc_Code_UNIMPLEMENTED);
    EXPECT_STREQ(r.host.command_answer.result.reply.unknown.text, "unknown command");
  }
  EXPECT_EQ(ReadSetting(r, 1).code, google_rpc_Code_OK);  // the two that are served still are
  EXPECT_EQ(r.host.report_count, 2u);
}
