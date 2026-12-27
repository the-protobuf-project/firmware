// dial_test.cpp: the dial on a computer: the owner's App on the GENERATED base and the GENERATED table of settings, over the simulated chip, with a host on Link's memory
// wire: the defaults of firmware.yaml, the ranges of the proto, a change that reaches the lamp, a power loss, the secret and the hold time of the claim.
#include "rig.hpp"

using namespace dial_test;
namespace setting = dial::setting;

TEST(Dial, ShinesWithTheDefaultsOfTheYamlAndThenWithWhatAHostWrites) {
  auto r = New();
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);  // 300 - 5
  EXPECT_EQ(r->Number(setting::brightness, 1000), kOk);
  EXPECT_EQ(sim::pwm_permille(kLamp), 995u);  // settings_changed() of the App ran
  EXPECT_EQ(r->Number(setting::trim, -50), kOk);
  EXPECT_EQ(r->Write(setting::night, tpp_firmware_v1_SettingValue_flag_tag, [](auto& v) { v.flag = true; }), kOk);
  EXPECT_EQ(sim::pwm_permille(kLamp), 95u);
  EXPECT_EQ(r->Number(setting::mode, dial_v1_Settings_Mode_MODE_OFF), kOk);
  EXPECT_EQ(sim::pwm_permille(kLamp), 0u);
  EXPECT_EQ(r->Number(setting::mode, 1), kOk);
  r.reset();
  sim::power_loss();
  EXPECT_TRUE(sim::set_input(dial::kWiring[1].pin, 1));
  Rig later;
  EXPECT_EQ(later.runner.life(), tpp::fw::Life::Running);
  EXPECT_EQ(sim::pwm_permille(kLamp), 95u);  // kept: started() reads them
  EXPECT_EQ(later.Do(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag).reply.settings_reset.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);
}

TEST(Dial, ADeviceThatLostItsOwnerNeverShinesWithTheOldSettings) {
  auto r = New();
  EXPECT_EQ(r->Number(setting::brightness, 1000), kOk);
  EXPECT_EQ(r->Write(setting::pairing_code, tpp_firmware_v1_SettingValue_bytes_value_tag, [](auto& v) { v.bytes_value.size = 4; }), kOk);
  ASSERT_TRUE(sim::store_damage(tpp::fw::kKeyOwner, 2));
  r.reset();
  sim::power_loss();
  EXPECT_TRUE(sim::set_input(dial::kWiring[1].pin, 1));
  Rig later;
  EXPECT_EQ(later.runner.life(), tpp::fw::Life::Unclaimed);
  EXPECT_EQ(sim::pwm_permille(kLamp), 0u);  // started() did not run
  EXPECT_EQ(later.app.settings.number(setting::brightness), 300);
  EXPECT_EQ(later.Do(tpp_firmware_v1_ExecuteCommandRequest_claim_tag).reply.claim.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);  // the defaults
  EXPECT_EQ(later.app.settings.value(setting::pairing_code).size, 0);
}

TEST(Dial, ShinesWithTheOwnersSettingsWhenTheOwnerIsReadLate) {
  auto r = New();
  EXPECT_EQ(r->Number(setting::brightness, 1000), kOk);
  r.reset();
  sim::power_loss();
  EXPECT_TRUE(sim::set_input(dial::kWiring[1].pin, 1));
  sim::store_fail_call(0, false);
  Rig later;
  EXPECT_EQ(later.runner.life(), tpp::fw::Life::Unclaimed);
  EXPECT_EQ(sim::pwm_permille(kLamp), 0u);
  (void)later.RunUntil([] { return false; });  // 5 s
  (void)later.RunUntil([&] { return later.runner.life() == tpp::fw::Life::Running; });
  EXPECT_EQ(sim::pwm_permille(kLamp), 995u);
}

TEST(Dial, HasTheRangesOfTheProto) {
  auto r = New();
  for (const std::int32_t bad : {-1, 1001}) EXPECT_EQ(r->Number(setting::brightness, bad), google_rpc_Code_OUT_OF_RANGE);
  for (const std::int32_t bad : {-51, 51}) EXPECT_EQ(r->Number(setting::trim, bad), google_rpc_Code_OUT_OF_RANGE);
  for (const std::int32_t bad : {0, 3, -1}) EXPECT_EQ(r->Number(setting::mode, bad), google_rpc_Code_OUT_OF_RANGE);
  const auto limit = [&](std::int64_t n) { return r->Write(setting::run_limit, tpp_firmware_v1_SettingValue_unsigned_value_tag, [n](auto& v) { v.unsigned_value = n; }); };
  EXPECT_EQ(limit(0), google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(limit(1), kOk);
  const auto bytes = [&](std::int32_t number, pb_size_t n) { return r->Write(number, tpp_firmware_v1_SettingValue_bytes_value_tag, [n](auto& v) { v.bytes_value.size = n; }); };
  EXPECT_EQ(bytes(setting::label, 13), google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(bytes(setting::label, 12), kOk);
  EXPECT_EQ(bytes(setting::pairing_code, 3), google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(bytes(setting::pairing_code, 4), kOk);
  EXPECT_EQ(r->Read(setting::pairing_code).status, google_rpc_Code_PERMISSION_DENIED);  // INPUT_ONLY: a secret
  EXPECT_EQ(r->app.settings.value(setting::pairing_code).size, 4);                      // the App has it
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);
  EXPECT_EQ(r->Read(tpp::fw::kSettingClaimHold).value.value.unsigned_value, 5000);  // the library's own setting
}

TEST(Dial, AChangeByTheAppItselfReachesTheLampWithNoLink) {
  auto r = New();
  r->host.Close();
  ASSERT_TRUE(r->RunUntil([&] { return r->runner.life() == tpp::fw::Life::LinkLost; }));
  const tpp::fw::SettingValue most{tpp::fw::SettingKind::Signed, 1000, 0, {}};
  ASSERT_TRUE(r->app.settings.write(setting::brightness, most).ok());
  EXPECT_EQ(sim::pwm_permille(kLamp), 995u);
}
