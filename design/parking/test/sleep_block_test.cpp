// sleep_block_test.cpp: a damaged retained block is a clean start, and the same scenario without any sleep (a chip that keeps RAM) gives the same reports.
#include "sleep_helpers.hpp"

using namespace tpp_fw_test;

namespace {

/// Power on, one deep sleep, damage byte i of the block (or none: i past the block) and wake. True when the chip woke.
bool WakeWithDamage(SleepRig& r, std::size_t i) {
  if (!r.PowerOn() || !r.Sleep()) return false;
  if (i < sizeof r.block) reinterpret_cast<unsigned char*>(&r.block)[i] ^= 0x01;
  return r.Wake();
}

}  // namespace

// (7) A damaged retained block (the check value is wrong) is a clean start: kept is all zero, so both levels are Unknown from now and the start report goes again,
// as number 1; the alarms begin from this boot. A flipped bit anywhere in the block does it, in every byte of it.
TEST(Sleep, DamagedBlockIsACleanStart) {
  SleepRig good;
  ASSERT_TRUE(WakeWithDamage(good, sizeof good.block));  // the control: no damage
  EXPECT_TRUE(good.runner().restored());
  EXPECT_EQ(good.host.report_count, 1u);  // no second start report
  for (std::size_t i = 0; i < sizeof good.block; ++i) {
    SleepRig r;
    ASSERT_TRUE(WakeWithDamage(r, i));
    EXPECT_FALSE(r.runner().restored());
    EXPECT_EQ(r.host.report_count, 2u);
    if (r.host.report_count != 2u) return;
    EXPECT_EQ(Report(r, 1).reason, pv::kReasonStart);
    EXPECT_EQ(Report(r, 1).sequence, 1);
    EXPECT_GT(r.runner().next_alarm(), r.woke_at.back() + kPeriod - 1);  // the measuring alarm counts 30 s from this boot, not from the saved due time
  }
}

// (7b) The same after a settled life: the levels, the number and the start flag are gone, the heartbeat begins again, and the next report is a start report.
TEST(Sleep, DamagedBlockAfterSettlingForgetsTheLevels) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  ASSERT_TRUE(r.Sleep());
  r.block.kept[0] ^= 0x80;
  ASSERT_TRUE(r.Wake());
  EXPECT_FALSE(r.runner().restored());
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonStart);
  EXPECT_EQ(Report(r, 2).sequence, 1);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateUnknown);
  EXPECT_EQ(Report(r, 2).bay.lower.state, pv::kStateUnknown);
  EXPECT_EQ(Report(r, 2).bay.upper.state_age.seconds, 0);
  for (int i = 0; i < 3; ++i) ASSERT_TRUE(r.Cycle());  // three readings: Free again, as number 2
  ASSERT_EQ(r.host.report_count, 4u);
  EXPECT_EQ(Report(r, 3).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 3).sequence, 2);
}
