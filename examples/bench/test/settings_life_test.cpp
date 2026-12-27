// settings_life_test.cpp: the setting commands when things go wrong: the power goes while a value is saved, the store is full, damaged or silent, and the states and
// the transports that refuse them.
#include "settings_rig.hpp"

using namespace bench_test;
using tpp::fw::Life;

TEST(SettingLife, AnUnclaimedDeviceRefusesThemAll) {
  auto k = OpenKept(tpp::fw::Reach::Cable, false);
  for (const Request& q : {ListSettings(0), ReadSetting(kInterval), WriteSetting(kHold, Unsigned(1000)), WriteSetting(kInterval, Signed(5)),
                           Command(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag), SetupPwm(kFreePin), Pwm(kFreePin, 1), SetupAnalog(kFreePin), Analog(kFreePin)}) {
    EXPECT_EQ(k->device.Status(q), 9) << q.which_command;  // FAILED_PRECONDITION
  }
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeySettings) || sim::store_has(tpp::fw::kKeyClaimHold));
}

TEST(SettingLife, ARadioMayReadAndNotWrite) {
  auto k = OpenKept(tpp::fw::Reach::Radio);
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, 30);
  EXPECT_EQ(k->rig().Do(ListSettings(0)).reply.setting_list.entries_count, 4);
  EXPECT_EQ(k->read(kPin).status, google_rpc_Code_PERMISSION_DENIED);
  EXPECT_EQ(Status(k->rig().Do(Analog(kFreePin))), google_rpc_Code_FAILED_PRECONDITION);  // it reads: allowed, and the pin is not set up
  Request batch = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  batch.command.batch.steps_count = 1;
  batch.command.batch.steps[0].which_command = tpp_firmware_v1_BatchStep_setting_write_tag;
  for (const Request& q : {WriteSetting(kInterval, Signed(5)), WriteSetting(kHold, Unsigned(1000)), Command(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag),
                           Pwm(kFreePin, 1), SetupAnalog(kFreePin), batch}) {
    EXPECT_EQ(k->device.Status(q), 7) << q.which_command;  // PERMISSION_DENIED
  }
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeySettings));
}

TEST(SettingLife, ThePowerGoesAtAnyStepOfASave) {
  bool whole = false;
  for (std::uint32_t cut = 0; !whole && cut < 400; ++cut) {
    auto k = OpenKept();
    ASSERT_EQ(k->write(kInterval, Signed(11)), google_rpc_Code_OK);
    sim::store_cut_after(cut);
    const int status = k->write(kInterval, Signed(22));  // the device answers: it does not stop
    whole = !sim::store_cut();
    EXPECT_EQ(status, whole ? google_rpc_Code_OK : google_rpc_Code_INTERNAL) << cut;
    k.reset();
    sim::power_loss();
    Kept later(tpp::fw::Reach::Cable, false);
    EXPECT_EQ(later.rig().runner.life(), Life::Running) << cut;  // still claimed
    const auto got = later.read(kInterval);
    EXPECT_EQ(got.status, google_rpc_Code_OK);
    EXPECT_TRUE(got.value.value.signed_value == 22 || (!whole && got.value.value.signed_value == 11)) << cut;
  }
  EXPECT_TRUE(whole);
}

TEST(SettingLife, AFullStoreIsAnAnswer) {
  auto k = OpenKept();
  std::byte one{1};
  sim::store_keep_room(false);  // an older firmware filled it
  for (std::uint32_t key = tpp::fw::kFirstAppKey; k->device.store.save(key, {&one, 1}).ok(); ++key) {
  }
  EXPECT_EQ(k->write(kInterval, Signed(5)), google_rpc_Code_RESOURCE_EXHAUSTED);
  EXPECT_STREQ(k->rig().host.answer.value.reply.setting_write.text, "the store is full");
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, 30);
  EXPECT_EQ(k->rig().runner.life(), Life::Running);
}

TEST(SettingLife, ADamagedStoreIsSaidCountedAndRepaired) {
  auto k = OpenKept();
  ASSERT_EQ(k->write(kInterval, Signed(5)), google_rpc_Code_OK);
  ASSERT_TRUE(sim::store_damage(tpp::fw::kKeySettings, 2));
  k.reset();
  sim::power_loss();
  Kept later(tpp::fw::Reach::Cable, false);
  const auto got = later.read(kInterval);
  EXPECT_EQ(got.status, google_rpc_Code_DATA_LOSS);
  EXPECT_EQ(got.value.value.signed_value, 30);  // the default holds, and is told
  EXPECT_EQ(later.rig().Do(ListSettings(0)).reply.setting_list.status, google_rpc_Code_DATA_LOSS);
  EXPECT_GE(later.rig().Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health.store_failures, 1);
  later.rig().RunFor(100);
  EXPECT_EQ(later.rig().host.last(tpp_firmware_v1_PublishEventRequest_fault_tag).event.fault.kind, tpp_firmware_v1_FaultKind_FAULT_KIND_STORE);
  EXPECT_EQ(later.reset(), google_rpc_Code_OK);
  EXPECT_EQ(later.read(kInterval).status, google_rpc_Code_OK);
  EXPECT_EQ(later.rig().runner.life(), Life::Running);
}

TEST(SettingLife, TheHoldTimeOfTheSettingGivesTheClaimUpAndAResetKeepsTheOwner) {
  auto k = OpenKept();
  ASSERT_EQ(k->write(kHold, Unsigned(1000)), google_rpc_Code_OK);
  ASSERT_EQ(k->write(kInterval, Signed(5)), google_rpc_Code_OK);
  EXPECT_TRUE(sim::store_has(tpp::fw::kKeyOwner));
  sim::set_input(kButtonPin, 0);
  EXPECT_TRUE(k->rig().RunUntil([] { return !sim::store_has(tpp::fw::kKeyOwner); }, 1500));
  k = OpenKept();
  EXPECT_EQ(k->reset(), google_rpc_Code_OK);
  EXPECT_TRUE(sim::store_has(tpp::fw::kKeyOwner));
  EXPECT_EQ(k->rig().runner.life(), Life::Running);
}

TEST(SettingLife, InSafeTheSettingsAnswerAndThePinsDoNot) {
  auto k = OpenKept();
  for (int i = 0; i < 8 && k->rig().runner.life() != Life::Safe; ++i) {
    k.reset();
    sim::crash();
    sim::warm_restart();
    k = std::make_unique<Kept>(tpp::fw::Reach::Cable, false);
  }
  ASSERT_EQ(k->rig().runner.life(), Life::Safe);
  EXPECT_EQ(k->write(kInterval, Signed(7)), google_rpc_Code_OK);  // a bad setting may be why it crashes
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, 7);
  for (const Request& q : {SetupPwm(kFreePin), Pwm(kFreePin, 1), SetupAnalog(kFreePin), Analog(kFreePin)}) EXPECT_EQ(Status(k->rig().Do(q)), google_rpc_Code_UNIMPLEMENTED);
  EXPECT_EQ(sim::pwm_count(), 0u);
}
