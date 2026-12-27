// sleep_state_test.cpp: what the application keeps across deep sleeps: the run of equal readings, the report number, the start report, the run of failed readings.
#include "sleep_helpers.hpp"

using namespace tpp_fw_test;

// (2) A change that needs the confirm count (3) is found when each of its readings is in a different wake: the run of equal readings is in "kept".
TEST(Sleep, ChangeIsFoundWhenEachReadingIsInAnotherWake) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.Set(true, 300);  // a vehicle arrives at the upper level
  ASSERT_TRUE(r.Cycle());
  ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.report_count, 2u);  // two readings of three, in two wakes: nothing yet
  EXPECT_EQ(r.app().kept.upper.state(), tpp::fw::LevelState::Free);
  ASSERT_TRUE(r.Cycle());
  ASSERT_EQ(r.host.report_count, 3u);  // the third reading, in the third wake
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateOccupied);
  EXPECT_EQ(Report(r, 2).bay.upper.distance_mm, 300);
  EXPECT_EQ(Report(r, 2).bay.lower.state, pv::kStateFree);
  EXPECT_EQ(Report(r, 2).bay.upper.state_age.seconds, 0);
}

// (2b) A reading that disagrees in another wake ends the run: two readings, one outlier the other way, and two more are not three in a row.
TEST(Sleep, ADifferentReadingInAnotherWakeBreaksTheRun) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.Set(false, 300);
  ASSERT_TRUE(r.Cycle());
  ASSERT_TRUE(r.Cycle());
  r.Set(false, 1500);  // the vehicle is gone again
  ASSERT_TRUE(r.Cycle());
  r.Set(false, 300);
  ASSERT_TRUE(r.Cycle());
  ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.report_count, 2u);  // the run began again at the fourth wake: two readings
  ASSERT_TRUE(r.Cycle());
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).bay.lower.state, pv::kStateOccupied);
}

// (5) The report number goes on after a wake, and the start report is not sent again: each report opens a new session (the link_up of the application runs each time).
TEST(Sleep, ReportNumberGoesOnAndTheStartReportIsNotSentAgain) {
  SleepRig r;
  ASSERT_TRUE(r.PowerOn());
  ASSERT_EQ(r.host.report_count, 1u);
  EXPECT_EQ(Report(r, 0).reason, pv::kReasonStart);
  EXPECT_EQ(Report(r, 0).sequence, 1);
  EXPECT_EQ(Report(r, 0).bay.upper.state, pv::kStateUnknown);
  for (int i = 0; i < 3; ++i) ASSERT_TRUE(r.Cycle());
  r.Set(false, 200);
  for (int i = 0; i < 3; ++i) ASSERT_TRUE(r.Cycle());
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 1).sequence, 2);
  EXPECT_EQ(Report(r, 2).sequence, 3);  // the number went on over three restarts
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(r.app().kept.sequence, 3);
  EXPECT_EQ(r.app().kept.owed, pv::kReasonNone);  // nothing is owed
  EXPECT_EQ(r.host.opens, 3u);  // a session only for each report (start, two changes): the other wakes asked for none, one start report
  EXPECT_TRUE(NumbersGoOn(r));
}

// (6) Ten failed readings in ten wakes make the level Unknown, reported once: nine do not, the eleventh and more do not report again.
TEST(Sleep, TenFailedReadingsInTenWakesMakeTheLevelUnknownOnce) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.Set(true, 0, true);  // the upper part fails from now on
  for (int i = 0; i < 9; ++i) ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.report_count, 2u);
  EXPECT_EQ(r.app().kept.upper.state(), tpp::fw::LevelState::Free);
  ASSERT_TRUE(r.Cycle());  // the tenth
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateUnknown);
  EXPECT_EQ(Report(r, 2).bay.upper.distance_mm, 1500);  // the last good distance is kept
  EXPECT_EQ(Report(r, 2).bay.lower.state, pv::kStateFree);
  for (int i = 0; i < 15; ++i) ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.report_count, 3u);  // before the heartbeat, nothing more
  EXPECT_TRUE(NumbersGoOn(r));
}

// (6b) A good reading in another wake ends the run of failures: nine, one good, nine again are not ten in a row.
TEST(Sleep, AGoodReadingInAnotherWakeEndsTheRunOfFailures) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.Set(true, 0, true);
  for (int i = 0; i < 9; ++i) ASSERT_TRUE(r.Cycle());
  r.Set(true, 1500);
  ASSERT_TRUE(r.Cycle());
  r.Set(true, 0, true);
  for (int i = 0; i < 9; ++i) ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.report_count, 2u);
  EXPECT_EQ(r.app().kept.upper.state(), tpp::fw::LevelState::Free);
}
