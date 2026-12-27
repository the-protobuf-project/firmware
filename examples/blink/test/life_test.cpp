// life_test.cpp: the device in each state of its life: a restart (a power loss, or a crash) in each state comes back with the LED at its safe level before anything else,
// and a lost link leaves the LED as the owner's code set it (the LED does not need the link) while the device goes on.
#include "rig.hpp"

using blink_test::kLedPin;
using blink_test::Rig;
using tpp::fw::Life;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
/// What the first action of a start must be: the safe setup of the LED, before anything of the application.
void ExpectSafeFirst() {
  ASSERT_GE(sim::action_count(), 1u);
  EXPECT_EQ(sim::action_at(0).kind, sim::Kind::Setup);
  EXPECT_EQ(sim::action_at(0).pin, kLedPin);
  EXPECT_EQ(sim::action_at(0).level, 0);
}
/// Brings a rig on a new chip to the crash loop's Safe state: three crashes in a row, the last one in this rig. False when it did not get there.
bool ReachSafe(Rig& r) {
  { Rig first; if (!first.Start(false)) return false; }
  for (int i = 0; i < 2; ++i) {
    sim::crash();
    sim::warm_restart();
    Rig again;
    if (!again.Start(false)) return false;
  }
  sim::crash();
  sim::warm_restart();
  return r.Start() && r.runner.life() == Life::Safe;
}
/// Brings a rig to the state, with the LED on where the state lets it be on. False when it could not.
bool Reach(Rig& r, Life state) {
  switch (state) {
    case Life::Boot: return r.Bind() && r.runner.life() == Life::Boot;  // nothing has run
    case Life::Check: return r.Bind() && r.runner.boot(r.now).ok() && r.runner.life() == Life::Check;
    case Life::LinkWait: return r.Start(false) && r.app.parts.led.set(true) == 0 && r.runner.life() == Life::LinkWait;
    case Life::Running: return r.Start() && r.RunOpen() && r.host.switch_led(true, r.now).ok() && r.RunAnswer() && sim::level(kLedPin) == 1;
    case Life::LinkLost:
      if (!Reach(r, Life::Running)) return false;
      r.host.Close();
      return r.RunUntil([&r] { return r.runner.life() == Life::LinkLost; }, 60000);
    case Life::Safe: return ReachSafe(r);
    default: return false;
  }
}
/// The chip loses its power (or crashes and starts again), and a new rig is the program that starts on it.
void Restart(bool crash) {
  if (crash) {
    sim::crash();
    sim::warm_restart();
  } else {
    sim::power_loss();
  }
}
}  // namespace

TEST(Life, AfterAPowerLossFromEveryStateTheDeviceStartsSafeFirstAndIsUseful) {
  for (const Life state : {Life::Boot, Life::Check, Life::LinkWait, Life::Running, Life::LinkLost, Life::Safe}) {
    sim::reset();
    {
      Rig before;
      ASSERT_TRUE(Reach(before, state)) << tpp::fw::LifeName(state);
      EXPECT_EQ(before.runner.life(), state);
    }
    Restart(false);
    EXPECT_EQ(sim::action_count(), 0u);  // the power is back and nothing has run yet
    Rig after;
    ASSERT_TRUE(after.Start()) << tpp::fw::LifeName(state);
    ExpectSafeFirst();
    EXPECT_EQ(after.runner.boot_info().reason, TPP_HW_RESET_POWER_ON);
    EXPECT_EQ(after.runner.life(), Life::LinkWait) << tpp::fw::LifeName(state);  // also from Safe: a power loss is a clean start
    EXPECT_EQ(sim::level(kLedPin), 0) << tpp::fw::LifeName(state);
    ASSERT_TRUE(after.RunOpen()) << tpp::fw::LifeName(state);
    ASSERT_TRUE(after.host.switch_led(true, after.now).ok());
    ASSERT_TRUE(after.RunAnswer());
    EXPECT_EQ(after.host.answer.status, Rpc::Ok) << tpp::fw::LifeName(state);
    EXPECT_EQ(sim::level(kLedPin), 1);
  }
}

TEST(Life, AfterACrashFromEveryStateTheDeviceStartsSafeFirstAndCountsIt) {
  for (const Life state : {Life::Boot, Life::Check, Life::LinkWait, Life::Running, Life::LinkLost}) {
    sim::reset();
    {
      Rig before;
      ASSERT_TRUE(Reach(before, state)) << tpp::fw::LifeName(state);
    }
    Restart(true);
    Rig after;
    ASSERT_TRUE(after.Start()) << tpp::fw::LifeName(state);
    ExpectSafeFirst();
    EXPECT_EQ(after.runner.boot_info().reason, TPP_HW_RESET_CRASH);
    EXPECT_EQ(after.runner.life(), Life::LinkWait) << tpp::fw::LifeName(state);
    EXPECT_EQ(sim::level(kLedPin), 0) << tpp::fw::LifeName(state);
  }
}

TEST(Life, InSafeTheLinkAnswersButTheLedIsNeverSwitched) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(ReachSafe(r));
  ExpectSafeFirst();
  ASSERT_TRUE(r.RunUntil([&r] { return r.host.opened; }));  // the link opens: the device can be reached to say what it is doing
  const std::size_t actions = sim::action_count();
  ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  EXPECT_EQ(sim::action_count(), actions);
  EXPECT_EQ(sim::level(kLedPin), 0);
}

TEST(Life, ALostLinkLeavesTheLedAsItWasAndTheDeviceGoesOnForAHostThatComesBack) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(Reach(r, Life::LinkLost));
  EXPECT_EQ(sim::level(kLedPin), 1);
  r.RunFor(20000);  // longer than safe_after (5 s): the LED does not need the link, so it is not switched off
  EXPECT_EQ(sim::level(kLedPin), 1);
  EXPECT_EQ(r.runner.life(), Life::LinkLost);
  ASSERT_TRUE(r.host.Reopen());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.get_led(r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_TRUE(r.host.answer.on);
  ASSERT_TRUE(r.host.switch_led(false, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(sim::level(kLedPin), 0);
}
