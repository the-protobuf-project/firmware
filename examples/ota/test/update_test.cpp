// update_test.cpp: updates that go well, are cut, are not confirmed, or lose their power: the real application and the real service on the fake board.
#include <algorithm>

#include "rig.hpp"
#include "tpp/hw_sim.hpp"

using namespace ota_test;

namespace {
const auto kV2 = MakeImage(2), kV3 = MakeImage(3);
/// The colour that the LED has at its brightest, in one breath.
std::uint32_t Peak(Rig& r) {
  std::uint32_t most = 0;
  for (int i = 0; i < 5000; ++i) r.RunFor(1), most = std::max(most, tpp::fw::sim::rgb(::otalight::kWiring[0].pin));
  return most;
}
/// The number of an enumeration, as the records hold it.
template <class E>
constexpr std::uint32_t N(E e) { return static_cast<std::uint32_t>(e); }
}  // namespace

TEST(Update, AWholeUpdateIsStoredCheckedTriedAndKept) {
  Rig r;
  ASSERT_TRUE(r.Go());
  r.RunFor(1000);
  EXPECT_EQ(Peak(r), 0x00005Au);  // blue
  const auto rec = r.Send(kV2, Sign(kV2));
  EXPECT_EQ(rec.outcome, N(TPP_UPDATES_OUTCOME_TRIAL));
  EXPECT_EQ(rec.bytes_sent, kV2.size());
  EXPECT_EQ(r.board.program(), 2);
  EXPECT_EQ(r.board.fakes().boot.bad_boots, 0u);
  ASSERT_TRUE(r.RunOpen());
  r.RunFor(1000);
  EXPECT_EQ(Peak(r), 0x002800u);  // green
  EXPECT_EQ(r.Send(kV2, Sign(kV2), TPP_UPDATES_IN_TRIAL_CONFIRM).outcome, N(TPP_UPDATES_OUTCOME_CONFIRMED));  // the same attempt again: only the confirmation is left
  r.RunFor(70000);  // longer than a trial
  r.board.PowerCut(r.now);
  r.RunFor(1000);
  EXPECT_EQ(r.board.program(), 2);
  const auto st = r.Ask();
  EXPECT_EQ(st.state, N(TPP_UPDATES_STATE_CONFIRMED));
  EXPECT_EQ(st.running.major, 2);
  EXPECT_EQ(st.running_confirmed, 1u);
}

TEST(Update, ACutGoesOnWhereItStopped) {
  Rig r;
  ASSERT_TRUE(r.Go());
  r.cut_at = 8192;
  const auto release = Sign(kV2);
  EXPECT_EQ(r.Send(kV2, release).outcome, N(TPP_UPDATES_OUTCOME_UNREACHABLE));
  ASSERT_TRUE(r.HostAgain());
  const auto rec = r.Send(kV2, release, TPP_UPDATES_IN_TRIAL_CONFIRM);
  EXPECT_EQ(rec.outcome, N(TPP_UPDATES_OUTCOME_CONFIRMED));
  EXPECT_LE(rec.bytes_sent, kV2.size() - 8192);
  EXPECT_EQ(r.board.program(), 2);
}

TEST(Update, APowerCutWhileSendingGoesOnAtTheLastWholeUnitOfFlash) {
  Rig r;
  ASSERT_TRUE(r.Go());
  r.cut_at = 8192;
  const auto release = Sign(kV2);
  (void)r.Send(kV2, release);
  r.board.PowerCut(r.now);
  ASSERT_TRUE(r.HostAgain());
  const auto rec = r.Send(kV2, release, TPP_UPDATES_IN_TRIAL_CONFIRM);
  EXPECT_EQ(rec.outcome, N(TPP_UPDATES_OUTCOME_CONFIRMED));
  EXPECT_LT(rec.bytes_sent, kV2.size());
  EXPECT_EQ(r.board.program(), 2);
}

