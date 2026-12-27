// batch_test.cpp: a batch runs every step in order, answers each with the member of its number, and refuses what is no batch.
#include "rig.hpp"

using namespace bench_test;

namespace {
/// A batch of the given commands; each must be one that a step can hold.
Request Batch(std::initializer_list<Request> commands) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  for (const Request& c : commands) {
    tpp_firmware_v1_BatchStep& step = q.command.batch.steps[q.command.batch.steps_count++];
    step.which_command = c.which_command;
    switch (c.which_command) {
      case tpp_firmware_v1_ExecuteCommandRequest_pin_setup_tag: step.command.pin_setup = c.command.pin_setup; break;
      case tpp_firmware_v1_ExecuteCommandRequest_pin_write_tag: step.command.pin_write = c.command.pin_write; break;
      case tpp_firmware_v1_ExecuteCommandRequest_pin_read_tag: step.command.pin_read = c.command.pin_read; break;
      case tpp_firmware_v1_ExecuteCommandRequest_restart_tag: step.command.restart = c.command.restart; break;
      default: break;
    }
  }
  return q;
}
}  // namespace

TEST(Batch, RunsEveryStepInOrderAlsoAfterOneThatFailed) {
  auto r = Open();
  const Response& a = r->Do(Batch({Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT), Write(kLedPin, true), Write(kFreePin, true), Read(kFreePin)}));
  ASSERT_EQ(a.which_reply, tpp_firmware_v1_ExecuteCommandResponse_batch_tag);
  const auto& b = a.reply.batch;
  EXPECT_EQ(b.status, google_rpc_Code_OK);
  ASSERT_EQ(b.results_count, 4);
  EXPECT_EQ(b.results[0].which_reply, tpp_firmware_v1_BatchResult_pin_setup_tag);
  EXPECT_EQ(b.results[0].reply.pin_setup.status, google_rpc_Code_OK);
  EXPECT_EQ(b.results[1].reply.pin_write.status, google_rpc_Code_PERMISSION_DENIED);
  EXPECT_EQ(b.results[2].reply.pin_write.status, google_rpc_Code_OK);
  EXPECT_EQ(b.results[3].which_reply, tpp_firmware_v1_BatchResult_pin_read_tag);
  EXPECT_EQ(b.results[3].reply.pin_read.level, tpp_firmware_v1_Level_LEVEL_HIGH);
}

TEST(Batch, AnEmptyOneIsRefusedAndAStepThatIsNoCommandIsUnknown) {
  auto r = Open();
  EXPECT_EQ(r->Do(Batch({})).reply.batch.status, google_rpc_Code_INVALID_ARGUMENT);
  // batch (17, 138 1) of 4 bytes: a step with member 13 (health, which is no step), empty.
  ASSERT_TRUE(r->host.send_raw({7, {0x8A, 0x01, 0x04, 0x0A, 0x02, 0x6A, 0x00}}, r->now).ok());
  ASSERT_TRUE(r->RunUntil([&] { return r->host.answer.done; }));
  const auto& b = r->host.answer.value.reply.batch;
  ASSERT_EQ(b.results_count, 1);
  EXPECT_EQ(b.results[0].which_reply, tpp_firmware_v1_BatchResult_unknown_tag);
  EXPECT_EQ(b.results[0].reply.unknown.status, google_rpc_Code_UNIMPLEMENTED);
}

TEST(Batch, ARestartInItComesAfterTheAnswer) {
  auto r = Open();
  const Response& a = r->Do(Batch({Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT), Restart()}));
  EXPECT_EQ(a.reply.batch.results[1].reply.restart.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::restart_requests(), 0u);
  EXPECT_TRUE(r->RunUntil([] { return sim::restart_requests() == 1; }, 200));
}
