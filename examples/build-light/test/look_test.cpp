// look_test.cpp: how the light looks, frame by frame: no step that shows in a breath, comfortable brightness, no jump between phases, and silence when nothing moves.
#include <algorithm>
#include <cstdlib>

#include "rig.hpp"

using namespace buildlight_test;
namespace sim = tpp::fw::sim;

namespace {
/// The strongest channel of a colour.
int Peak(std::uint32_t c) { return static_cast<int>(std::max({c >> 16, (c >> 8) & 0xFFu, c & 0xFFu})); }
}  // namespace

TEST(Look, TheBreathHasNoStepOverFivePercentAndNeverGoesDark) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start() && r.RunOpen());
  ASSERT_TRUE(r.Report(kRunning));
  int least = 255;
  int most = 0;
  int last = Peak(Led());
  std::uint64_t changed = r.now;
  for (int i = 0; i < 12000; ++i) {  // three breaths
    r.RunFor(1);
    const int now = Peak(Led());
    if (now != last) {
      EXPECT_LE(std::abs(now - last) * 20, std::min(now, last));  // 5 % of the light
      EXPECT_GE(r.now - changed, 25u);                            // never more than 40 frames a second
      changed = r.now;
    }
    last = now;
    least = std::min(least, now);
    most = std::max(most, now);
  }
  EXPECT_EQ(least, 20);
  EXPECT_EQ(most, 90);
}

TEST(Look, NoPhaseIsBrightAndNoChangeJumps) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start() && r.RunOpen());
  for (int from = kRunning; from <= kCleared; ++from) {
    for (int to = kRunning; to <= kCleared; ++to) {
      ASSERT_TRUE(r.Report(from));
      r.RunFor(static_cast<std::uint32_t>(700 * from + 300 * to));  // somewhere in the breath
      std::uint32_t last = Led();
      ASSERT_TRUE(r.host.report(to, "", r.now).ok());
      for (int i = 0; i < 1200; ++i) {
        r.RunFor(1);
        const std::uint32_t now = Led();
        for (int shift : {0, 8, 16}) EXPECT_LE(std::abs(static_cast<int>((now >> shift) & 0xFFu) - static_cast<int>((last >> shift) & 0xFFu)), 12);
        EXPECT_LE(Peak(now), 90);
        last = now;
      }
    }
  }
}

TEST(Look, TheSameReportAgainDoesNotDisturbTheBreath) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start() && r.RunOpen());
  ASSERT_TRUE(r.Report(kRunning, "one"));
  while (Peak(Led()) < 60) r.RunFor(1);
  const int before = Peak(Led());
  ASSERT_TRUE(r.host.report(kRunning, "two", r.now).ok() && r.RunAnswer());
  EXPECT_STREQ(r.host.answer.light.build, "two");
  EXPECT_LE(std::abs(Peak(Led()) - before), 4);
  r.RunFor(300);
  EXPECT_GT(Peak(Led()), 40);  // it did not go back to the low end
}

TEST(Look, NothingIsSentToTheLedWhenNothingMoves) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start() && r.RunOpen());
  for (int phase : {kPassed, kFailed, kCleared}) {
    ASSERT_TRUE(r.Report(phase));
    const std::size_t sent = sim::action_count();
    r.RunFor(30000);
    EXPECT_EQ(sim::action_count(), sent);
  }
}
