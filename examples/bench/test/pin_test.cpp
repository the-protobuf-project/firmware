// pin_test.cpp: the pin commands on a free pin: setup, write, hold, read, watch, and the values that are refused.
#include <cstring>

#include "rig.hpp"

using namespace bench_test;

namespace {
/// Gives an enum of a request any number, as a peer can.
template <class E>
void Any(E& field, int number) {
  std::memcpy(&field, &number, sizeof number);
}
}  // namespace

TEST(Pins, AnOutputIsSetUpWrittenHeldAndRead) {
  auto r = Open();
  EXPECT_EQ(r->Do(Write(kFreePin, true)).reply.pin_write.status, google_rpc_Code_FAILED_PRECONDITION);  // not set up
  EXPECT_STREQ(r->host.answer.value.reply.pin_write.text, "set the pin up first");
  const Response& s = r->Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT));
  EXPECT_EQ(s.which_reply, tpp_firmware_v1_ExecuteCommandResponse_pin_setup_tag);
  EXPECT_EQ(s.reply.pin_setup.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::level(kFreePin), 0);
  EXPECT_EQ(r->Do(Write(kFreePin, true)).reply.pin_write.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::level(kFreePin), 1);
  const Response& read = r->Do(Read(kFreePin));
  EXPECT_EQ(read.reply.pin_read.status, google_rpc_Code_OK);
  EXPECT_EQ(read.reply.pin_read.level, tpp_firmware_v1_Level_LEVEL_HIGH);
  r->RunFor(60000);
  EXPECT_EQ(sim::level(kFreePin), 1);  // no hold: until the next write
  EXPECT_EQ(r->Do(Write(kFreePin, false)).reply.pin_write.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::level(kFreePin), 0);
}

TEST(Pins, AHoldEndsAtTheSafeLevel) {
  auto r = Open();
  (void)r->Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT, tpp_firmware_v1_Level_LEVEL_HIGH));
  EXPECT_EQ(sim::level(kFreePin), 1);
  (void)r->Do(Write(kFreePin, false, 200));
  EXPECT_EQ(sim::level(kFreePin), 0);
  r->RunFor(150);
  EXPECT_EQ(sim::level(kFreePin), 0);
  r->RunFor(60);
  EXPECT_EQ(sim::level(kFreePin), 1);
}

TEST(Pins, AWatchedInputSendsEachChange) {
  auto r = Open();
  (void)r->Do(Setup(5, tpp_firmware_v1_PinMode_PIN_MODE_INPUT_PULL_UP));
  EXPECT_EQ(r->Do(Read(5)).reply.pin_read.level, tpp_firmware_v1_Level_LEVEL_HIGH);
  EXPECT_EQ(r->Do(Watch(5, true)).reply.pin_watch.status, google_rpc_Code_OK);
  constexpr pb_size_t kChanged = tpp_firmware_v1_PublishEventRequest_pin_changed_tag;
  sim::set_input(5, 0);
  ASSERT_TRUE(r->RunUntil([&] { return r->host.count(kChanged) == 1; }, 200));
  EXPECT_EQ(r->host.last(kChanged).event.pin_changed.pin, 5);
  EXPECT_EQ(r->host.last(kChanged).event.pin_changed.level, tpp_firmware_v1_Level_LEVEL_LOW);
  sim::set_input(5, 1);
  ASSERT_TRUE(r->RunUntil([&] { return r->host.count(kChanged) == 2; }, 200));
  EXPECT_EQ(r->host.last(kChanged).event.pin_changed.level, tpp_firmware_v1_Level_LEVEL_HIGH);
  EXPECT_EQ(r->Do(Watch(5, false)).reply.pin_watch.status, google_rpc_Code_OK);
  sim::set_input(5, 0);
  r->RunFor(200);
  EXPECT_EQ(r->host.count(kChanged), 2);
}

TEST(Pins, ValuesOutsideTheProtoAreRefused) {
  auto r = Open();
  Request q = Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT);
  for (const int bad : {0, 7, 99, -1}) {
    Any(q.command.pin_setup.mode, bad);
    EXPECT_EQ(r->Do(q).reply.pin_setup.status, google_rpc_Code_INVALID_ARGUMENT) << bad;
  }
  q = Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT);
  Any(q.command.pin_setup.safe_level, 3);
  EXPECT_EQ(r->Do(q).reply.pin_setup.status, google_rpc_Code_INVALID_ARGUMENT);
  for (const auto mode : {tpp_firmware_v1_PinMode_PIN_MODE_ANALOG_INPUT, tpp_firmware_v1_PinMode_PIN_MODE_PWM_OUTPUT}) {
    EXPECT_EQ(r->Do(Setup(kFreePin, mode)).reply.pin_setup.status, google_rpc_Code_UNIMPLEMENTED);
    EXPECT_STREQ(r->host.answer.value.reply.pin_setup.text, "not supported here");
  }
  EXPECT_EQ(sim::mode(kFreePin), sim::kUnset);
  (void)r->Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT));
  q = Write(kFreePin, true);
  for (const int bad : {0, 3, -5}) {
    Any(q.command.pin_write.level, bad);
    EXPECT_EQ(r->Do(q).reply.pin_write.status, google_rpc_Code_INVALID_ARGUMENT) << bad;
  }
  EXPECT_EQ(r->Do(Write(kFreePin, true, 3600001)).reply.pin_write.status, google_rpc_Code_OUT_OF_RANGE);
  q = Write(kFreePin, true, 10);
  q.command.pin_write.hold.seconds = -1;
  EXPECT_EQ(r->Do(q).reply.pin_write.status, google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(sim::level(kFreePin), 0);
  EXPECT_EQ(r->Do(Write(kFreePin, true, 3600000)).reply.pin_write.status, google_rpc_Code_OK);
  EXPECT_EQ(r->Do(Watch(kFreePin, true)).reply.pin_watch.status, google_rpc_Code_FAILED_PRECONDITION);  // an output
}
