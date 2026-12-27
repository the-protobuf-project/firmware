// owner_state_test.cpp: the standard service on a device whose owner record cannot be read at the start, or was written by a newer firmware.
#include "settings_rig.hpp"

using namespace bench_test;
using tpp::fw::Life;

namespace {
/// The lines of the log with this text.
int Lines(Kept& k, const char* text) {
  int lines = 0;
  std::uint32_t last = 0;
  for (const auto* e = k.rig().app.device.log.after(last); e != nullptr; e = k.rig().app.device.log.after(last)) {
    last = e->sequence;
    lines += std::strcmp(e->text, text) == 0 ? 1 : 0;
  }
  return lines;
}
/// An owned device with a label and a secret, off.
void Leave() {
  auto k = OpenKept();
  EXPECT_EQ(k->write(kLabel, Bytes("my home")), google_rpc_Code_OK);
  EXPECT_EQ(k->write(kPin, Bytes("s3cret")), google_rpc_Code_OK);
  k.reset();
  sim::power_loss();
}
}  // namespace

TEST(OwnerState, AnOwnerThatIsReadLateGetsTheDeviceWithItsSettings) {
  Leave();
  sim::store_fail_call(0, false);
  Kept k(tpp::fw::Reach::Cable, false);
  EXPECT_EQ(k.rig().runner.life(), Life::Unclaimed);
  EXPECT_EQ(k.device.Status(ReadSetting(kLabel)), 9);
  EXPECT_EQ(k.settings.value(kPin).size, 0);
  k.rig().RunFor(5100);
  EXPECT_EQ(k.rig().runner.life(), Life::Running);
  EXPECT_EQ(k.read(kLabel).value.value.bytes_value.size, 7);
  EXPECT_EQ(k.settings.value(kPin).size, 6);
  EXPECT_LE(Lines(k, "store failures"), 1);
}

TEST(OwnerState, AnOwnerOfANewerFirmwareMayAskWhyAndNobodyMayChangeAnything) {
  Leave();
  std::byte raw[7]{std::byte{2}, std::byte{1}, std::byte{1}};
  const std::uint32_t crc = tpp::fw::Crc32({raw, 3});
  for (int i = 0; i < 4; ++i) raw[3 + i] = static_cast<std::byte>((crc >> (8 * i)) & 0xFFu);
  ASSERT_EQ(tpp_hw_store_put(tpp::fw::kKeyOwner, raw, sizeof raw), TPP_LINK_OK);
  const std::uint32_t steps = sim::store_steps();
  Kept k(tpp::fw::Reach::Cable, false);
  const auto a = k.rig().Do(Command(kClaimTag)).reply.claim;
  EXPECT_EQ(a.status, google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_STREQ(a.text, "owner of newer firmware");
  EXPECT_EQ(k.rig().Do(Command(kDescribeTag)).reply.describe.life_state, tpp_firmware_v1_LifeState_LIFE_STATE_UNCLAIMED);
  EXPECT_EQ(k.rig().Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health.store_failures, 0);
  EXPECT_EQ(k.device.Status(Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag)), 0);
  EXPECT_EQ(k.device.Status(Command(tpp_firmware_v1_ExecuteCommandRequest_log_read_tag)), 0);
  Request batch = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  batch.command.batch.steps_count = 1;
  batch.command.batch.steps[0].which_command = tpp_firmware_v1_BatchStep_setting_write_tag;
  for (const Request& q : {ListSettings(0), ReadSetting(kLabel), WriteSetting(kLabel, Bytes("mine")), Command(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag), Restart(), batch,
                           Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT), Write(kFreePin, true)}) {
    EXPECT_EQ(k.device.Status(q), 9) << q.which_command;
  }
  k.rig().RunFor(5000);
  EXPECT_EQ(Lines(k, "owner of newer firmware"), 1);
  EXPECT_EQ(k.settings.value(kPin).size, 0);  // not for the application either
  EXPECT_EQ(sim::store_steps(), steps);
  sim::set_input(kButtonPin, 0);
  EXPECT_TRUE(k.rig().RunUntil([] { return sim::restart_requests() > 0; }, 5200));
  sim::set_input(kButtonPin, 1);
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeyOwner) || sim::store_has(tpp::fw::kKeySettings));
}
