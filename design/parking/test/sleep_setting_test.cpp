// sleep_setting_test.cpp: a setting_write across deep sleeps (R20 h, R21 d). The host has a write ready; the device opens a session to report; the write is taken in that session; the
// new value is in the copy of the settings in the retained block and holds after the next sleep. The store (flash) is not in this sketch: see the last test.
#include <cstring>

#include "sleep_helpers.hpp"

using namespace tpp_fw_test;

namespace {

/// The settings as the retained block holds them.
pv::Settings Copy(const SleepRig& r) {
  pv::Settings s{};
  EXPECT_EQ(r.block.settings_size, sizeof s);
  std::memcpy(&s, r.block.settings, sizeof s < sizeof r.block.settings ? sizeof s : sizeof r.block.settings);
  return s;
}

}  // namespace

// (f) A setting_write that the host has ready is taken in the same session as a report: one session, the report first, the write in the quiet window after it. The new interval
// (10 s) is saved in the block, the next wake is one new interval after the write and the ones after it are 10 s apart, and every wake has the setting back.
TEST(Sleep, SettingWriteIsTakenWithAReportAndHoldsAfterTheNextSleep) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.gateway.ready = SettingWrite(1, 10);
  r.Set(true, 300);
  ASSERT_TRUE(r.Cycle());
  ASSERT_TRUE(r.Cycle());
  EXPECT_TRUE(r.gateway.ready.has_value());  // no session in these two wakes: the write waits at the host
  EXPECT_EQ(r.app().settings.measure_interval_s, 30);
  ASSERT_TRUE(r.Cycle());  // the change is found: one session for the report and the write
  EXPECT_EQ(r.host.opens, 3u);
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_FALSE(r.gateway.ready.has_value());  // answered
  EXPECT_EQ(r.host.command_answer.status, Rpc::Ok);
  EXPECT_EQ(r.host.command_answer.result.reply.setting_write.status, google_rpc_Code_OK);
  EXPECT_EQ(r.app().settings.measure_interval_s, 10);
  const std::uint64_t woke = r.woke_at.back();
  ASSERT_TRUE(r.Sleep());
  EXPECT_EQ(Copy(r).measure_interval_s, 10);  // the copy in the retained block
  EXPECT_EQ(Copy(r).heartbeat_s, 900);
  EXPECT_GT(r.planned.back(), woke + 10000);  // one new interval after the write, which came after the connect
  EXPECT_LT(r.planned.back(), woke + 11500);
  ASSERT_TRUE(r.Wake());
  EXPECT_TRUE(r.runner().restored());
  EXPECT_EQ(r.app().settings.measure_interval_s, 10);  // back after the sleep, with no flash read
  for (int i = 0; i < 3; ++i) ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.planned[r.planned.size() - 1] - r.planned[r.planned.size() - 2], 10000u);
  EXPECT_EQ(r.planned[r.planned.size() - 2] - r.planned[r.planned.size() - 3], 10000u);
  EXPECT_EQ(r.app().settings.measure_interval_s, 10);
  EXPECT_EQ(r.host.report_count, 3u);
  EXPECT_TRUE(NumbersGoOn(r));
}

// (f2) A write that is refused (out of range) is not kept: the device answers, nothing changes, and the ready write is gone once answered, as for any answer.
TEST(Sleep, RefusedSettingWriteChangesNothingAfterTheSleep) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.gateway.ready = SettingWrite(1, 7200);  // the most is 3600
  r.Set(true, 300);
  for (int i = 0; i < 3; ++i) ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.command_answer.result.reply.setting_write.status, google_rpc_Code_OUT_OF_RANGE);
  ASSERT_TRUE(r.Sleep());
  EXPECT_EQ(Copy(r).measure_interval_s, 30);
  ASSERT_TRUE(r.Wake());
  EXPECT_EQ(r.app().settings.measure_interval_s, 30);
}

// (f3) What the sketch leaves out: the store. A block that fails its check gives the defaults here (the application's constructor), because there is no flash to read; the design
// reads the store at power on and when the block fails its check (R20 h), so the written 10 s would come back. This test shows the gap, not the design.
TEST(Sleep, DamagedBlockGivesTheDefaultsHereAndTheStoreWouldGiveTheWrittenValue) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.gateway.ready = SettingWrite(1, 10);
  r.Set(true, 300);
  for (int i = 0; i < 3; ++i) ASSERT_TRUE(r.Cycle());
  ASSERT_EQ(r.app().settings.measure_interval_s, 10);
  ASSERT_TRUE(r.Sleep());
  r.block.settings[0] ^= 0x01;  // a bit of the copy is wrong: the whole block is refused
  ASSERT_TRUE(r.Wake());
  EXPECT_FALSE(r.runner().restored());
  EXPECT_EQ(r.app().settings.measure_interval_s, 30);  // the default, not the 10 s that was written: the store would hold it
}
