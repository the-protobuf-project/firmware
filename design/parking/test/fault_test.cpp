// fault_test.cpp: a part that fails for good. One failed reading never flips a state (decide_test.cpp); kFailLimit (10) in a row make the level Unknown, once; a good reading
// ends the run of failures; from Unknown the level needs the confirm count again. The last two tests take the Decider alone, with other limits.
#include "check.hpp"
#include "helpers.hpp"

using namespace tpp_fw_test;

namespace {
/// The time of the n-th reading after Settled (the readings are at 121000, 151000, ...).
constexpr std::uint64_t ReadingAt(std::uint64_t n) { return kSettled - 500 + n * kPeriod; }
}  // namespace

// (15) Nine failures in a row change nothing: the level is still Free, with its last distance, and nothing is reported.
TEST(Parking, NineFailuresChangeNothing) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  r.app.parts.upper.hold_failure();  // the upper part fails from now on
  r.RunTo(ReadingAt(9) + 500);
  EXPECT_EQ(r.host.report_count, 2u);
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateFree);
  EXPECT_EQ(r.host.bay_answer.bay.upper.distance_mm, 1500);
  EXPECT_EQ(r.host.bay_answer.bay.lower.state, pv::kStateFree);
}

// (16) The tenth failure in a row makes the level Unknown, and that is reported as a change, once: the eleventh and every later one report nothing. The level keeps
// its last distance, the other level is untouched, and the heartbeat then says Unknown too.
TEST(Parking, TenthFailureReportsUnknownOnce) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  r.app.parts.upper.hold_failure();
  r.RunTo(ReadingAt(10) - 1);
  EXPECT_EQ(r.host.report_count, 2u);
  r.RunTo(ReadingAt(10));
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 2).sequence, 3);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateUnknown);
  EXPECT_EQ(Report(r, 2).bay.upper.distance_mm, 1500);
  EXPECT_EQ(Report(r, 2).bay.upper.state_age.seconds, 0);
  EXPECT_EQ(Report(r, 2).bay.lower.state, pv::kStateFree);
  r.RunTo(ReadingAt(11) + 500);  // the eleventh failure
  EXPECT_EQ(r.host.report_count, 3u);
  r.RunTo(ReadingAt(40) - 1);  // thirty failures after the tenth: still one report; the heartbeat (900 s after the report) is the next one
  EXPECT_EQ(r.host.report_count, 3u);
  r.RunTo(ReadingAt(40));
  ASSERT_EQ(r.host.report_count, 4u);
  EXPECT_EQ(Report(r, 3).reason, pv::kReasonHeartbeat);
  EXPECT_EQ(Report(r, 3).bay.upper.state, pv::kStateUnknown);
  EXPECT_EQ(Report(r, 3).bay.upper.state_age.seconds, 900);
  EXPECT_EQ(r.app.parts.upper.reads(), 3u + 40u);  // a part that fails is still read on every alarm
}

// (17) A good reading ends the run of failures: nine failures, one good reading, nine failures are not ten.
TEST(Parking, GoodReadingEndsTheRunOfFailures) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  Script(r.app.parts.upper, {kFail, kFail, kFail, kFail, kFail, kFail, kFail, kFail, kFail, 1500, kFail, kFail, kFail, kFail, kFail, kFail, kFail, kFail, kFail}, 1500);
  r.RunTo(ReadingAt(21) + 500);
  EXPECT_EQ(r.host.report_count, 2u);
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateFree);
}

// (18) From Unknown the level needs the confirm count (3) of equal readings again, even when they say what it said before the fault: two are not enough.
TEST(Parking, RecoveryNeedsTheConfirmCountAgain) {
  Rig r;
  ASSERT_TRUE(Settled(r));
  r.app.parts.upper.hold_failure();
  r.RunTo(ReadingAt(10));
  ASSERT_EQ(r.host.report_count, 3u);  // Unknown, reported
  r.app.parts.upper.hold(1500);        // the part works again: readings at ReadingAt(11), (12), (13)
  r.RunTo(ReadingAt(12) + 500);
  EXPECT_EQ(r.host.report_count, 3u);
  ASSERT_TRUE(r.GetBay());
  EXPECT_EQ(r.host.bay_answer.bay.upper.state, pv::kStateUnknown);
  EXPECT_EQ(r.host.bay_answer.bay.upper.distance_mm, 1500);  // the distance is known again
  r.RunTo(ReadingAt(13) - 1);
  EXPECT_EQ(r.host.report_count, 3u);
  r.RunTo(ReadingAt(13));
  ASSERT_EQ(r.host.report_count, 4u);
  EXPECT_EQ(Report(r, 3).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 3).bay.upper.state, pv::kStateFree);
  EXPECT_EQ(Report(r, 3).bay.upper.state_age.seconds, 0);
}

