// blink_test.cpp: Blink on a computer: the owner's real App on the simulated chip, a host on Link's memory wire. The LED at its safe level before the first message,
// SwitchLed on and off, GetLed. The restarts and the lost link are in life_test.cpp, the bad commands in bad_test.cpp.
#include "rig.hpp"

using blink_test::kLedPin;
using blink_test::Rig;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

TEST(Blink, TheLedIsAtItsSafeLevelBeforeTheFirstMessage) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  EXPECT_TRUE(sim::is_output(kLedPin));
  EXPECT_EQ(sim::level(kLedPin), 0);
  ASSERT_GE(sim::action_count(), 1u);
  EXPECT_EQ(sim::action_at(0).kind, sim::Kind::Setup);  // the very first thing the chip was asked
  EXPECT_EQ(sim::action_at(0).pin, kLedPin);
  EXPECT_EQ(sim::action_at(0).level, 0);
  for (std::size_t i = 0; i < sim::action_count(); ++i) {  // and nothing else yet: only setups of the LED pin at the safe level (Boot, then the part's own start)
    EXPECT_EQ(sim::action_at(i).kind, sim::Kind::Setup) << i;
    EXPECT_EQ(sim::action_at(i).pin, kLedPin) << i;
    EXPECT_EQ(sim::action_at(i).level, 0) << i;
  }
  EXPECT_EQ(blink_test::CountersOf(r.device).packets_out, 0u);
  EXPECT_EQ(blink_test::CountersOf(r.device).packets_in, 0u);
  EXPECT_EQ(r.runner.life(), tpp::fw::Life::LinkWait);
}

TEST(Blink, TheHostSwitchesTheLedOnAndOffAndReadsItBack) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  EXPECT_EQ(r.runner.life(), tpp::fw::Life::Running);
  ASSERT_TRUE(r.host.get_led(r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_FALSE(r.host.answer.on);  // GetLed before any switch: off
  ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_TRUE(r.host.answer.on);
  EXPECT_STREQ(r.host.answer.name, "led");
  EXPECT_EQ(sim::level(kLedPin), 1);
  ASSERT_TRUE(r.host.get_led(r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_TRUE(r.host.answer.on);
  EXPECT_STREQ(r.host.answer.name, "led");
  ASSERT_TRUE(r.host.switch_led(false, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_FALSE(r.host.answer.on);
  EXPECT_EQ(sim::level(kLedPin), 0);
}

TEST(Blink, SwitchingTheLedTwiceTheSameWayLeavesItThere) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  for (int i = 0; i < 2; ++i) {
    ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
    ASSERT_TRUE(r.RunAnswer());
    EXPECT_TRUE(r.host.answer.on);
    EXPECT_EQ(sim::level(kLedPin), 1);
  }
}

TEST(Blink, ALedWithAnotherNameIsRefusedAndThePinIsNotTouched) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  const std::size_t actions = sim::action_count();
  ASSERT_TRUE(r.host.switch_named("lamp", r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument);
  EXPECT_EQ(sim::action_count(), actions);
  EXPECT_EQ(sim::level(kLedPin), 0);
}
