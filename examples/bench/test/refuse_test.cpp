// refuse_test.cpp: what the device refuses: pins of the board and of parts, commands over a radio, and commands that it has never heard of.
#include <cstring>

#include "rig.hpp"

using namespace bench_test;

namespace {
/// Sends the four pin commands for pin and expects the status and the text in each answer.
void ExpectRefused(Rig& r, std::int32_t pin, google_rpc_Code status, const char* text) {
  const auto& s = r.Do(Setup(pin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT)).reply.pin_setup;
  EXPECT_EQ(s.status, status) << pin;
  EXPECT_STREQ(s.text, text) << pin;
  EXPECT_EQ(r.Do(Write(pin, true)).reply.pin_write.status, status) << pin;
  EXPECT_EQ(r.Do(Read(pin)).reply.pin_read.status, status) << pin;
  EXPECT_EQ(r.Do(Watch(pin, true)).reply.pin_watch.status, status) << pin;
}
/// Sends a command and gives the status of the call.
int Status(Rig& r, const Request& q) {
  EXPECT_TRUE(r.host.send(q, r.now).ok());
  EXPECT_TRUE(r.RunUntil([&] { return r.host.answer.done; }));
  return static_cast<int>(r.host.answer.status);
}
}  // namespace

TEST(RefusedPins, ThoseOfTheBoardOfAPartAndThoseThatDoNotExistAreNeverTouched) {
  auto r = Open();
  const std::size_t before = sim::action_count();
  for (const std::int32_t pin : {0, 3, 17, 18, 19, 20, 26, 32, 33, 37, 43, 44, 45, 46}) ExpectRefused(*r, pin, google_rpc_Code_PERMISSION_DENIED, "the board needs this pin");
  ExpectRefused(*r, kLedPin, google_rpc_Code_PERMISSION_DENIED, "the pin has a part");
  for (const std::int32_t pin : {-1, 22, 25, 49, 63, 64, INT32_MAX, INT32_MIN}) ExpectRefused(*r, pin, google_rpc_Code_OUT_OF_RANGE, "no such pin");
  EXPECT_EQ(sim::action_count(), before);
  EXPECT_EQ(sim::level(static_cast<std::uint32_t>(kLedPin)), 0);
}

TEST(Radio, OnlyReadingIsAllowedAndARefusalHasNoBody) {
  auto r = Open(tpp::fw::Reach::Radio);
  const Request writes[] = {Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT), Write(kFreePin, true), Watch(kFreePin, true), Restart(),
                            Command(tpp_firmware_v1_ExecuteCommandRequest_pwm_write_tag), Command(tpp_firmware_v1_ExecuteCommandRequest_setting_write_tag),
                            Command(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag), Command(tpp_firmware_v1_ExecuteCommandRequest_log_level_tag)};
  for (const Request& q : writes) EXPECT_EQ(Status(*r, q), 7) << q.which_command;
  EXPECT_EQ(r->app.device.refusals(), 8u);
  EXPECT_EQ(sim::mode(kFreePin), sim::kUnset);
  const pb_size_t reads[] = {tpp_firmware_v1_ExecuteCommandRequest_describe_tag, tpp_firmware_v1_ExecuteCommandRequest_supported_tag,
                             tpp_firmware_v1_ExecuteCommandRequest_health_tag, tpp_firmware_v1_ExecuteCommandRequest_log_read_tag,
                             tpp_firmware_v1_ExecuteCommandRequest_pin_read_tag, tpp_firmware_v1_ExecuteCommandRequest_analog_read_tag};
  for (const pb_size_t tag : reads) EXPECT_EQ(Status(*r, Command(tag)), 0) << tag;
  r->RunFor(500);
  EXPECT_EQ(sim::restart_requests(), 0u);
}

TEST(Radio, ABatchWithOneWritingStepIsRefusedWhole) {
  auto r = Open(tpp::fw::Reach::Radio);
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_batch_tag);
  q.command.batch.steps_count = 2;
  q.command.batch.steps[0].which_command = tpp_firmware_v1_BatchStep_pin_read_tag;
  q.command.batch.steps[1].which_command = tpp_firmware_v1_BatchStep_pin_read_tag;
  EXPECT_EQ(Status(*r, q), 0);
  q.command.batch.steps[1].which_command = tpp_firmware_v1_BatchStep_log_level_tag;
  q.command.batch.steps[1].command.log_level.level = tpp_firmware_v1_LogLevel_LOG_LEVEL_OFF;
  EXPECT_EQ(Status(*r, q), 7);
  EXPECT_EQ(r->app.device.log.level(), tpp::fw::LogLevel::Info);
}

TEST(Radio, TheDevelopmentSwitchLiftsTheRule) {
  sim::reset();
  tpp::fw::Runner runner;
  tpp::link::memory::Wire<kFrame> wire{TPP_LINK_T_ORDERED};
  bench::Store store;
  Host host;
  tpp::fw::DeviceInfo info = bench::Info({});
  info.open_radio = true;
  tpp::fw::DeviceService service(info);
  auto made = tpp::link::memory::Connect(store, wire.a(), bench::LinkConfig());
  ASSERT_TRUE(made.ok());
  tpp::link::Connection device = made.value();
  ASSERT_TRUE(service.bind(device, runner, tpp::fw::Reach::Radio).ok());
  ASSERT_TRUE(runner.attach(device).ok() && runner.start(0).ok() && host.Start(wire.b()));
  std::uint64_t now = 0;
  const auto run = [&](const auto& done) {
    for (int i = 0; i < 5000 && !done(); ++i, ++now) {
      runner.run_due(now);
      host.pump(now);
    }
  };
  run([&] { return host.opened; });
  ASSERT_TRUE(host.send(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_OUTPUT), now).ok());
  run([&] { return host.answer.done; });
  EXPECT_EQ(host.answer.status, tpp::link::Rpc::Ok);
  EXPECT_TRUE(sim::is_output(kFreePin));
  host.Close();
  device.close();
}

TEST(Unknown, ACommandOfANewerHostAndAnEmptyOneGetTheUnknownReply) {
  auto r = Open();
  // Member 19 with no fields, member 20 (kept for updates) with two bytes, member 31, and a request with no member at all.
  const Raw requests[] = {{3, {0x9A, 0x01, 0x00}}, {5, {0xA2, 0x01, 0x02, 0x08, 0x01}}, {3, {0xFA, 0x01, 0x00}}, {0, {}}};
  for (const Raw& raw : requests) {
    ASSERT_TRUE(r->host.send_raw(raw, r->now).ok());
    ASSERT_TRUE(r->RunUntil([&] { return r->host.answer.done; }));
    EXPECT_EQ(r->host.answer.status, tpp::link::Rpc::Ok);
    ASSERT_EQ(r->host.answer.value.which_reply, tpp_firmware_v1_ExecuteCommandResponse_unknown_tag);
    EXPECT_EQ(r->host.answer.value.reply.unknown.status, google_rpc_Code_UNIMPLEMENTED);
    EXPECT_STREQ(r->host.answer.value.reply.unknown.text, "unknown command");
  }
  ASSERT_TRUE(r->host.send_raw({3, {0x1A, 0x05, 0x08}}, r->now).ok());  // pin_setup cut short: not a message
  ASSERT_TRUE(r->RunUntil([&] { return r->host.answer.done; }));
  EXPECT_NE(r->host.answer.status, tpp::link::Rpc::Ok);
  EXPECT_EQ(r->Do(Command(tpp_firmware_v1_ExecuteCommandRequest_describe_tag)).reply.describe.status, google_rpc_Code_OK);
}
