// blink_test.cpp: Blink on the computer: a C++ device and a C++ host on Link's memory wire, a simulated board, and proof that nothing runs while nothing happens.
#include <atomic>
#include <chrono>
#include <cstring>
#include <thread>

#include "check.hpp"
#include "rig.hpp"

using tpp::fw::sim::level;
using tpp::fw::sim::write_at;
using tpp::fw::sim::write_count;
using tpp::link::Rpc;
using tpp_fw_test::Rig;

namespace {
/// The event counters of the device's link.
tpp_link_counters CountersOf(const tpp::link::Connection& c) {
  tpp_link_counters k{};
  k.struct_size = sizeof k;
  (void)c->counters(k);
  return k;
}
}  // namespace

// (1) boot: the LED pin is an output at its safe level before the first message; a pin outside the wiring is refused.
TEST(Blink, BootPutsPinAtSafeLevelBeforeFirstMessage) {
  Rig<App> r;
  ASSERT_TRUE(r.Start());
  EXPECT_TRUE(tpp::fw::sim::is_output(blink::v1::kLedPin));
  EXPECT_EQ(level(blink::v1::kLedPin), 0);
  EXPECT_EQ(write_count(), 1u);
  EXPECT_TRUE(write_at(0).setup);
  EXPECT_EQ(write_at(0).pin, blink::v1::kLedPin);
  EXPECT_EQ(CountersOf(r.device).packets_out, 0u);  // nothing has been sent yet
  EXPECT_EQ(CountersOf(r.device).packets_in, 0u);
  EXPECT_NE(tpp_hw_pin_setup(blink::v1::kLedPin + 1, TPP_HW_PIN_OUTPUT, 0), 0);  // not in the wiring
  EXPECT_NE(tpp_hw_pin_write(blink::v1::kLedPin + 1, 1), 0);
  EXPECT_EQ(tpp::fw::sim::refusals(), 2u);
  EXPECT_EQ(write_count(), 1u);
}

// (2) the host switches the LED on: the pin goes high, the reply says on, GetLed agrees; then off.
TEST(Blink, HostSwitchesTheLedAndReadsItBack) {
  Rig<App> r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
  ASSERT_TRUE(r.RunUntil([&] { return r.host.answer.done; }));
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_TRUE(r.host.answer.on);
  EXPECT_STREQ(r.host.answer.name, "led");
  EXPECT_EQ(level(blink::v1::kLedPin), 1);
  EXPECT_EQ(write_count(), 2u);
  EXPECT_FALSE(write_at(1).setup);
  EXPECT_EQ(write_at(1).level, 1);
  ASSERT_TRUE(r.host.get_led(r.now).ok());
  ASSERT_TRUE(r.RunUntil([&] { return r.host.answer.done; }));
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_TRUE(r.host.answer.on);
  ASSERT_TRUE(r.host.switch_led(false, r.now).ok());
  ASSERT_TRUE(r.RunUntil([&] { return r.host.answer.done; }));
  EXPECT_FALSE(r.host.answer.on);
  EXPECT_EQ(level(blink::v1::kLedPin), 0);
}

// (3) after the reply, nothing is due: run_due says UINT64_MAX for a simulated hour, and no message, handler run or pin write happens.
TEST(Blink, NothingRunsWhileNothingHappens) {
  Rig<App> r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
  ASSERT_TRUE(r.RunUntil([&] { return r.host.answer.done; }));
  ASSERT_TRUE(r.RunIdle());
  const tpp_link_counters before = CountersOf(r.device);
  const std::size_t writes = write_count();
  for (int second = 0; second < 3600; ++second) {
    r.now += 1000;
    EXPECT_EQ(r.runner.run_due(r.now), UINT64_MAX);
    EXPECT_EQ(r.host.pump(r.now), UINT64_MAX);
  }
  const tpp_link_counters after = CountersOf(r.device);
  EXPECT_EQ(after.packets_in, before.packets_in);    // nothing arrived, so no handler could run
  EXPECT_EQ(after.packets_out, before.packets_out);  // nothing was sent
  EXPECT_EQ(after.retransmits, before.retransmits);
  EXPECT_EQ(write_count(), writes);
  EXPECT_EQ(level(blink::v1::kLedPin), 1);
}

