// analog_test.cpp: analog_read and pwm_write over the link: every answer, every refusal, and how a PWM output goes safe (a lost link, a restart, a crash, the held button).
#include "claim_rig.hpp"
#include "more_commands.hpp"

using namespace bench_test;

namespace {
constexpr int kOk = google_rpc_Code_OK;  ///< The command did its job.
/// A device whose free pin is a PWM output at 700 parts per thousand.
std::unique_ptr<Rig> Dimmed(tpp_firmware_v1_Level safe = tpp_firmware_v1_Level_LEVEL_LOW) {
  auto r = Open();
  EXPECT_EQ(Status(r->Do(SetupPwm(kFreePin, 0, safe))), kOk);
  EXPECT_EQ(Status(r->Do(Pwm(kFreePin, 700))), kOk);
  EXPECT_EQ(sim::pwm_permille(kFreePin), 700u);
  return r;
}
}  // namespace

TEST(Analog, ReadsMillivoltsOfAPinThatIsSetUp) {
  auto r = Open();
  EXPECT_EQ(Status(r->Do(Analog(kFreePin))), google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_EQ(Status(r->Do(SetupAnalog(kFreePin))), kOk);
  for (const std::uint32_t mv : {0u, 1u, 3100u, 65535u, 65536u}) {
    ASSERT_TRUE(sim::set_adc_mv(kFreePin, mv));
    const Response a = r->Do(Analog(kFreePin));
    EXPECT_EQ(Status(a), kOk);
    EXPECT_EQ(a.reply.analog_read.millivolts, mv > 65535u ? 65535 : static_cast<std::int32_t>(mv));
  }
  EXPECT_EQ(r->Do(Read(kFreePin)).reply.pin_read.status, google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_EQ(r->Do(Watch(kFreePin, true)).reply.pin_watch.status, google_rpc_Code_FAILED_PRECONDITION);
}

TEST(Analog, ForbiddenPinsAndPinsWithoutTheAbilityAreRefused) {
  auto r = Open();
  for (const std::int32_t pin : {kLedPin, 19, 43, 0}) {
    for (const Request& q : {SetupAnalog(pin), Analog(pin), SetupPwm(pin), Pwm(pin, 1)}) EXPECT_EQ(Status(r->Do(q)), google_rpc_Code_PERMISSION_DENIED) << pin;
  }
  for (const std::int32_t pin : {-1, 22, 49, 64}) EXPECT_EQ(Status(r->Do(SetupPwm(pin))), google_rpc_Code_OUT_OF_RANGE) << pin;
  EXPECT_EQ(Status(r->Do(SetupAnalog(21))), google_rpc_Code_INVALID_ARGUMENT);  // free, a PWM and no ADC
  EXPECT_STREQ(r->host.answer.value.reply.pin_setup.text, "the pin has no ADC");
  EXPECT_EQ(sim::adc_reads(), 0u);
  EXPECT_EQ(sim::pwm_count(), 0u);
}

TEST(Pwm, TakesTheDefaultOrAGivenFrequencyAndARatio) {
  auto r = Open();
  EXPECT_EQ(Status(r->Do(Pwm(kFreePin, 1))), google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_EQ(Status(r->Do(SetupPwm(kFreePin))), kOk);
  EXPECT_EQ(sim::pwm_hz(kFreePin), 1000u);
  EXPECT_EQ(Status(r->Do(SetupPwm(kFreePin, 40000))), kOk);
  EXPECT_EQ(sim::pwm_hz(kFreePin), 40000u);
  for (const std::int32_t hz : {-1, 1, 9, 40001, 40000000, INT32_MAX}) EXPECT_EQ(Status(r->Do(SetupPwm(kFreePin, hz))), google_rpc_Code_OUT_OF_RANGE) << hz;
  EXPECT_EQ(sim::pwm_hz(kFreePin), 40000u);
  for (const std::int32_t ratio : {-1, 1001, INT32_MAX, INT32_MIN}) EXPECT_EQ(Status(r->Do(Pwm(kFreePin, ratio))), google_rpc_Code_OUT_OF_RANGE) << ratio;
  EXPECT_EQ(sim::pwm_permille(kFreePin), 0u);
  for (const std::int32_t ratio : {1000, 0, 333}) {
    EXPECT_EQ(Status(r->Do(Pwm(kFreePin, ratio))), kOk);
    EXPECT_EQ(sim::pwm_permille(kFreePin), static_cast<std::uint32_t>(ratio));
  }
  r->RunFor(60000);
  EXPECT_EQ(sim::pwm_permille(kFreePin), 333u);  // it stays until the next write
  EXPECT_EQ(r->Do(Write(kFreePin, true)).reply.pin_write.status, google_rpc_Code_FAILED_PRECONDITION);
}

TEST(Pwm, WithNoChannelFreeSaysSoAndChangesNothing) {
  auto r = Open();
  for (const std::int32_t pin : {4, 5, 6, 7}) EXPECT_EQ(Status(r->Do(SetupPwm(pin))), kOk);
  (void)r->Do(Setup(8, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT));
  (void)r->Do(Write(8, true));
  EXPECT_EQ(Status(r->Do(SetupPwm(8))), google_rpc_Code_RESOURCE_EXHAUSTED);
  EXPECT_STREQ(r->host.answer.value.reply.pin_setup.text, "no PWM channel is free");
  EXPECT_EQ(sim::level(8), 1);
  EXPECT_EQ(r->Do(Write(8, false)).reply.pin_write.status, google_rpc_Code_OK);  // still an output
  (void)r->Do(Setup(5, tpp_firmware_v1_PinMode_PIN_MODE_INPUT));
  EXPECT_EQ(Status(r->Do(SetupPwm(8))), kOk);
}

TEST(Pwm, ALostLinkPutsItSafe) {
  for (const auto safe : {tpp_firmware_v1_Level_LEVEL_LOW, tpp_firmware_v1_Level_LEVEL_HIGH}) {
    auto r = Dimmed(safe);
    r->host.Close();
    const std::uint32_t home = safe == tpp_firmware_v1_Level_LEVEL_HIGH ? 1000u : 0u;
    EXPECT_TRUE(r->RunUntil([&] { return sim::pwm_permille(kFreePin) == home; }, 60000));
    EXPECT_TRUE(sim::pwm_active(kFreePin));
    ASSERT_TRUE(r->host.Reopen());
    ASSERT_TRUE(r->RunUntil([&] { return r->host.opened; }));
    EXPECT_EQ(Status(r->Do(Pwm(kFreePin, 10))), kOk);  // it is still set up
  }
}

TEST(Pwm, ASilentHostIsALostLinkToo) {
  auto r = Dimmed();
  for (int i = 0; i < 120000 && sim::pwm_permille(kFreePin) != 0; ++i) r->runner.run_due(++r->now);  // the host is not pumped: it says nothing
  EXPECT_EQ(sim::pwm_permille(kFreePin), 0u);
}

TEST(Pwm, ARestartByCommandAndTheHeldButtonPutItSafeFirst) {
  auto r = Dimmed();
  (void)r->Do(Restart(0));
  EXPECT_TRUE(r->RunUntil([&] { return sim::restart_requests() > r->restarts; }));
  EXPECT_EQ(sim::pwm_permille(kFreePin), 0u);
  sim::reset();
  Owned d;
  (void)d.rig.Do(Command(kClaimTag));
  (void)d.rig.Do(SetupPwm(kFreePin));
  (void)d.rig.Do(Pwm(kFreePin, 900));
  sim::set_input(kButtonPin, 0);
  EXPECT_TRUE(d.rig.RunUntil([&] { return sim::restart_requests() > d.rig.restarts; }, 10000));
  EXPECT_EQ(sim::pwm_permille(kFreePin), 0u);
}

TEST(Pwm, ACrashLeavesTheNoteThatMakesItSafe) {
  auto r = Dimmed(tpp_firmware_v1_Level_LEVEL_HIGH);
  sim::pads_survive(true);
  sim::crash();
  sim::warm_restart();
  EXPECT_EQ(sim::level(kFreePin), 0);
  Rig next;
  ASSERT_TRUE(next.Start());
  EXPECT_EQ(sim::action_at(0).pin, static_cast<std::uint32_t>(kFreePin));  // the first act of the new program
  EXPECT_EQ(sim::level(kFreePin), 1);
}
