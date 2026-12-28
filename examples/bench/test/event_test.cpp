// event_test.cpp: the events that the device sends by itself: started once, a fault of a part, and posts that were dropped.
#include "rig.hpp"

using namespace bench_test;

namespace {
constexpr pb_size_t kStarted = tpp_firmware_v1_PublishEventRequest_started_tag;  ///< The event "started".
constexpr pb_size_t kFault = tpp_firmware_v1_PublishEventRequest_fault_tag;      ///< The event "fault".
}  // namespace

TEST(Events, StartedComesOnceForEachStartAndNotForEachSession) {
  auto r = Open();
  const auto s = r->host.last(kStarted).event.started;
  EXPECT_EQ(s.reset_reason, tpp_firmware_v1_ResetReason_RESET_REASON_POWER_ON);
  EXPECT_EQ(s.life_state, tpp_firmware_v1_LifeState_LIFE_STATE_RUNNING);
  EXPECT_STREQ(s.firmware_version, "dev");
  EXPECT_EQ(s.start_count, 1);
  ASSERT_TRUE(r->host.Reopen());
  ASSERT_TRUE(r->RunUntil([&] { return r->host.opened; }, 60000));
  r->RunFor(1000);
  EXPECT_EQ(r->host.count(kStarted), 1);
}

TEST(Events, AnEventThatWaitsWakesTheDeviceWhenTheSessionOpens) {
  sim::reset();
  Rig r;
  ASSERT_TRUE(r.Start(tpp::fw::Reach::Cable));
  std::uint64_t next = 0;
  for (int i = 0; i < 5000 && r.runner.life() != tpp::fw::Life::Running; ++i, ++r.now) {
    next = r.runner.run_due(r.now);
    if (r.runner.life() != tpp::fw::Life::Running) r.host.pump(r.now);
  }
  ASSERT_EQ(r.runner.life(), tpp::fw::Life::Running);
  EXPECT_LT(next, r.now);  // "started" waits: a device that sleeps until next must not wait for the host to speak
}

TEST(Events, AFaultyPartIsToldOnceAndAgainAfterItWorked) {
  auto r = Open();
  sim::warm_restart();  // the pins forget their setup under the running program: the next write fails
  (void)r->app.parts.led.set(true);
  ASSERT_TRUE(r->RunUntil([&] { return r->host.count(kFault) == 1; }, 200));
  const auto f = r->host.last(kFault).event.fault;
  EXPECT_EQ(f.kind, tpp_firmware_v1_FaultKind_FAULT_KIND_PART);
  EXPECT_STREQ(f.part, "led");
  r->RunFor(500);
  EXPECT_EQ(r->host.count(kFault), 1);
  (void)r->app.parts.led.start();
  r->RunFor(10);
  sim::warm_restart();
  (void)r->app.parts.led.set(true);
  EXPECT_TRUE(r->RunUntil([&] { return r->host.count(kFault) == 2; }, 200));
}

TEST(Events, DroppedPostsAreAnOverload) {
  auto r = Open();
  for (std::uint32_t i = 0; i < tpp::fw::Runner::kPostSlots + 1; ++i) (void)r->runner.post(tpp::fw::Record{1, 0});
  ASSERT_TRUE(r->RunUntil([&] { return r->host.count(kFault) == 1; }, 200));
  EXPECT_EQ(r->host.last(kFault).event.fault.kind, tpp_firmware_v1_FaultKind_FAULT_KIND_OVERLOAD);
}

TEST(Events, OneThatHappensWithNoSessionIsSentInTheNext) {
  auto r = Open();
  (void)r->Do(Setup(5, tpp_firmware_v1_PinMode_PIN_MODE_INPUT));
  (void)r->Do(Watch(5, true));
  r->host.Close();
  ASSERT_TRUE(r->RunUntil([&] { return r->runner.life() == tpp::fw::Life::LinkLost; }, 60000));
  sim::set_input(5, 1);
  r->RunFor(100);
  ASSERT_TRUE(r->host.Reopen());
  constexpr pb_size_t kChanged = tpp_firmware_v1_PublishEventRequest_pin_changed_tag;
  ASSERT_TRUE(r->RunUntil([&] { return r->host.count(kChanged) == 1; }, 60000));  // the watch outlives the session
  EXPECT_EQ(r->host.last(kChanged).event.pin_changed.level, tpp_firmware_v1_Level_LEVEL_HIGH);
}
