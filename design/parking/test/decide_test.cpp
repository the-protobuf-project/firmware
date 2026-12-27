// decide_test.cpp: how the two levels decide: a failed reading, a reading between the distances, the confirm count; and that GetBay says what the report said.
#include "check.hpp"
#include "helpers.hpp"

using namespace tpp_fw_test;

// (5) A failed reading counts for nothing: it never flips a state, and a run of equal readings goes on across it.
TEST(Parking, FailedReadingDoesNotFlipTheState) {
  Rig r;
  ASSERT_TRUE(r.Start());
  r.app.parts.upper.hold_failure();  // the upper part fails from the start: the level stays Unknown
  r.app.parts.lower.hold_failure();
  ASSERT_TRUE(r.RunOpen());
  r.RunTo(630000);  // 20 failed readings, fewer than the heartbeat (901000) allows to see
  EXPECT_EQ(r.host.report_count, 1u);  // only the start report: a level that never was decided has nothing to change
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateUnknown);
  EXPECT_EQ(r.host.bay_answer.bay.lower.state, pv::kStateUnknown);
  r.app.parts.upper.hold(1500);
  r.app.parts.lower.hold(1500);
  r.RunTo(692000);  // readings at 631000, 661000, 691000: free
  ASSERT_EQ(r.host.report_count, 2u);
  const std::uint64_t t = r.now;
  Script(r.app.parts.upper, {300, 300, kFail, kFail, kFail, kFail}, 300);
  r.RunTo(t + 180000);  // readings at 721000 and 751000 give 300, then four failures (781000 to 871000): still Free, nothing reported
  EXPECT_EQ(r.host.report_count, 2u);
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateFree);
  r.RunTo(t + 208999);
  EXPECT_EQ(r.host.report_count, 2u);
  r.RunTo(t + 209000);  // the reading at 901000 is the third 300: the failures counted for nothing, so the run went on and decides now
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateOccupied);
}  // a part that fails for good is in fault_test.cpp

// (6) A reading between the two distances (600 and 900 mm) says nothing: it does not flip a state, and it ends a run of readings toward the other state.
TEST(Parking, ReadingBetweenTheTwoDistancesDoesNotFlipIt) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  r.app.parts.upper.hold(700);
  r.RunTo(kSettled + 10 * kPeriod);
  EXPECT_EQ(r.host.report_count, 2u);
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateFree);
  EXPECT_EQ(r.host.bay_answer.bay.upper.distance_mm, 700);  // the distance is the last one measured, the state is the decided one
  const std::uint64_t t = r.now;
  Script(r.app.parts.upper, {300, 300, 700, 300, 300}, 1500);  // the 700 breaks the run: never three in a row
  r.RunTo(t + 6 * kPeriod);
  EXPECT_EQ(r.host.report_count, 2u);
  r.app.parts.upper.hold(300);  // now three in a row: Occupied
  r.RunTo(r.now + 3 * kPeriod);
  ASSERT_EQ(r.host.report_count, 3u);
  r.app.parts.upper.hold(800);  // between: an occupied level stays occupied
  r.RunTo(r.now + 10 * kPeriod);
  EXPECT_EQ(r.host.report_count, 3u);
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateOccupied);
}

// (7) The confirm count (3) holds one outlier back: one or two readings that disagree change nothing; with the count set to 1 by setting_write number 5, one reading does.
TEST(Parking, ConfirmCountHoldsASingleOutlierBack) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  Script(r.app.parts.upper, {300}, 1500);  // one outlier at 121000
  r.RunTo(160000);
  EXPECT_EQ(r.host.report_count, 2u);
  Script(r.app.parts.upper, {300, 300}, 1500);  // two outliers at 181000 and 211000
  r.RunTo(250000);
  EXPECT_EQ(r.host.report_count, 2u);
  ASSERT_TRUE(WriteSetting(r, 5, 1).answered);
  EXPECT_EQ(ReadSetting(r, 5).value, 1);
  const std::uint64_t t = r.now;
  Script(r.app.parts.upper, {300}, 1500);  // readings at about t+30000 and t+60000
  r.RunTo(t + kPeriod + 500);
  ASSERT_EQ(r.host.report_count, 3u);  // one reading is enough now
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateOccupied);
  r.RunTo(t + 2 * kPeriod + 500);
  ASSERT_EQ(r.host.report_count, 4u);  // and one reading brings it back
  EXPECT_EQ(Report(r, 3).bay.upper.state, pv::kStateFree);
}

// (8) GetBay answers the state that the last report carried (the state, the distances, the name), and the age of the state keeps growing with the clock.
TEST(Parking, GetBayAnswersTheSameState) {
  Rig r;
  ASSERT_TRUE(r.Start());
  r.app.parts.upper.hold(300);
  r.app.parts.lower.hold(1500);
  ASSERT_TRUE(r.RunOpen());
  r.RunTo(kSettled);
  ASSERT_EQ(r.host.report_count, 2u);
  ASSERT_TRUE(r.GetBay());
  const pv::Bay& bay = r.host.bay_answer.bay;
  const pv::Bay& last = Report(r, 1).bay;
  EXPECT_EQ(r.host.bay_answer.status, Rpc::Ok);
  EXPECT_STREQ(bay.name, "bay");
  EXPECT_EQ(bay.upper.state, pv::kStateOccupied);
  EXPECT_EQ(bay.lower.state, pv::kStateFree);
  EXPECT_EQ(bay.upper.state, last.upper.state);
  EXPECT_EQ(bay.lower.state, last.lower.state);
  EXPECT_EQ(bay.upper.distance_mm, last.upper.distance_mm);
  EXPECT_EQ(bay.lower.distance_mm, last.lower.distance_mm);
  EXPECT_EQ(last.upper.state_age.seconds, 0);  // decided at 91000, reported at 91000
  EXPECT_EQ(bay.upper.state_age.seconds, 0);   // asked at about 91500: half a second old
  EXPECT_GE(bay.upper.state_age.nanos, 400000000);
  EXPECT_LE(bay.upper.state_age.nanos, 600000000);
  r.RunTo(151000);
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state_age.seconds, 60);
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateOccupied);
  ASSERT_TRUE(r.GetBay("garage"));  // the one bay is called bay
  EXPECT_EQ(r.host.bay_answer.status, Rpc::InvalidArgument);
}