TEST(Update, NobodyConfirmsAndTheDeviceGoesBack) {
  Rig r;
  ASSERT_TRUE(r.Go());
  EXPECT_EQ(r.Send(kV2, Sign(kV2)).outcome, N(TPP_UPDATES_OUTCOME_TRIAL));
  EXPECT_EQ(r.board.program(), 2);
  r.RunFor(62000);
  EXPECT_EQ(r.board.program(), 1);
  const auto st = r.Ask();
  EXPECT_EQ(st.state, N(TPP_UPDATES_STATE_ROLLED_BACK));
  EXPECT_EQ(st.reason, N(TPP_UPDATES_REASON_CONFIRM_TIMEOUT));
}

TEST(Update, ABrokenProgramCannotBeConfirmedAndGoesBack) {
  Rig r;
  ASSERT_TRUE(r.Go());
  const auto rec = r.Send(kV3, Sign(kV3), TPP_UPDATES_IN_TRIAL_CONFIRM);  // asks to keep it, again and again
  EXPECT_EQ(rec.outcome, N(TPP_UPDATES_OUTCOME_ROLLED_BACK));
  EXPECT_EQ(rec.outcome_reason, N(TPP_UPDATES_REASON_CONFIRM_TIMEOUT));
  EXPECT_EQ(r.board.program(), 1);
}

TEST(Update, APersonAsksForTheOldProgram) {
  Rig r;
  ASSERT_TRUE(r.Go());
  const auto rec = r.Send(kV2, Sign(kV2), TPP_UPDATES_IN_TRIAL_REVERT);
  EXPECT_EQ(rec.outcome, N(TPP_UPDATES_OUTCOME_ROLLED_BACK));
  EXPECT_EQ(rec.outcome_reason, N(TPP_UPDATES_REASON_HOST_ROLLBACK));
  EXPECT_EQ(r.board.program(), 1);
}

TEST(Update, APowerCutInTheTrialGoesBack) {
  Rig r;
  ASSERT_TRUE(r.Go());
  (void)r.Send(kV2, Sign(kV2));
  r.board.PowerCut(r.now);
  r.RunFor(1000);
  EXPECT_EQ(r.board.program(), 1);
  EXPECT_EQ(r.Ask().state, N(TPP_UPDATES_STATE_ROLLED_BACK));
}

TEST(Update, APowerCutAtAnyStepOfApplyLeavesAProgramThatRuns) {
  const auto release = Sign(kV2);
  int fired = 0;
  for (const std::uint32_t mode : {FAKE_CUT_BEFORE, FAKE_CUT_TORN, FAKE_CUT_AFTER}) {
    for (std::uint32_t at = 1; at <= 6; ++at) {
      Rig r;
      ASSERT_TRUE(r.Go());
      ASSERT_EQ(r.Send(kV2, release, TPP_UPDATES_IN_TRIAL_WAIT, 7, 0).outcome, N(TPP_UPDATES_OUTCOME_READY));  // stored and checked, not applied: the cut is counted from here
      fake_cut_arm(&r.board.fakes().cut, at, mode, 1);
      (void)r.Send(kV2, release);
      fired += r.board.fakes().cut.at == 0 || r.board.fakes().cut.count >= at ? 1 : 0;
      fake_cut_arm(&r.board.fakes().cut, 0, FAKE_CUT_NONE, 0);
      r.RunFor(65000);  // what is on trial ends
      const auto st = r.Ask();
      EXPECT_EQ(r.board.fakes().boot.bad_boots, 0u);
      EXPECT_EQ(st.running.major, r.board.program());
      EXPECT_EQ(st.running_confirmed, 1u);
      EXPECT_EQ(r.Send(kV2, release, TPP_UPDATES_IN_TRIAL_CONFIRM, 8).outcome, N(TPP_UPDATES_OUTCOME_CONFIRMED));  // and the next update works
    }
  }
  EXPECT_GT(fired, 5);
}
