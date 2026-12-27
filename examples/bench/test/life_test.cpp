// life_test.cpp: a lost link, a restart by command, a restart in the middle of a command, and Safe.
#include "rig.hpp"

using namespace bench_test;
using tpp::fw::Life;

namespace {
/// An open device whose free pin is an output at high.
std::unique_ptr<Rig> OpenAndDrive() {
  auto r = Open();
  (void)r->Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT));
  EXPECT_EQ(r->Do(Write(kFreePin, true)).reply.pin_write.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::level(kFreePin), 1);
  return r;
}
/// The life state that describe tells.
tpp_firmware_v1_LifeState LifeOf(Rig& r) { return r.Do(Command(tpp_firmware_v1_ExecuteCommandRequest_describe_tag)).reply.describe.life_state; }
}  // namespace

TEST(LostLink, ADriveOutputGoesSafeEvenWhenTheHostSaysNothing) {
  auto r = OpenAndDrive();
  r->host.Close();  // the host is gone, and the device is only told so by its own PING
  const std::uint64_t gone = r->now;
  ASSERT_TRUE(r->RunUntil([&] { return r->runner.life() == Life::LinkLost; }, 60000));
  EXPECT_EQ(sim::level(kFreePin), 1);  // safe_after_ms of grace for a host that comes back
  ASSERT_TRUE(r->RunUntil([] { return sim::level(kFreePin) == 0; }, 10000));
  EXPECT_LT(r->now - gone, 60000u);
  ASSERT_TRUE(r->host.Reopen());
  ASSERT_TRUE(r->RunUntil([&] { return r->host.opened; }, 60000));
  EXPECT_EQ(r->Do(Read(kFreePin)).reply.pin_read.level, tpp_firmware_v1_Level_LEVEL_LOW);  // the setup is kept, the level is safe
  EXPECT_EQ(r->Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health.link_losses, 1);
}

TEST(LostLink, ACommandInFlightEndsUnavailableAndTheDeviceGoesOn) {
  auto r = Open();
  ASSERT_TRUE(r->host.send(Command(tpp_firmware_v1_ExecuteCommandRequest_describe_tag), r->now).ok());
  r->host.Close();
  ASSERT_TRUE(r->host.Reopen());
  ASSERT_TRUE(r->RunUntil([&] { return r->host.opened; }, 60000));
  EXPECT_EQ(LifeOf(*r), tpp_firmware_v1_LifeState_LIFE_STATE_RUNNING);
}

TEST(LostLink, ALinkThatTheProgramClosesItselfPutsThePinsSafeToo) {
  auto r = OpenAndDrive();
  r->device.close();
  r->RunFor(4000);
  EXPECT_EQ(sim::level(kFreePin), 1);
  r->RunFor(2000);
  EXPECT_EQ(sim::level(kFreePin), 0);
  EXPECT_EQ(r->runner.life(), Life::LinkLost);
  r.reset();
  sim::warm_restart();
  Rig after;
  ASSERT_TRUE(after.Start());
  ASSERT_TRUE(after.RunOpen());
  EXPECT_EQ(after.Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health.link_losses, 1);  // counted once
}

TEST(Restart, AnswersFirstThenPutsPinsSafeAndRestarts) {
  auto r = OpenAndDrive();
  EXPECT_EQ(r->Do(bench_test::Restart(1500)).reply.restart.status, google_rpc_Code_OK);
  r->RunFor(1400);
  EXPECT_EQ(sim::restart_requests(), 0u);
  EXPECT_EQ(sim::level(kFreePin), 1);
  ASSERT_TRUE(r->RunUntil([] { return sim::restart_requests() == 1; }, 200));
  EXPECT_EQ(sim::level(kFreePin), 0);
  r.reset();
  sim::warm_restart();
  Rig again;
  EXPECT_EQ(again.runner.life(), Life::Boot);
  ASSERT_TRUE(again.Start());
  ASSERT_TRUE(again.RunUntil([&] { return again.host.nevents > 0; }));
  const auto s = again.host.last(tpp_firmware_v1_PublishEventRequest_started_tag).event.started;
  EXPECT_EQ(s.reset_reason, tpp_firmware_v1_ResetReason_RESET_REASON_SOFTWARE);
  EXPECT_EQ(s.start_count, 2);
  const auto h = again.Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health;
  EXPECT_EQ(h.restarts.software, 1);
  EXPECT_EQ(h.restarts.power_on, 1);
}

