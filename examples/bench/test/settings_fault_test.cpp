// settings_fault_test.cpp: a store that fails, over a link: a bounded number of events and log lines, and a change that is told all the same; a record of a newer
// firmware; and the factory reset by the held button.
#include "settings_rig.hpp"

using namespace bench_test;

namespace {
constexpr pb_size_t kFault = tpp_firmware_v1_PublishEventRequest_fault_tag;              ///< The fault event.
constexpr pb_size_t kChange = tpp_firmware_v1_PublishEventRequest_setting_changed_tag;  ///< The event of a changed setting.

/// What a time without commands brought.
struct Seen {
  int faults = 0;   ///< Fault events.
  int changes = 0;  ///< Changed settings.
};
/// Runs for ms and counts the events, more than the host's list holds.
Seen Watch(Kept& k, std::uint32_t ms) {
  Seen seen;
  for (std::uint32_t i = 0; i < ms; ++i) {
    k.rig().host.nevents = 0;
    k.rig().RunFor(1);
    seen.faults += k.rig().host.count(kFault);
    seen.changes += k.rig().host.count(kChange);
  }
  return seen;
}
/// The lines in the log about the store.
int Lines(Kept& k) {
  int lines = 0;
  std::uint32_t last = 0;
  for (const auto* e = k.rig().app.device.log.after(last); e != nullptr; e = k.rig().app.device.log.after(last)) {
    last = e->sequence;
    lines += std::strcmp(e->text, "store failures") == 0 ? 1 : 0;
  }
  return lines;
}
}  // namespace

TEST(SettingFault, AStoreThatDiesWhileAChangeWaitsIsToldAFewTimesAndTheChangeGetsOut) {
  auto k = OpenKept();
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  q.command.batch.steps_count = 2;
  for (int i = 0; i < 2; ++i) q.command.batch.steps[i].which_command = tpp_firmware_v1_BatchStep_setting_write_tag;
  q.command.batch.steps[0].command.setting_write = WriteSetting(kInterval, Signed(60)).command.setting_write;
  q.command.batch.steps[1].command.setting_write = WriteSetting(kBeep, Flag(true)).command.setting_write;
  k->settings.on_change([](std::int32_t) { sim::store_refuse(TPP_LINK_E_IO); });  // the flash dies when the first value is in it
  k->rig().host.nevents = 0;
  const auto batch = k->rig().Do(q).reply.batch;
  ASSERT_EQ(batch.results[0].reply.setting_write.status, google_rpc_Code_OK);
  ASSERT_EQ(batch.results[1].reply.setting_write.status, google_rpc_Code_INTERNAL);
  k->rig().RunFor(200);
  EXPECT_EQ(k->rig().host.count(kChange), 1);
  EXPECT_EQ(k->rig().host.last(kChange).event.setting_changed.value.value.signed_value, 60);  // what the flash has
  EXPECT_EQ(k->rig().host.count(kFault), 1);
  const Seen later = Watch(*k, 200'000);
  EXPECT_LE(later.faults, 1);
  EXPECT_EQ(later.changes, 0);
  EXPECT_LE(k->device.store.failures(), 4u);
  EXPECT_LE(Lines(*k), 2);
}

TEST(SettingFault, AHostThatKeepsAskingADeadStoreDoesNotFillTheLog) {
  auto k = OpenKept();
  ASSERT_EQ(k->write(kInterval, Signed(60)), google_rpc_Code_OK);
  sim::store_refuse(TPP_LINK_E_IO);
  EXPECT_EQ(k->write(kInterval, Signed(61)), google_rpc_Code_INTERNAL);
  for (int i = 0; i < 200; ++i) {
    const auto got = k->read(kInterval);
    EXPECT_EQ(got.status, google_rpc_Code_INTERNAL);
    EXPECT_EQ(got.value.value.signed_value, 60);  // the value that was known
  }
  k->rig().RunFor(100);
  EXPECT_GE(k->device.store.failures(), 200u);
  EXPECT_EQ(Lines(*k), 1);
  EXPECT_EQ(Watch(*k, 61'000).faults, 1);  // the rest, together
  EXPECT_EQ(Lines(*k), 2);
}

TEST(SettingFault, ADamagedHoldTimeIsToldOnceAndItsChangeGetsOut) {
  auto k = OpenKept();
  k->settings.on_change([](std::int32_t) { sim::store_damage(tpp::fw::kKeyClaimHold, 2); });
  k->rig().host.nevents = 0;
  ASSERT_EQ(k->write(kHold, Unsigned(2000)), google_rpc_Code_OK);
  k->rig().RunFor(200);
  EXPECT_EQ(k->rig().host.count(kChange), 1);
  k.reset();
  sim::warm_restart();
  k = std::make_unique<Kept>(tpp::fw::Reach::Cable, false);
  for (int i = 0; i < 20; ++i) EXPECT_EQ(k->read(kHold).status, google_rpc_Code_DATA_LOSS);
  EXPECT_EQ(k->device.store.failures(), 1u);
  EXPECT_LE(Watch(*k, 200'000).faults, 1);
}

TEST(SettingFault, HoldingTheButtonIsAFactoryReset) {
  auto k = OpenKept();
  ASSERT_EQ(k->write(kPin, Bytes("s3cret")), google_rpc_Code_OK);
  for (int i = 0; i < 15; ++i) ASSERT_EQ(k->write(kInterval, Signed(100 + i)), google_rpc_Code_OK);
  ASSERT_EQ(k->write(kHold, Unsigned(1000)), google_rpc_Code_RESOURCE_EXHAUSTED);  // no write is left, and yet:
  sim::set_input(kButtonPin, 0);
  EXPECT_TRUE(k->rig().RunUntil([] { return !sim::store_has(tpp::fw::kKeyOwner); }, 6000));
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeySettings));
  sim::set_input(kButtonPin, 1);
  k.reset();
  sim::warm_restart();
  k = std::make_unique<Kept>();  // the next owner
  EXPECT_EQ(k->settings.value(kPin).size, 0);
  EXPECT_EQ(k->read(kInterval).value.value.signed_value, 30);
}
