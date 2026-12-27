// parts_test.cpp: the gadget on a computer: the owner's real App on the GENERATED base, over the simulated chip, with a host on Link's memory wire. The button reaches the
// app's methods, the sensor's millivolts reach GetGadgetState, AdjustDimmer sets the dimmer, and a lost link brings the dimmer to its safe value.
// ../../parts-c runs the same file on an owner's code in C: what the owner counted is asked over the link (Rig::State).
#include "rig.hpp"

using gadget_test::kButtonPin;
using gadget_test::kDimmerPin;
using gadget_test::kSensorPin;
using gadget_test::Rig;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

TEST(Gadget, TheDimmerIsAtItsSafeValueBeforeTheFirstMessage) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_GE(sim::action_count(), 2u);
  EXPECT_EQ(sim::action_at(0).kind, sim::Kind::Setup);  // Boot: the pin is a low output first
  EXPECT_EQ(sim::action_at(0).pin, kDimmerPin);
  EXPECT_EQ(sim::action_at(0).level, 0);
  EXPECT_TRUE(sim::pwm_active(kDimmerPin));
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 0u);
  EXPECT_EQ(sim::pwm_hz(kDimmerPin), 20000u);  // pwm_hz of firmware.yaml
  EXPECT_EQ(sim::level(kButtonPin), 1);        // pull: up
  ASSERT_TRUE(r.RunOpen());
  EXPECT_EQ(r.State().status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.presses, 0);
  EXPECT_EQ(r.host.answer.releases, 0);
}

TEST(Gadget, PressAndReleaseReachTheMethodsOfTheApp) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  const std::uint64_t down = r.now;
  sim::set_input(kButtonPin, 0);  // down, with a bounce
  sim::set_input(kButtonPin, 1);
  sim::set_input(kButtonPin, 0);
  r.RunFor(10);
  ASSERT_EQ(r.State().status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.presses, 0);
  ASSERT_LT(r.now - down, 30u);  // the answer came before debounce_ms: 30 had passed
  r.RunFor(60);
  ASSERT_EQ(r.State().status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.presses, 1);
  EXPECT_EQ(r.host.answer.releases, 0);
  sim::set_input(kButtonPin, 1);
  r.RunFor(60);
  ASSERT_EQ(r.State().status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.presses, 1);
  EXPECT_EQ(r.host.answer.releases, 1);
}

TEST(Gadget, TheMillivoltsOfTheSensorReachTheMethod) {
  sim::reset();
  sim::set_adc_mv(kSensorPin, 1650);
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.get(r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.sensor_mv, 1650);
  sim::set_adc_mv(kSensorPin, 2400);
  ASSERT_TRUE(r.host.get(r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.sensor_mv, 2400);
}

TEST(Gadget, ACallSetsTheDimmerAndAValueOutsideTheRangeIsRefused) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.adjust_dimmer(600, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.dim_permille, 600);
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 600u);
  for (const std::int32_t bad : {1001, INT32_MAX}) {
    ASSERT_TRUE(r.host.adjust_dimmer(bad, r.now).ok());
    ASSERT_TRUE(r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument);
    EXPECT_EQ(sim::pwm_permille(kDimmerPin), 600u);  // as it was
  }
  for (const std::int32_t bad : {-1, INT32_MIN}) {
    EXPECT_FALSE(r.host.adjust_dimmer(bad, r.now).ok());  // longer than the bound of the request: it never leaves the computer
    gadget::v1::AdjustDimmerRequest request = gadget_v1_AdjustDimmerRequest_init_zero;
    gadget::v1::GadgetState state = gadget_v1_GadgetState_init_zero;
    request.dim_permille = bad;
    EXPECT_EQ(r.app.AdjustDimmer(request, state), Rpc::InvalidArgument);  // and the owner's code refuses it too
    EXPECT_EQ(sim::pwm_permille(kDimmerPin), 600u);
  }
}

TEST(Gadget, AfterALostLinkTheDimmerGoesToItsSafeValueAndNotBefore) {
  sim::reset();
  tpp::fw::RunnerOptions o;
  o.safe_after_ms = 2000;
  Rig r(o);
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.adjust_dimmer(800, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  ASSERT_EQ(sim::pwm_permille(kDimmerPin), 800u);
  r.host.Close();
  ASSERT_TRUE(r.RunUntil([&r] { return r.runner.life() == tpp::fw::Life::LinkLost; }, 60000));
  r.RunFor(1900);
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 800u);  // not before safe_after
  ASSERT_TRUE(r.RunUntil([] { return sim::pwm_permille(kDimmerPin) == 0; }, 1000));
  EXPECT_EQ(r.app.parts.dimmer.value(), 0u);
}