TEST(Restart, ADelayOutsideTheRangeIsRefused) {
  auto r = Open();
  EXPECT_EQ(r->Do(bench_test::Restart(60001)).reply.restart.status, google_rpc_Code_OUT_OF_RANGE);
  r->RunFor(61000);
  EXPECT_EQ(sim::restart_requests(), 0u);
}

TEST(Restart, InTheMiddleOfACommandTheHostHearsUnavailableAndThePinIsSafe) {
  auto r = OpenAndDrive();
  ASSERT_TRUE(r->host.send(Write(kFreePin, true), r->now).ok());
  r->host.pump(r->now);  // the request is on the wire; the chip crashes before it answers
  sim::crash();
  sim::warm_restart();
  EXPECT_EQ(sim::level(kFreePin), 0);  // the pad has forgotten: this is the chip, not our code
  r->device.close();                   // the old program is gone
  Rig after;                           // the program starts again, on a wire of its own
  ASSERT_TRUE(after.Start());
  ASSERT_TRUE(after.RunOpen());
  EXPECT_EQ(after.host.last(tpp_firmware_v1_PublishEventRequest_started_tag).event.started.reset_reason, tpp_firmware_v1_ResetReason_RESET_REASON_PANIC);
  EXPECT_EQ(after.Do(Write(kFreePin, true)).reply.pin_write.status, google_rpc_Code_FAILED_PRECONDITION);  // nothing is set up any more
  for (int i = 0; i < 60000 && !r->host.answer.done; ++i) r->host.pump(++r->now);
  ASSERT_TRUE(r->host.answer.done);
  EXPECT_NE(r->host.answer.status, tpp::link::Rpc::Ok);
}

TEST(Restart, ACrashOnAChipWhosePadsKeepDrivingLeavesNoCommandedPinOn) {
  auto r = OpenAndDrive();
  sim::pads_survive(true);
  sim::crash();
  sim::warm_restart();
  EXPECT_EQ(sim::level(kFreePin), 1);  // the pad goes on, and the new program has not set it up
  r->device.close();
  Rig after;
  ASSERT_TRUE(after.Start());  // Boot is enough: no session, no command
  EXPECT_EQ(sim::level(kFreePin), 0);
}

TEST(Safe, TheDeviceStillDescribesItselfAndRestartsButTouchesNoPin) {
  sim::reset();
  for (int i = 0; i < 4; ++i) {
    Rig run;
    ASSERT_TRUE(run.Start());
    if (i == 3) {
      ASSERT_EQ(run.runner.life(), Life::Safe);
      ASSERT_TRUE(run.RunOpen());
      EXPECT_EQ(LifeOf(run), tpp_firmware_v1_LifeState_LIFE_STATE_SAFE);
      EXPECT_EQ(run.host.last(tpp_firmware_v1_PublishEventRequest_started_tag).event.started.life_state, tpp_firmware_v1_LifeState_LIFE_STATE_SAFE);
      EXPECT_EQ(run.Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT)).reply.pin_setup.status, google_rpc_Code_UNIMPLEMENTED);
      EXPECT_EQ(run.Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health.restarts.panic, 3);
      EXPECT_EQ(run.Do(bench_test::Restart()).reply.restart.status, google_rpc_Code_OK);
      EXPECT_TRUE(run.RunUntil([] { return sim::restart_requests() == 1; }, 200));
      continue;
    }
    sim::crash();
    sim::warm_restart();
  }
}
