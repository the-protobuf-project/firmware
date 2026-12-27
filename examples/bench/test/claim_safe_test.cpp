// claim_safe_test.cpp: the claim in Safe: a device with no owner answers only the claim, there too, and stays in Safe; and the failures of the store in the health reply.
#include "claim_rig.hpp"

using namespace bench_test;
using tpp::fw::Life;

TEST(ClaimInSafe, OnlyTheClaimIsAnsweredUntilThereIsAnOwner) {
  sim::reset();
  for (int i = 0; i < 3; ++i) {
    { Owned run; }
    sim::crash();
    sim::warm_restart();
  }
  Owned d;
  ASSERT_EQ(d.rig.runner.life(), Life::Safe);
  const Request others[] = {Command(kDescribeTag), Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag), Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag),
                            Command(tpp_firmware_v1_ExecuteCommandRequest_log_read_tag), Restart(), Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT)};
  for (const Request& q : others) EXPECT_EQ(d.Status(q), 9) << q.which_command;  // FAILED_PRECONDITION
  d.rig.RunFor(500);
  EXPECT_EQ(sim::restart_requests(), 0u);
  EXPECT_EQ(d.rig.Do(Command(kClaimTag)).reply.claim.status, google_rpc_Code_OK);
  EXPECT_TRUE(sim::store_has(tpp::fw::kKeyOwner));
  EXPECT_EQ(d.rig.runner.life(), Life::Safe);
  EXPECT_EQ(d.rig.Do(Command(kDescribeTag)).reply.describe.life_state, tpp_firmware_v1_LifeState_LIFE_STATE_SAFE);
  EXPECT_TRUE(d.rig.Do(Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag)).reply.supported.commands.claim);
  EXPECT_EQ(d.rig.Do(Command(kClaimTag)).reply.claim.status, google_rpc_Code_ALREADY_EXISTS);
  EXPECT_EQ(d.rig.Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT)).reply.pin_setup.status, google_rpc_Code_UNIMPLEMENTED);
}

TEST(ClaimHealth, TellsWhatTheStoreCounted) {
  sim::reset();
  sim::store_refuse(TPP_LINK_E_IO);
  Owned d;
  EXPECT_STREQ(d.rig.Do(Command(kClaimTag)).reply.claim.text, "not kept: store failed");
  const auto h = d.rig.Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health;
  EXPECT_GT(d.store.failures(), 0u);
  EXPECT_EQ(h.store_failures, static_cast<std::int32_t>(d.store.failures()));
}
