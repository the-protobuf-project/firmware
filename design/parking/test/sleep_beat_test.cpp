// sleep_beat_test.cpp: the alarms across deep sleeps. Each wake builds the application and the runner again; only the retained block, the clock and the world are kept.
#include "sleep_helpers.hpp"

using namespace tpp_fw_test;

// (1) The measuring alarm keeps its 30 s beat over ten sleeps: each wake is made for the due time of the alarm, not for 30 s after the wake (which came 100 ms late),
// and each wake reads each part once.
TEST(Sleep, MeasuringAlarmKeepsItsBeatOverTenSleeps) {
  SleepRig r;
  ASSERT_TRUE(r.PowerOn());
  EXPECT_FALSE(r.runner().restored());  // power on: a blank block
  for (std::uint64_t k = 1; k <= 10; ++k) {
    ASSERT_TRUE(r.Cycle());
    EXPECT_TRUE(r.runner().restored());
    EXPECT_EQ(r.planned.back(), 1000 + k * kPeriod);                          // 31000, 61000, ... 301000: no drift
    EXPECT_EQ(r.woke_at.back(), 1000 + k * kPeriod + SleepRig::kWakeMs);      // the clock went on through the sleep
    EXPECT_EQ(r.reads(true), k);
    EXPECT_EQ(r.reads(false), k);
  }
  EXPECT_EQ(r.boots, 11u);
  EXPECT_EQ(r.planned.size(), 10u);
  EXPECT_EQ(r.napped, 0u);
}

// (3) Nothing is reported over many wakes without a change: 25 more wakes with distances that move inside one state (and between the thresholds); the host hears nothing.
TEST(Sleep, NothingIsReportedOverManyWakesWithoutAChange) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  const std::uint32_t moves[] = {1400, 1300, 950, 1200, 800, 1000};  // 800 is between the thresholds
  for (int i = 0; i < 25; ++i) {
    r.Set(true, moves[i % 6]);
    r.Set(false, moves[(i + 3) % 6]);
    ASSERT_TRUE(r.Cycle());
  }
  EXPECT_EQ(r.reads(true), 28u);
  EXPECT_EQ(r.reads(false), 28u);
  EXPECT_EQ(r.boots, 29u);
  EXPECT_EQ(r.host.opens, 29u);          // a new session at each boot
  EXPECT_EQ(r.host.report_count, 2u);    // the start report and the change, nothing else
  EXPECT_TRUE(NumbersGoOn(r));
}

// (4) The heartbeat fires 900 s after the last report, across sleeps, once: it is armed in the first life of the chip and fires in a later one; it is then armed again
// (by the report) and does not fire a second time until 900 s after that.
TEST(Sleep, HeartbeatFiresAcrossSleepsOnce) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));  // the change report at about 91100: the heartbeat is due 900 s after it
  ASSERT_TRUE(r.CycleTo(kHeartbeat - 500));
  EXPECT_EQ(r.host.report_count, 2u);  // the wake at 961000 is the last before it
  ASSERT_TRUE(r.CycleTo(kHeartbeat + 500));
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonHeartbeat);
  EXPECT_EQ(Report(r, 2).sequence, 3);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateFree);
  EXPECT_GE(Report(r, 2).bay.upper.state_age.seconds, 899);  // free since the change, 900 s before (a few ms of boot time may cut the second)
  EXPECT_LE(Report(r, 2).bay.upper.state_age.seconds, 900);
  ASSERT_TRUE(r.CycleTo(kHeartbeat + 800000));  // 27 more sleeps: the same heartbeat does not fire again
  EXPECT_EQ(r.host.report_count, 3u);
  ASSERT_TRUE(r.CycleTo(kHeartbeat + 900500));
  ASSERT_EQ(r.host.report_count, 4u);
  EXPECT_EQ(Report(r, 3).reason, pv::kReasonHeartbeat);
  EXPECT_TRUE(NumbersGoOn(r));
}
