// claim_test.cpp: the command claim in the standard service: what an Unclaimed device refuses, the claim over a radio, a device without the claim, and the held button.
#include "claim_rig.hpp"

using namespace bench_test;
using tpp::fw::Life;

TEST(ClaimCommand, AnUnclaimedDeviceTakesNothingElse) {
  sim::reset();
  Owned d;
  EXPECT_EQ(d.rig.runner.life(), Life::Unclaimed);
  Request batch = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  batch.command.batch.steps_count = 1;
  batch.command.batch.steps[0].which_command = tpp_firmware_v1_BatchStep_restart_tag;
  const Request others[] = {Command(kDescribeTag), Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag), Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT),
                            Write(kFreePin, true), Restart(), Command(tpp_firmware_v1_ExecuteCommandRequest_log_read_tag), batch, Command(0)};
  for (const Request& q : others) EXPECT_EQ(d.Status(q), 9) << q.which_command;  // FAILED_PRECONDITION
  d.rig.RunFor(500);
  EXPECT_EQ(sim::restart_requests(), 0u);
  EXPECT_EQ(sim::mode(kFreePin), sim::kUnset);
  EXPECT_EQ(d.rig.runner.life(), Life::Unclaimed);
}

TEST(ClaimCommand, TheFirstClaimOpensTheDeviceAndTheSecondIsRefused) {
  sim::reset();
  Owned d;
  const Response first = d.rig.Do(Command(kClaimTag));
  EXPECT_EQ(first.which_reply, tpp_firmware_v1_ExecuteCommandResponse_claim_tag);
  EXPECT_EQ(first.reply.claim.status, google_rpc_Code_OK);
  EXPECT_TRUE(sim::store_has(tpp::fw::kKeyOwner));
  EXPECT_EQ(d.rig.Do(Command(kDescribeTag)).reply.describe.life_state, tpp_firmware_v1_LifeState_LIFE_STATE_RUNNING);
  EXPECT_TRUE(d.rig.Do(Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag)).reply.supported.commands.claim);
  const Response again = d.rig.Do(Command(kClaimTag));
  EXPECT_EQ(again.reply.claim.status, google_rpc_Code_ALREADY_EXISTS);
  EXPECT_STREQ(again.reply.claim.text, "already claimed");
}

TEST(ClaimCommand, IsTheOneChangeThatARadioMayAskFor) {
  sim::reset();
  Owned d(tpp::fw::Reach::Radio);
  EXPECT_EQ(d.Status(Restart()), 9);
  EXPECT_EQ(d.rig.Do(Command(kClaimTag)).reply.claim.status, google_rpc_Code_OK);
  EXPECT_EQ(d.rig.runner.life(), Life::Running);
  EXPECT_EQ(d.Status(Restart()), 7);  // PERMISSION_DENIED, as for every radio
}

TEST(ClaimCommand, WithoutTheClaimIsNotSupportedHere) {
  auto r = Open();
  EXPECT_FALSE(r->Do(Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag)).reply.supported.commands.claim);
  const Response got = r->Do(Command(kClaimTag));
  EXPECT_EQ(got.which_reply, tpp_firmware_v1_ExecuteCommandResponse_claim_tag);
  EXPECT_EQ(got.reply.claim.status, google_rpc_Code_UNIMPLEMENTED);
}

TEST(ClaimCommand, TheHeldButtonPutsACommandedPinSafeBeforeTheRestart) {
  sim::reset();
  Owned d;
  EXPECT_EQ(d.rig.Do(Command(kClaimTag)).reply.claim.status, google_rpc_Code_OK);
  d.rig.Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT, tpp_firmware_v1_Level_LEVEL_LOW));
  d.rig.Do(Write(kFreePin, true));
  EXPECT_EQ(sim::level(static_cast<std::uint32_t>(kFreePin)), 1);
  EXPECT_TRUE(sim::set_input(kButtonPin, 0));
  EXPECT_TRUE(d.rig.RunUntil([] { return sim::restart_requests() > 0; }, 6000));
  EXPECT_EQ(sim::level(static_cast<std::uint32_t>(kFreePin)), 0);
  EXPECT_FALSE(sim::store_has(tpp::fw::kKeyOwner));
}