// (4) with the real clock, run() sleeps until a post wakes it: the rounds do not grow while it sleeps.
TEST(Blink, RunSleepsUntilAPostWakesIt) {
  Rig<App> r;
  r.now = tpp_os_now_ms();
  ASSERT_TRUE(r.Start());
  const auto clock_until = [&](auto done) {  // the real clock, never going back; gives up after 3 s
    const std::uint64_t end = tpp_os_now_ms() + 3000;
    while (!done() && tpp_os_now_ms() < end) r.now = tpp_os_now_ms(), r.runner.run_due(r.now), r.host.pump(r.now);
    return done();
  };
  ASSERT_TRUE(clock_until([&] { return r.device->state() == tpp::link::State::Open && r.host.opened; }));
  ASSERT_TRUE(r.host.switch_led(true, tpp_os_now_ms()).ok());
  ASSERT_TRUE(clock_until([&] { return r.host.answer.done; }));
  bool idle = false;
  const std::uint64_t end = tpp_os_now_ms() + 3000;
  while (!idle && tpp_os_now_ms() < end) idle = r.runner.run_due(tpp_os_now_ms()) == UINT64_MAX && r.host.pump(tpp_os_now_ms()) == UINT64_MAX;
  ASSERT_TRUE(idle);
  std::atomic<int> seen{0};
  r.runner.on_record([&seen](const tpp::fw::Record& rec) { seen = static_cast<int>(rec.value); });
  const std::uint64_t rounds0 = r.runner.rounds();
  std::thread task([&r] { r.runner.run(); });  // the only task that touches the wire from here on
  std::this_thread::sleep_for(std::chrono::milliseconds(200));
  EXPECT_EQ(r.runner.rounds(), rounds0 + 1);  // the first round of run(), and then the task is blocked
  EXPECT_EQ(seen.load(), 0);
  EXPECT_TRUE(r.runner.post(tpp::fw::Record{1, 42}).ok());
  for (int i = 0; i < 200 && seen.load() == 0; ++i) std::this_thread::sleep_for(std::chrono::milliseconds(5));
  EXPECT_EQ(seen.load(), 42);
  EXPECT_EQ(r.runner.rounds(), rounds0 + 2);  // one more round, for the post, and again asleep
  r.runner.stop();
  task.join();
}

// (5) the blank application builds, opens the link, answers a call with "no handler", and is idle.
TEST(Blink, BlankAppOpensTheLinkAndIsIdle) {
  Rig<BlankApp> r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.get_led(r.now).ok());
  ASSERT_TRUE(r.RunUntil([&] { return r.host.answer.done; }));
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  ASSERT_TRUE(r.RunIdle());
  EXPECT_EQ(write_count(), 1u);  // only the safe level at start
  EXPECT_EQ(level(blink::v1::kLedPin), 0);
}

// (6) an alarm set with every(1000) runs 5 times in 5 simulated seconds, and run_due returns the next alarm time in between.
TEST(Blink, EveryAlarmRunsOnTimeAndRunDueSaysWhenNext) {
  Rig<App> r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.RunIdle());
  int runs = 0;
  const std::uint64_t t0 = r.now;
  auto id = r.runner.every(1000, [&runs](std::uint64_t) { ++runs; });
  ASSERT_TRUE(id.ok());
  EXPECT_EQ(r.runner.run_due(t0 + 1), t0 + 1000);  // before the first one: come back at it
  EXPECT_EQ(runs, 0);
  for (int n = 1; n <= 5; ++n) {
    const std::uint64_t due = t0 + 1000u * n;
    EXPECT_EQ(r.runner.run_due(due - 1), due);                  // early: nothing runs, same answer
    EXPECT_EQ(runs, n - 1);
    EXPECT_EQ(r.runner.run_due(due), due + 1000);               // on time: it runs once, and the next one is a second later
    EXPECT_EQ(runs, n);
  }
  EXPECT_EQ(runs, 5);
  EXPECT_TRUE(r.runner.cancel(id.value()).ok());
  EXPECT_EQ(r.runner.cancel(id.value()), tpp::link::Status::NotFound);
  EXPECT_EQ(r.runner.run_due(t0 + 5500), UINT64_MAX);
  EXPECT_EQ(write_count(), 1u);
}

// (7) a device that runs BlankApp has no handler for SwitchLed: the host gets Unimplemented (Link turns the final answer NO_HANDLER into it, link/src/tpp/link/core/messages.c:29
// in the snapshot), the LED is not touched, and the device is idle.
TEST(Blink, BlankAppAnswersUnimplementedToSwitchLed) {
  Rig<BlankApp> r;
  ASSERT_TRUE(r.Start());
  ASSERT_TRUE(r.RunOpen());
  ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
  ASSERT_TRUE(r.RunUntil([&] { return r.host.answer.done; }));
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  EXPECT_FALSE(r.host.answer.on);
  ASSERT_TRUE(r.RunIdle());
  EXPECT_EQ(level(blink::v1::kLedPin), 0);
  EXPECT_EQ(write_count(), 1u);  // only the safe level at start
}

#ifdef TPP_FW_PLAIN
/// The plain main: runs every test, and fails when a check did.
int main() {
  for (auto f : tpp_fw_plain::all()) f();
  std::printf("%zu tests ran, %d checks failed\n", tpp_fw_plain::all().size(), tpp_fw_plain::failures());
  return tpp_fw_plain::failures() == 0 ? 0 : 1;
}
#endif
