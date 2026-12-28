// light_test.cpp: what the owner's App answers and shows, on the simulated chip with a host on Link's memory wire. How the colours move is in look_test.cpp.
#include "rig.hpp"

using namespace buildlight_test;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

TEST(Light, IsDarkBeforeAnythingElse) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Bind());
  ASSERT_TRUE(r.runner.boot(r.now).ok());
  ASSERT_EQ(sim::action_count(), 2u);
  EXPECT_EQ(sim::action_at(0).kind, sim::Kind::Setup);
  EXPECT_EQ(sim::action_at(0).level, 0);
  EXPECT_EQ(sim::action_at(1).kind, sim::Kind::Rgb);
  EXPECT_EQ(sim::action_at(1).level, 0);
  EXPECT_EQ(sim::action_at(1).pin, kLedPin);
}

TEST(Light, WithNoComputerItIsAFaintWhiteAndDarkWhenOneComes) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start(false));
  for (int i = 0; i < 2000; ++i) r.runner.run_due(r.now++);
  EXPECT_EQ(Led(), kAlone);
  ASSERT_TRUE(r.host.Start(r.wire.b()));
  ASSERT_TRUE(r.RunOpen());
  r.RunFor(1100);
  EXPECT_EQ(Led(), kDark);
  ASSERT_TRUE(r.host.get(r.now).ok() && r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_EQ(r.host.answer.light.phase, kCleared);
  EXPECT_STREQ(r.host.answer.light.name, "light");
  EXPECT_STREQ(r.host.answer.light.build, "");
}

TEST(Light, ShowsEachPhaseAndSaysIt) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start() && r.RunOpen());
  const struct { int phase; std::uint32_t colour; } want[] = {{kPassed, kGreen}, {kFailed, kRed}, {kCleared, kDark}, {kFailed, kRed}, {kPassed, kGreen}};
  for (const auto& w : want) {
    ASSERT_TRUE(r.Report(w.phase, "make test"));
    EXPECT_EQ(Led(), w.colour);
    EXPECT_EQ(r.host.answer.light.phase, w.phase);
    EXPECT_STREQ(r.host.answer.light.build, "make test");
    ASSERT_TRUE(r.host.get(r.now).ok() && r.RunAnswer());
    EXPECT_EQ(r.host.answer.light.phase, w.phase);
    EXPECT_STREQ(r.host.answer.light.build, "make test");
    ASSERT_TRUE(r.Report(kRunning, ""));
    EXPECT_NE(Led() & 0xFFu, 0u);
    EXPECT_EQ(Led() & 0xFFFF00u, 0u);  // blue only
    EXPECT_STREQ(r.host.answer.light.build, "");
  }
}

TEST(Light, TheLongestNameOfABuildComesBackWhole) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start() && r.RunOpen());
  const char* longest = "0123456789abcdef0123456789abcdef";  // 32 bytes
  ASSERT_TRUE(r.Report(kPassed, longest));
  EXPECT_STREQ(r.host.answer.light.build, longest);
}

TEST(Light, AnLedThatRefusesFailsTheReport) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start() && r.RunOpen());
  r.RunFor(1100);
  new (&r.app.parts.led) tpp::fw::RgbLed(tpp::fw::Wire{"led", 64, tpp::fw::Role::Output, tpp::fw::Active::High, 0, false});  // the simulated chip has no pin 64
  (void)r.app.parts.led.set(true);
  ASSERT_TRUE(r.host.report(kPassed, "", r.now).ok() && r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Internal);
}
