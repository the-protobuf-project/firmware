// life_test.cpp: the light must not show an old result as if it were true: a computer that leaves, one that dies without a word, one that comes back, a power loss and a crash.
#include "rig.hpp"

using namespace buildlight_test;
using tpp::fw::Life;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
/// A rig that shows the phase.
struct Showing : Rig {
  /// Gets there; false when it did not.
  bool Go(int phase) { return Start() && RunOpen() && Report(phase, "old"); }
};
}  // namespace

TEST(Life, AComputerThatLeavesTakesItsResultWithIt) {
  for (const int phase : {kRunning, kPassed, kFailed}) {
    sim::reset();
    Showing r;
    ASSERT_TRUE(r.Go(phase));
    r.host.Close();
    ASSERT_TRUE(r.RunUntil([&r] { return r.runner.life() == Life::LinkLost; }, 1000));
    r.RunFor(1100);
    EXPECT_EQ(Led(), kAlone);
    r.RunFor(60000);
    EXPECT_EQ(Led(), kAlone);
    ASSERT_TRUE(r.host.Reopen());
    ASSERT_TRUE(r.RunOpen());
    r.RunFor(1100);
    EXPECT_EQ(Led(), kDark);  // the old result does not come back
    ASSERT_TRUE(r.host.get(r.now).ok() && r.RunAnswer());
    EXPECT_EQ(r.host.answer.light.phase, kCleared);
    EXPECT_STREQ(r.host.answer.light.build, "");
    ASSERT_TRUE(r.Report(kPassed));
    EXPECT_EQ(Led(), kGreen);
  }
}

TEST(Life, AComputerThatDiesWithoutAWordIsNoticedWithin17Seconds) {
  for (const int phase : {kRunning, kPassed}) {
    sim::reset();
    Showing r;
    ASSERT_TRUE(r.Go(phase));
    for (int i = 0; i < 17000; ++i) r.runner.run_due(r.now++);  // the host is not pumped: it answers nothing, as after a kill or a pulled cable
    EXPECT_EQ(Led(), kAlone);
    EXPECT_EQ(r.runner.life(), Life::LinkLost);
  }
}

TEST(Life, AQuietComputerThatIsThereKeepsTheResult) {
  sim::reset();
  Showing r;
  ASSERT_TRUE(r.Go(kFailed));
  r.RunFor(600000);  // ten minutes without a call
  EXPECT_EQ(Led(), kRed);
}

TEST(Life, AfterAPowerLossOrACrashTheLightKnowsNothing) {
  for (const bool crash : {false, true}) {
    sim::reset();
    {
      Showing before;
      ASSERT_TRUE(before.Go(kPassed));
    }
    if (crash) {
      sim::crash();
      sim::warm_restart();
    } else {
      sim::power_loss();
    }
    Rig after;
    ASSERT_TRUE(after.Bind() && after.runner.boot(after.now).ok());
    EXPECT_EQ(Led(), kDark);  // an LED keeps its colour over a restart of the chip: dark is sent first
    ASSERT_TRUE(after.runner.start(after.now).ok() && after.host.Start(after.wire.b()));
    ASSERT_TRUE(after.RunOpen());
    ASSERT_TRUE(after.host.get(after.now).ok() && after.RunAnswer());
    EXPECT_EQ(after.host.answer.light.phase, kCleared);
  }
}

TEST(Life, InTheCrashLoopTheLightIsDarkAndRefusesReports) {
  sim::reset();
  for (int i = 0; i < 3; ++i) {
    Rig r;
    ASSERT_TRUE(r.Start(false));
    sim::crash();
    sim::warm_restart();
  }
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_EQ(r.runner.life(), Life::Safe);
  ASSERT_TRUE(r.RunUntil([&r] { return r.host.opened; }));
  ASSERT_TRUE(r.host.report(kPassed, "", r.now).ok() && r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  r.RunFor(2000);
  EXPECT_EQ(Led(), kDark);
}
