// small_test.cpp: what only a C app has: an event and a method left out of the table, and the handles used from an event. The rest of the behaviour is tested by the
// test program of ../parts, which runs on app/app.c too.
#include "rig.hpp"
#include "small_app.h"

using gadget_test::kButtonPin;
using gadget_test::kDimmerPin;
using gadget_test::kSensorPin;
using gadget_test::Rig;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
/// A rig on a new chip whose sensor pin has a voltage before the device starts.
struct Open : Rig {
  /// Starts and opens the session; false when it did not.
  bool Go(std::uint32_t mv) {
    sim::reset();
    sim::set_adc_mv(kSensorPin, mv);
    small = small_seen{};
    return Start() && RunOpen();
  }
  /// Presses the button and lets it settle.
  void Press() {
    sim::set_input(kButtonPin, 0);
    RunFor(60);
  }
};
}  // namespace

TEST(Small, AnEventUsesThePartsAndTheOneLeftOutIsSkipped) {
  Open r;
  ASSERT_TRUE(r.Go(700));
  r.Press();
  EXPECT_EQ(small.presses, 1u);
  EXPECT_TRUE(small.down);
  EXPECT_EQ(small.set, TPP_LINK_OK);
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 700u);
  sim::set_input(kButtonPin, 1);  // button_released is not in the table
  r.RunFor(60);
  EXPECT_FALSE(r.app.parts.button.pressed());
  EXPECT_EQ(small.presses, 1u);
  EXPECT_EQ(r.State().status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.sensor_mv, 700);
  EXPECT_EQ(r.host.answer.dim_permille, 700);
}

TEST(Small, TooMuchForTheDimmerIsRefusedAndNothingMoves) {
  Open r;
  ASSERT_TRUE(r.Go(1001));
  r.Press();
  EXPECT_EQ(small.set, TPP_LINK_E_INVALID_ARGUMENT);
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 0u);
}

TEST(Small, AMethodLeftOutIsNotImplemented) {
  Open r;
  ASSERT_TRUE(r.Go(0));
  ASSERT_TRUE(r.host.adjust_dimmer(5, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 0u);
}

TEST(Small, WhatAnEventSwitchedOnGoesSafeAfterALostLink) {
  Open r;
  ASSERT_TRUE(r.Go(400));
  r.Press();
  ASSERT_EQ(sim::pwm_permille(kDimmerPin), 400u);
  r.host.Close();
  EXPECT_TRUE(r.RunUntil([] { return sim::pwm_permille(kDimmerPin) == 0; }, 60000));
  EXPECT_EQ(r.app.parts.dimmer.value(), 0u);
}

TEST(Small, WhatIsRememberedComesBackAfterThePowerWasCut) {
  {
    Open r;
    ASSERT_TRUE(r.Go(300));
    EXPECT_EQ(small.kept, -1);
    EXPECT_EQ(small.mv, -1);
    r.Press();
    ASSERT_EQ(r.State().status, Rpc::Ok);
    r.RunFor(2100);
  }
  sim::power_loss();
  small = small_seen{};
  Rig r;
  ASSERT_TRUE(r.Start());
  EXPECT_EQ(small.kept, 1);
  EXPECT_STREQ(small.label, "somebody");
  EXPECT_EQ(small.mv, 300);
}
