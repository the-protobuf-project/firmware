// settings_owner_test.cpp: whose settings a device uses, over a link: a device that lost its owner, one whose store failed at the start, and a claim that is not kept.
#include "settings_rig.hpp"

using namespace bench_test;
using tpp::fw::Life;

namespace {
/// Starts the device again on the same flash; the claim is not sent.
void Again(std::unique_ptr<Kept>& k) {
  k.reset();
  sim::power_loss();
  sim::set_input(kButtonPin, 1);
  k = std::make_unique<Kept>(tpp::fw::Reach::Cable, false);
}
/// Sends the claim.
tpp_firmware_v1_ClaimReply Claim(Kept& k) { return k.rig().Do(Command(kClaimTag)).reply.claim; }
}  // namespace

TEST(SettingOwner, ADamagedOwnerFlagGivesTheNextOwnerACleanDevice) {
  auto k = OpenKept();
  ASSERT_EQ(k->write(kPin, Bytes("s3cret")), google_rpc_Code_OK);
  ASSERT_EQ(k->write(kLabel, Bytes("my home")), google_rpc_Code_OK);
  ASSERT_EQ(k->write(kHold, Unsigned(1000)), google_rpc_Code_OK);
  ASSERT_TRUE(sim::store_damage(tpp::fw::kKeyOwner, 2));
  int calls = 0;
  Again(k);
  k->settings.allow_by([](void* n, const tpp::fw::NextSettings&) { return ++*static_cast<int*>(n) > 0; }, &calls);
  k->rig().RunFor(1000);
  EXPECT_EQ(k->rig().runner.life(), Life::Unclaimed);
  EXPECT_EQ(calls, 0);  // nothing read the old values
  EXPECT_EQ(k->settings.value(kPin).size, 0);
  EXPECT_EQ(Claim(*k).status, google_rpc_Code_OK);
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeySettings) || sim::store_has(tpp::fw::kKeyClaimHold));
  EXPECT_EQ(k->settings.value(kPin).size, 0);
  EXPECT_EQ(k->read(kLabel).value.value.bytes_value.size, 0);
  EXPECT_EQ(k->read(kHold).value.value.unsigned_value, 5000u);
  Again(k);
  EXPECT_EQ(k->rig().runner.life(), Life::Running);
  EXPECT_EQ(k->settings.value(kPin).size, 0);
}

TEST(SettingOwner, AStoreThatFailsOnlyAtTheStartDoesNotGiveTheDeviceAway) {
  auto k = OpenKept();
  ASSERT_EQ(k->write(kLabel, Bytes("my home")), google_rpc_Code_OK);
  k.reset();
  sim::power_loss();
  sim::set_input(kButtonPin, 1);
  sim::store_refuse(TPP_LINK_E_IO);
  k = std::make_unique<Kept>(tpp::fw::Reach::Cable, false);
  sim::store_refuse(0);
  ASSERT_EQ(k->rig().runner.life(), Life::Unclaimed);
  EXPECT_EQ(Claim(*k).status, google_rpc_Code_ALREADY_EXISTS);
  k->rig().RunFor(5);
  EXPECT_EQ(k->rig().runner.life(), Life::Running);  // it goes on as the owner's device
  EXPECT_EQ(k->read(kLabel).value.value.bytes_value.size, 7);
}

TEST(SettingOwner, NothingIsKeptUntilTheClaimIs) {
  auto k = OpenKept(tpp::fw::Reach::Cable, false);
  sim::store_refuse(TPP_LINK_E_IO);
  const auto a = Claim(*k);
  sim::store_refuse(0);
  EXPECT_EQ(a.status, google_rpc_Code_OK);
  EXPECT_STREQ(a.text, "not kept: store failed");
  EXPECT_EQ(k->write(kPin, Bytes("s3cret")), google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_STREQ(k->rig().host.answer.value.reply.setting_write.text, "the claim is not kept");
  EXPECT_EQ(k->write(kHold, Unsigned(1000)), google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_EQ(k->reset(), google_rpc_Code_FAILED_PRECONDITION);
  Again(k);
  EXPECT_EQ(k->rig().runner.life(), Life::Unclaimed);
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeySettings));
  EXPECT_EQ(Claim(*k).status, google_rpc_Code_OK);
  EXPECT_EQ(k->write(kPin, Bytes("s3cret")), google_rpc_Code_OK);
}

TEST(SettingOwner, AClaimThatCannotEraseTheOldSettingsIsRefused) {
  auto k = OpenKept();
  ASSERT_EQ(k->write(kPin, Bytes("s3cret")), google_rpc_Code_OK);
  ASSERT_TRUE(k->device.store.erase(tpp::fw::kKeyOwner).ok());
  Again(k);
  sim::store_fail_call(1, false);  // the erase
  const auto a = Claim(*k);
  EXPECT_EQ(a.status, google_rpc_Code_INTERNAL);
  EXPECT_STREQ(a.text, "old settings not erased");
  k->rig().RunFor(5);
  EXPECT_EQ(k->rig().runner.life(), Life::Unclaimed);
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeyOwner));
  EXPECT_EQ(Claim(*k).status, google_rpc_Code_OK);
  EXPECT_EQ(k->settings.value(kPin).size, 0);
}
