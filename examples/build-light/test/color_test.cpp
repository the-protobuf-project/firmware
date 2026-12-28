// color_test.cpp: a colour that a person chooses: what is shown and answered, how long it stays, a finger on a slider, and the requests that are refused.
#include <algorithm>
#include <cstdlib>

#include "rig.hpp"

using namespace buildlight_test;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
/// The largest change of a channel between two colours.
int Jump(std::uint32_t a, std::uint32_t b) {
  int most = 0;
  for (const int shift : {0, 8, 16}) most = std::max(most, std::abs(static_cast<int>((a >> shift) & 0xFFu) - static_cast<int>((b >> shift) & 0xFFu)));
  return most;
}
/// The strongest channel.
int Peak(std::uint32_t c) { return static_cast<int>(std::max({c >> 16, (c >> 8) & 0xFFu, c & 0xFFu})); }

/// An open rig.
struct Colors : Rig {
  /// Gets there; false when it did not.
  bool Go() {
    sim::reset();
    return Start() && RunOpen();
  }
  /// Chooses a colour; false when it was not answered with Ok.
  bool Choose(int hue, int saturation, int brightness) { return host.color(hue, saturation, brightness, now).ok() && RunAnswer() && host.answer.status == Rpc::Ok; }
  /// True when the light says that it shows this colour, and no report.
  bool Says(int hue, int saturation, int brightness) const {
    const auto& l = host.answer.light;
    return l.has_color && l.color.hue_degrees == hue && l.color.saturation_percent == saturation && l.color.brightness_percent == brightness && l.phase == kCleared && l.build[0] == 0;
  }
};
}  // namespace

TEST(Color, IsShownAndSaidAndStays) {
  Colors r;
  ASSERT_TRUE(r.Go() && r.Report(kFailed, "old"));
  EXPECT_FALSE(r.host.answer.light.has_color);
  ASSERT_TRUE(r.Choose(240, 100, 100));
  EXPECT_TRUE(r.Says(240, 100, 100));
  EXPECT_NE(Led(), 0x00003Cu);  // it fades in
  r.RunFor(700);
  EXPECT_EQ(Led(), 0x00003Cu);
  r.RunFor(600000);
  EXPECT_EQ(Led(), 0x00003Cu);
  ASSERT_TRUE(r.host.get(r.now).ok() && r.RunAnswer());
  EXPECT_TRUE(r.Says(240, 100, 100));
  ASSERT_TRUE(r.Choose(359, 0, 50));
  r.RunFor(700);
  EXPECT_EQ(Led(), 0x0F0F0Fu);
  ASSERT_TRUE(r.Choose(0, 0, 0));  // dark, and still chosen
  r.RunFor(700);
  EXPECT_EQ(Led(), kDark);
  EXPECT_TRUE(r.Says(0, 0, 0));
}

TEST(Color, EndsWithAnyReportAlsoWithClearAndWithTheSamePhaseAsBefore) {
  Colors r;
  ASSERT_TRUE(r.Go());
  const struct { int phase; std::uint32_t colour; } want[] = {{kPassed, kGreen}, {kFailed, kRed}, {kCleared, kDark}};
  for (const auto& w : want) {
    ASSERT_TRUE(r.Report(w.phase) && r.Choose(300, 100, 100));
    r.RunFor(700);
    EXPECT_EQ(Led(), 0x3C003Cu);
    ASSERT_TRUE(r.Report(w.phase, "new"));
    EXPECT_EQ(Led(), w.colour);
    EXPECT_FALSE(r.host.answer.light.has_color);
    EXPECT_EQ(r.host.answer.light.phase, w.phase);
  }
}

TEST(Color, IsForgottenWithTheComputer) {
  Colors r;
  ASSERT_TRUE(r.Go() && r.Choose(120, 100, 100));
  r.RunFor(700);
  r.host.Close();
  r.RunFor(2000);
  EXPECT_EQ(Led(), kAlone);
  ASSERT_TRUE(r.host.Reopen() && r.RunOpen());
  r.RunFor(1100);
  EXPECT_EQ(Led(), kDark);
  ASSERT_TRUE(r.host.get(r.now).ok() && r.RunAnswer());
  EXPECT_FALSE(r.host.answer.light.has_color);
}

TEST(Color, FollowsAFingerOnASliderSmoothly) {
  for (const std::uint32_t every : {30u, 100u, 250u}) {
    Colors r;
    ASSERT_TRUE(r.Go() && r.Choose(0, 100, 100));
    r.RunFor(700);
    int behind = 0;
    for (int hue = 3; hue < 360; hue += 3) {
      ASSERT_TRUE(r.host.color(hue, 100, 100, r.now).ok());
      for (std::uint32_t i = 0; i < every; ++i) {
        const std::uint32_t last = Led();
        r.RunFor(1);
        EXPECT_LE(Jump(last, Led()), 6) << hue;
        EXPECT_GE(Peak(Led()), 45) << hue;  // it never starts again from dark
      }
      ASSERT_TRUE(r.host.answer.done && r.Says(hue, 100, 100));
      const tpp::fw::Colour goal = tpp::fw::FromHsv(static_cast<std::uint32_t>(hue), 100, 100, App::kFull);
      behind = std::max(behind, Jump(Led(), static_cast<std::uint32_t>(goal.red << 16 | goal.green << 8 | goal.blue)));
    }
    EXPECT_LE(behind, 20) << every;  // it keeps up with the finger
    r.RunFor(200);
    EXPECT_EQ(Led(), 0x3C0000u);  // and it stops soon after it: 357 degrees is red
  }
}

TEST(Color, ANumberOutOfRangeOrNoColorIsRefusedAndChangesNothing) {
  Colors r;
  ASSERT_TRUE(r.Go() && r.Report(kPassed, "good"));
  const auto refused = [&r] {
    if (!r.RunAnswer() || r.host.answer.status != Rpc::InvalidArgument) return false;
    r.RunFor(1100);
    return Led() == kGreen && r.host.get(r.now).ok() && r.RunAnswer() && r.host.answer.light.phase == kPassed && !r.host.answer.light.has_color && std::strcmp(r.host.answer.light.build, "good") == 0;
  };
  const int bad[][3] = {{360, 100, 100}, {0, 101, 100}, {0, 100, 101}, {5000, 0, 0}};
  for (const auto& b : bad) {
    ASSERT_TRUE(r.host.color(b[0], b[1], b[2], r.now).ok());
    EXPECT_TRUE(refused()) << b[0] << " " << b[1] << " " << b[2];
  }
  ASSERT_TRUE(r.host.color(1, 100, 100, r.now, "lamp").ok());
  EXPECT_TRUE(refused());
  ASSERT_TRUE(r.host.color_raw(Raw{7, {0x0A, 5, 'l', 'i', 'g', 'h', 't'}}, r.now).ok());  // no color
  EXPECT_TRUE(refused());
  for (const std::uint8_t field : {std::uint8_t{0x08}, std::uint8_t{0x10}, std::uint8_t{0x18}}) {  // -1 in each of the three
    const Raw minus{20, {0x0A, 5, 'l', 'i', 'g', 'h', 't', 0x12, 11, field, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01}};
    ASSERT_TRUE(r.host.color_raw(minus, r.now).ok());
    EXPECT_TRUE(refused()) << int{field};
  }
}
