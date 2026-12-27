// reports_test.cpp: when the parking sensor reports: a change, the heartbeat, the start. A fake clock; the host is the other end of the memory wire.
#include "check.hpp"
#include "helpers.hpp"

using namespace tpp_fw_test;

// (1) A level that changes is reported once, at the reading that confirms it, and the same state is not reported again.
TEST(Parking, ChangeIsReportedOnce) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  EXPECT_EQ(Report(r, 1).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 1).sequence, 2);
  EXPECT_EQ(Report(r, 1).bay.upper.state, pv::kStateFree);
  EXPECT_EQ(Report(r, 1).bay.lower.state, pv::kStateFree);
  r.app.parts.upper.hold(300);  // a vehicle arrives at the upper level: readings at 121000, 151000, 181000
  r.RunTo(180999);
  EXPECT_EQ(r.host.report_count, 2u);  // two readings of three: nothing yet
  r.RunTo(181000);
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 2).sequence, 3);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateOccupied);
  EXPECT_EQ(Report(r, 2).bay.upper.distance_mm, 300);
  EXPECT_EQ(Report(r, 2).bay.lower.state, pv::kStateFree);
  r.RunTo(901000);  // 24 more readings of the same state, before the heartbeat (1081000)
  EXPECT_EQ(r.host.report_count, 3u);
}

// (2) Nothing is reported without a change: the part is read on every alarm, and the readings may move, but while the state is the same the host hears nothing.
TEST(Parking, NothingIsReportedWithoutAChange) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  EXPECT_EQ(r.app.parts.upper.reads(), 3u);
  Script(r.app.parts.upper, {1400, 1300, 950}, 1200);
  r.RunTo(kSettled + 25 * kPeriod);  // 25 more readings, inside the 900 s of the heartbeat (the 30th reading would be at it)
  EXPECT_EQ(r.app.parts.upper.reads(), 28u);
  EXPECT_EQ(r.app.parts.lower.reads(), 28u);
  EXPECT_EQ(r.host.report_count, 2u);
}

// (3) The heartbeat fires 900 s after the last report, and again 900 s after that; a report carries the state that is true then.
TEST(Parking, HeartbeatFires) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  r.RunTo(kHeartbeat - 1);
  EXPECT_EQ(r.host.report_count, 2u);
  r.RunTo(kHeartbeat);
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonHeartbeat);
  EXPECT_EQ(Report(r, 2).sequence, 3);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateFree);
  EXPECT_EQ(Report(r, 2).bay.upper.state_age.seconds, 900);  // free since 91000
  r.RunTo(kHeartbeat + 899999);
  EXPECT_EQ(r.host.report_count, 3u);
  r.RunTo(kHeartbeat + 900000);
  ASSERT_EQ(r.host.report_count, 4u);
  EXPECT_EQ(Report(r, 3).reason, pv::kReasonHeartbeat);
  EXPECT_EQ(Report(r, 3).sequence, 4);
}

// (3b) The heartbeat counts from the last report of any reason: a change at 511000 moves it to 1411000.
TEST(Parking, HeartbeatCountsFromTheLastReport) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  r.RunTo(450000);
  r.app.parts.lower.hold(200);  // readings at 451000, 481000, 511000
  r.RunTo(511000);
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  r.RunTo(kHeartbeat + 1000);  // the first heartbeat time has passed: nothing
  EXPECT_EQ(r.host.report_count, 3u);
  r.RunTo(1410999);
  EXPECT_EQ(r.host.report_count, 3u);
  r.RunTo(1411000);
  ASSERT_EQ(r.host.report_count, 4u);
  EXPECT_EQ(Report(r, 3).reason, pv::kReasonHeartbeat);
  EXPECT_EQ(Report(r, 3).bay.lower.state, pv::kStateOccupied);
}

// (11) The start report goes out once, when the link opens: the number 1, reason START, both levels Unknown with no distance; it is not repeated.
TEST(Parking, StartReportGoesOutOnceWhenTheLinkOpens) {
  Rig r;
  ASSERT_TRUE(r.Start());
  EXPECT_EQ(r.host.report_count, 0u);
  ASSERT_TRUE(r.RunOpen());
  r.RunTo(r.now + 100);
  ASSERT_EQ(r.host.report_count, 1u);
  EXPECT_EQ(Report(r, 0).reason, pv::kReasonStart);
  EXPECT_EQ(Report(r, 0).sequence, 1);
  EXPECT_STREQ(Report(r, 0).bay.name, "bay");
  EXPECT_EQ(Report(r, 0).bay.upper.state, pv::kStateUnknown);
  EXPECT_EQ(Report(r, 0).bay.lower.state, pv::kStateUnknown);
  EXPECT_EQ(Report(r, 0).bay.upper.distance_mm, 0);
  EXPECT_EQ(r.app.parts.upper.starts(), 1u);  // the runner started both parts
  EXPECT_EQ(r.app.parts.lower.starts(), 1u);
  r.RunTo(30500);  // before the first reading (at 31000)
  EXPECT_EQ(r.host.report_count, 1u);
}

// (14) The start report goes out once for the life of the device: the link closes and opens again, and the start report is not sent again; the new session works.
TEST(Parking, StartReportIsNotSentAgainWhenTheLinkReopens) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  ASSERT_EQ(r.host.report_count, 2u);  // the start report and the change
  EXPECT_EQ(Report(r, 0).reason, pv::kReasonStart);
  ASSERT_TRUE(r.Reopen());
  EXPECT_EQ(r.host.opens, 2u);  // the device's link_up ran a second time
  r.RunTo(r.now + 1000);
  EXPECT_EQ(r.host.report_count, 2u);  // and sent nothing: no second start
  r.app.parts.lower.hold(200);         // the new session carries reports: a change at the lower level
  r.RunTo(r.now + 3 * kPeriod);
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 2).sequence, 3);  // the numbers go on across sessions
  for (std::size_t i = 0; i < r.host.report_count; ++i) EXPECT_EQ(Report(r, i).reason == pv::kReasonStart, i == 0);
}

#ifdef TPP_FW_PLAIN
/** The plain main: runs every test of every file, and fails when a check did. */
int main() {
  for (auto f : tpp_fw_plain::all()) f();
  std::printf("%zu tests ran, %d checks failed\n", tpp_fw_plain::all().size(), tpp_fw_plain::failures());
  return tpp_fw_plain::failures() == 0 ? 0 : 1;
}
#endif
