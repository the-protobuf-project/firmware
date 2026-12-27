// settings_limit_test.cpp: how often a host may write settings, over a link: sixteen writes at once, then one a minute, over a restart by command too; and a change
// that the application refuses.
#include "settings_rig.hpp"

using namespace bench_test;

namespace {
constexpr int kOk = google_rpc_Code_OK;                          ///< The command did its job.
constexpr int kTooOften = google_rpc_Code_RESOURCE_EXHAUSTED;  ///< No write is left.

/// Writes other intervals until one is refused; how many were kept.
int Spend(Kept& k) {
  int kept = 0;
  int next = k.read(kInterval).value.value.signed_value;
  while (kept < 100 && k.write(kInterval, Signed(next = next % 3600 + 1)) == kOk) ++kept;
  return kept;
}
}  // namespace

TEST(SettingLimit, AHostCannotWearTheFlashOut) {
  auto k = OpenKept();
  EXPECT_EQ(Spend(*k), 16);
  const int holds = k->read(kInterval).value.value.signed_value;
  const std::uint32_t steps = sim::store_steps();
  for (int i = 0; i < 20; ++i) {
    EXPECT_EQ(k->write(kInterval, Signed(3000 + i)), kTooOften);
    EXPECT_EQ(k->write(kHold, Unsigned(2000 + i)), kTooOften);
    EXPECT_EQ(k->reset(), kTooOften);
  }
  EXPECT_EQ(k->write(kInterval, Signed(3000)), kTooOften);
  EXPECT_STREQ(k->rig().host.answer.value.reply.setting_write.text, "wait: one write a minute");
  Request batch = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  batch.command.batch.steps_count = 1;
  batch.command.batch.steps[0].which_command = tpp_firmware_v1_BatchStep_setting_write_tag;
  batch.command.batch.steps[0].command.setting_write = WriteSetting(kInterval, Signed(3000)).command.setting_write;
  (void)k->rig().Do(batch);  // a batch is no way around it
  EXPECT_EQ(sim::store_steps(), steps);
  EXPECT_EQ(k->write(kInterval, Signed(holds)), kOk);  // an equal value costs nothing
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, holds);
  k->rig().RunFor(60'000);
  EXPECT_EQ(Spend(*k), 1);
}

TEST(SettingLimit, ARestartByCommandHandsOutNothing) {
  auto k = OpenKept();
  EXPECT_EQ(Spend(*k), 16);
  for (int i = 0; i < 3; ++i) {
    EXPECT_EQ(k->rig().Do(Command(tpp_firmware_v1_ExecuteCommandRequest_restart_tag)).reply.restart.status, google_rpc_Code_OK);
    const std::uint32_t before = sim::restart_requests();
    ASSERT_TRUE(k->rig().RunUntil([before] { return sim::restart_requests() > before; }, 500));
    k.reset();
    sim::warm_restart();
    k = std::make_unique<Kept>(tpp::fw::Reach::Cable, false);
    ASSERT_EQ(k->rig().runner.life(), tpp::fw::Life::Running);
    EXPECT_EQ(Spend(*k), 0) << i;
  }
  k->rig().RunFor(60'000);
  EXPECT_EQ(Spend(*k), 1);
}

TEST(SettingLimit, TheButtonAndTheClaimAreNeverBlocked) {
  auto k = OpenKept();
  EXPECT_EQ(Spend(*k), 16);
  sim::set_input(kButtonPin, 0);
  EXPECT_TRUE(k->rig().RunUntil([] { return !sim::store_has(tpp::fw::kKeyOwner); }, 6000));
  sim::set_input(kButtonPin, 1);
  k->rig().RunFor(1000);
  k.reset();
  sim::warm_restart();
  k = std::make_unique<Kept>();  // claims it
  EXPECT_TRUE(sim::store_has(tpp::fw::kKeyOwner));
  EXPECT_EQ(Spend(*k), 0);
}

TEST(SettingLimit, TheApplicationMayRefuseAChange) {
  auto k = OpenKept();
  const auto short_beeps = [](void*, const tpp::fw::NextSettings& next) { return next.number(kBeep) == 0 || next.number(kInterval) <= 60; };
  k->settings.allow_by(short_beeps, nullptr);
  EXPECT_EQ(k->write(kBeep, Flag(true)), kOk);
  EXPECT_EQ(k->write(kInterval, Signed(61)), google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_STREQ(k->rig().host.answer.value.reply.setting_write.text, "the device refuses it");
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, 30);
  k->settings.allow_by([](void*, const tpp::fw::NextSettings& next) { return next.number(kInterval) != 30; }, nullptr);  // not even the defaults
  EXPECT_EQ(k->reset(), google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_TRUE(sim::store_has(tpp::fw::kKeySettings));
}
