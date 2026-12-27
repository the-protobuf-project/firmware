// read_test.cpp: the commands that read: describe, supported, health, log_read; and log_level.
#include <cstring>

#include "rig.hpp"

using namespace bench_test;

namespace {
/// Reads lines of the log after a number.
const tpp_firmware_v1_LogReadReply& Lines(Rig& r, std::int32_t last, std::int32_t max) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_log_read_tag);
  q.command.log_read = {last, max};
  return r.Do(q).reply.log_read;
}
/// Sets the log level.
int Level(Rig& r, int level) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_log_level_tag);
  std::memcpy(&q.command.log_level.level, &level, sizeof level);
  return r.Do(q).reply.log_level.status;
}
}  // namespace

TEST(Describe, SaysTheBoardTheStateAndTheTime) {
  auto r = Open();
  r->RunFor(2500);
  const Response& a = r->Do(Command(tpp_firmware_v1_ExecuteCommandRequest_describe_tag));
  ASSERT_EQ(a.which_reply, tpp_firmware_v1_ExecuteCommandResponse_describe_tag);
  const auto& d = a.reply.describe;
  EXPECT_EQ(d.status, google_rpc_Code_OK);
  EXPECT_STREQ(d.board, "esp32s3");
  EXPECT_STREQ(d.chip, "esp32s3");
  EXPECT_STREQ(d.framework, "esp-idf");
  EXPECT_STREQ(d.build, "esp32s3-esp-idf");
  EXPECT_STREQ(d.firmware_version, "dev");
  EXPECT_EQ(d.reset_reason, tpp_firmware_v1_ResetReason_RESET_REASON_POWER_ON);
  EXPECT_EQ(d.life_state, tpp_firmware_v1_LifeState_LIFE_STATE_RUNNING);
  EXPECT_TRUE(d.has_uptime);
  EXPECT_EQ(d.uptime.seconds, 2);
  EXPECT_EQ(d.device_id.size, 0);
}

TEST(Supported, SaysWhatTheDeviceDoesAndEachFlagIsTrue) {
  auto r = Open();
  const Response& a = r->Do(Command(tpp_firmware_v1_ExecuteCommandRequest_supported_tag));
  ASSERT_EQ(a.which_reply, tpp_firmware_v1_ExecuteCommandResponse_supported_tag);
  const tpp_firmware_v1_SupportedCommands c = a.reply.supported.commands;
  EXPECT_TRUE(c.describe && c.supported && c.pin_setup && c.pin_write && c.pin_read && c.pin_watch && c.health && c.log_read && c.log_level && c.restart && c.batch);
  EXPECT_FALSE(c.analog_read || c.pwm_write || c.setting_list || c.setting_read || c.setting_write || c.settings_reset);
}

TEST(NotSupportedHere, ACommandOfTheProtoAnswersInItsOwnMember) {
  auto r = Open();
  const auto check = [&](pb_size_t tag, const auto& reply) {
    const Response& a = r->Do(Command(tag));
    EXPECT_EQ(a.which_reply, tag);
    EXPECT_EQ(reply(a).status, google_rpc_Code_UNIMPLEMENTED);
    EXPECT_STREQ(reply(a).text, "not supported here");
  };
  check(tpp_firmware_v1_ExecuteCommandRequest_analog_read_tag, [](const Response& a) { return a.reply.analog_read; });
  check(tpp_firmware_v1_ExecuteCommandRequest_pwm_write_tag, [](const Response& a) { return a.reply.pwm_write; });
  check(tpp_firmware_v1_ExecuteCommandRequest_setting_list_tag, [](const Response& a) { return a.reply.setting_list; });
  check(tpp_firmware_v1_ExecuteCommandRequest_setting_read_tag, [](const Response& a) { return a.reply.setting_read; });
  check(tpp_firmware_v1_ExecuteCommandRequest_setting_write_tag, [](const Response& a) { return a.reply.setting_write; });
  check(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag, [](const Response& a) { return a.reply.settings_reset; });
}

TEST(Health, CountsStartsLostLinksDroppedPostsAndFaultyParts) {
  auto r = Open();
  const auto health = [&] { return r->Do(Command(tpp_firmware_v1_ExecuteCommandRequest_health_tag)).reply.health; };
  auto h = health();
  EXPECT_EQ(h.status, google_rpc_Code_OK);
  EXPECT_EQ(h.reset_reason, tpp_firmware_v1_ResetReason_RESET_REASON_POWER_ON);
  EXPECT_EQ(h.restarts.power_on, 1);
  EXPECT_EQ(h.link_losses + h.dropped_posts + h.faulty_parts_count, 0);
  EXPECT_FALSE(h.has_battery_millivolts);
  for (std::uint32_t i = 0; i < tpp::fw::Runner::kPostSlots + 3; ++i) (void)r->runner.post(tpp::fw::Record{1, 0});
  sim::warm_restart();                  // the pins forget their setup under the running program
  (void)r->app.parts.led.set(true);     // so this write is refused
  h = health();
  EXPECT_EQ(h.dropped_posts, 3);
  ASSERT_EQ(h.faulty_parts_count, 1);
  EXPECT_STREQ(h.faulty_parts[0], "led");
}

TEST(Log, IsReadOnFromANumberThreeLinesAtATime) {
  auto r = Open();
  for (int i = 0; i < 4; ++i) r->app.device.log.add(tpp::fw::LogLevel::Info, "line", i);
  const auto first = Lines(*r, 0, 3);
  EXPECT_EQ(first.status, google_rpc_Code_OK);
  ASSERT_EQ(first.lines_count, 3);
  EXPECT_EQ(first.lines[0].sequence, 1);
  EXPECT_STREQ(first.lines[0].text, "started, reset reason 0");
  EXPECT_EQ(first.lines[0].level, tpp_firmware_v1_LogLevel_LOG_LEVEL_INFO);
  const auto more = Lines(*r, first.lines[2].sequence, 2);
  ASSERT_EQ(more.lines_count, 2);
  EXPECT_EQ(more.lines[0].sequence, 4);
  EXPECT_STREQ(more.lines[1].text, "line 2");
  EXPECT_EQ(Lines(*r, 6, 3).lines_count, 0);
  EXPECT_EQ(Lines(*r, -1, 3).status, google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(Lines(*r, 0, 0).status, google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(Lines(*r, 0, 4).status, google_rpc_Code_OUT_OF_RANGE);
}

TEST(Log, TheLevelIsSetAndANumberThatIsNoLevelIsRefused) {
  auto r = Open();
  EXPECT_EQ(Level(*r, tpp_firmware_v1_LogLevel_LOG_LEVEL_ERROR), google_rpc_Code_OK);
  EXPECT_EQ(r->app.device.log.level(), tpp::fw::LogLevel::Error);
  for (const int bad : {0, 6, 99, -1}) EXPECT_EQ(Level(*r, bad), google_rpc_Code_INVALID_ARGUMENT) << bad;
  EXPECT_EQ(r->app.device.log.level(), tpp::fw::LogLevel::Error);
}
