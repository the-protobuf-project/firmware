// hold_test.cpp: max_hold_ms: 5000 of firmware.yaml on the device: with the link open, the dimmer goes off 5 s after the last write, and stays on while the computer
// writes it again. ../../parts-c runs the same file on an owner's code in C.
#include "rig.hpp"

using gadget_test::kDimmerPin;
using gadget_test::Rig;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
/// Sets the dimmer by a call; true when the device said Ok.
bool Dim(Rig& r, std::int32_t permille) { return r.host.adjust_dimmer(permille, r.now).ok() && r.RunAnswer() && r.host.answer.status == Rpc::Ok; }
}  // namespace

TEST(GadgetHold, TheWiringHasTheTimeOfTheFile) {
  EXPECT_EQ(gadget::kWiring[2].max_hold_ms, 5000u);
  EXPECT_EQ(gadget::kWiring[0].max_hold_ms, 0u);
}

TEST(GadgetHold, TheDimmerGoesOffAfterFiveSecondsWithTheLinkOpen) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  const std::uint64_t before = r.now;
  ASSERT_TRUE(Dim(r, 600));
  ASSERT_TRUE(r.RunUntil([] { return sim::pwm_permille(kDimmerPin) == 0; }, 6000));
  EXPECT_GE(r.now - before, 5000u);
  EXPECT_LE(r.now - before, 5050u);
  EXPECT_EQ(r.runner.life(), tpp::fw::Life::Running);
  EXPECT_EQ(r.State().dim_permille, 0);  // the device says so
  ASSERT_TRUE(Dim(r, 600));              // and takes the next write
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 600u);
}

TEST(GadgetHold, RepeatedWritesInTheHandlerKeepItOn) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  for (int i = 0; i < 5; ++i) {
    ASSERT_TRUE(Dim(r, 600));  // the same value each time
    r.RunFor(4500);
    EXPECT_EQ(sim::pwm_permille(kDimmerPin), 600u);
  }
  ASSERT_EQ(r.State().status, Rpc::Ok);  // a call that writes nothing keeps nothing on
  r.RunFor(600);
  EXPECT_EQ(sim::pwm_permille(kDimmerPin), 0u);
}