namespace {
using Reading = tpp::fw::Result<std::uint32_t>;
Reading Good(std::uint32_t mm) { return Reading(mm); }
Reading Bad() { return Reading(tpp::link::Status(tpp::link::Status::Io)); }
}  // namespace

// (19) The decider alone: the limit counts failures in a row, only the reading that reaches it is a change, and a level that was never decided has no change to report.
TEST(Decider, FailureLimitCountsInARowAndReportsOnce) {
  const tpp::fw::Thresholds t{600, 900, 1, 3};
  tpp::fw::Decider d(0);
  EXPECT_FALSE(d.feed(Bad(), t, 1));  // never decided: three failures, no change
  EXPECT_FALSE(d.feed(Bad(), t, 2));
  EXPECT_FALSE(d.feed(Bad(), t, 3));
  EXPECT_TRUE(tpp::fw::LevelState::Unknown == d.state());
  EXPECT_TRUE(d.feed(Good(1500), t, 4));  // confirm 1: one reading decides
  EXPECT_FALSE(d.feed(Bad(), t, 5));
  EXPECT_FALSE(d.feed(Bad(), t, 6));
  EXPECT_FALSE(d.feed(Good(1500), t, 7));  // ends the run
  EXPECT_FALSE(d.feed(Bad(), t, 8));
  EXPECT_FALSE(d.feed(Bad(), t, 9));
  EXPECT_TRUE(tpp::fw::LevelState::Free == d.state());
  EXPECT_TRUE(d.feed(Bad(), t, 10));  // the third in a row
  EXPECT_TRUE(tpp::fw::LevelState::Unknown == d.state());
  EXPECT_EQ(d.since(), 10u);
  EXPECT_EQ(d.last_mm(), 1500u);
  EXPECT_FALSE(d.feed(Bad(), t, 11));
  EXPECT_EQ(d.since(), 10u);
}

// (21) The limit drops the run of equal readings: two readings toward Occupied, then the failures, and the level needs three again.
TEST(Decider, FailureLimitDropsTheRunOfEqualReadings) {
  const tpp::fw::Thresholds t{600, 900, 3, 3};
  tpp::fw::Decider d(0);
  for (std::uint64_t i = 1; i <= 3; ++i) d.feed(Good(1500), t, i);
  ASSERT_TRUE(tpp::fw::LevelState::Free == d.state());
  EXPECT_FALSE(d.feed(Good(300), t, 4));
  EXPECT_FALSE(d.feed(Good(300), t, 5));  // two of three
  EXPECT_FALSE(d.feed(Bad(), t, 6));
  EXPECT_FALSE(d.feed(Bad(), t, 7));
  EXPECT_TRUE(d.feed(Bad(), t, 8));  // Unknown
  EXPECT_FALSE(d.feed(Good(300), t, 9));
  EXPECT_FALSE(d.feed(Good(300), t, 10));
  EXPECT_TRUE(d.feed(Good(300), t, 11));
  EXPECT_TRUE(tpp::fw::LevelState::Occupied == d.state());
}

// (20) A limit of 0 means never: a hundred thousand failures change nothing.
TEST(Decider, FailureLimitZeroMeansNever) {
  const tpp::fw::Thresholds t{600, 900, 1, 0};
  tpp::fw::Decider d(0);
  EXPECT_TRUE(d.feed(Good(300), t, 1));
  for (std::uint64_t i = 0; i < 100000; ++i) EXPECT_FALSE(d.feed(Bad(), t, 2 + i));
  EXPECT_TRUE(tpp::fw::LevelState::Occupied == d.state());
}
