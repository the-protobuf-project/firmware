// kept_color_test.cpp: the colour that a person chose stays when the computer leaves and when the power is cut; a build report covers it, and "clear" ends it.
#include "rig.hpp"
#include "tpp/hw_sim_store.hpp"

using namespace buildlight_test;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
constexpr std::uint32_t kChosen = 0x00003C;  ///< Hue 240 at 100 percent.
/// A rig that can choose a colour.
struct Lamp : Rig {
  /// Starts, with no reset of the chip; false when it did not open.
  bool Go() { return Start() && RunOpen(); }
  /// Chooses blue and lets it reach the flash.
  bool Blue() {
    if (!host.color(240, 100, 100, now).ok() || !RunAnswer() || host.answer.status != Rpc::Ok) return false;
    RunFor(12500);
    return Led() == kChosen;
  }
  /// True when the light says that it shows a colour.
  bool SaysColor() { return host.get(now).ok() && RunAnswer() && host.answer.light.has_color; }
};
}  // namespace

TEST(KeptColor, ComesBackAfterThePowerWasCut) {
  sim::reset();
  {
    Lamp r;
    ASSERT_TRUE(r.Go() && r.Blue());
  }
  sim::power_loss();
  Lamp r;
  ASSERT_TRUE(r.Start(false));
  r.RunFor(1100);
  EXPECT_EQ(Led(), kChosen);  // with no computer or phone near
  ASSERT_TRUE(r.host.Start(r.wire.b()) && r.RunOpen());
  r.RunFor(1100);
  EXPECT_EQ(Led(), kChosen);
  EXPECT_TRUE(r.SaysColor());
  EXPECT_EQ(r.host.answer.light.color.hue_degrees, 240);
}

TEST(KeptColor, StaysWhenTheComputerLeavesAndComesBackAfterAReport) {
  sim::reset();
  Lamp r;
  ASSERT_TRUE(r.Go() && r.Blue());
  r.host.Close();
  r.RunFor(2000);
  EXPECT_EQ(Led(), kChosen);
  ASSERT_TRUE(r.host.Reopen() && r.RunOpen() && r.Report(kFailed));
  EXPECT_EQ(Led(), kRed);
  EXPECT_FALSE(r.SaysColor());
  r.host.Close();
  r.RunFor(2000);
  EXPECT_EQ(Led(), kChosen);  // the report is old, the choice is not
}

TEST(KeptColor, ClearEndsIt) {
  sim::reset();
  {
    Lamp r;
    ASSERT_TRUE(r.Go() && r.Blue() && r.Report(kCleared));
    EXPECT_EQ(Led(), kDark);
    r.RunFor(12000);
  }
  sim::power_loss();
  Lamp r;
  ASSERT_TRUE(r.Go());
  r.RunFor(1100);
  EXPECT_EQ(Led(), kDark);
  EXPECT_FALSE(r.SaysColor());
}

TEST(KeptColor, ADamagedOneIsNotShown) {
  sim::reset();
  {
    Lamp r;
    ASSERT_TRUE(r.Go() && r.Blue());
  }
  ASSERT_TRUE(sim::store_damage(tpp::fw::kFirstAppKey, 6));
  sim::power_loss();
  Lamp r;
  ASSERT_TRUE(r.Start(false));
  r.RunFor(1100);
  EXPECT_EQ(Led(), kAlone);
}
