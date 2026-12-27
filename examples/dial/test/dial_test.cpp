// dial_test.cpp: the dial on a computer: the owner's App on the GENERATED base and the GENERATED table of settings, over the simulated chip, with a host on Link's memory
// wire: the defaults of firmware.yaml, the ranges of the proto, a change that reaches the lamp, a power loss, the secret and the hold time of the claim.
#include <cstring>
#include <memory>

#include "app.hpp"
#include "gtest/gtest.h"
#include "host.hpp"
#include "tpp/hw_sim_analog.hpp"
#include "tpp/hw_sim_store.hpp"

using dial_test::Request;
using dial_test::Response;
namespace setting = dial::setting;
namespace sim = tpp::fw::sim;

namespace {
constexpr std::uint32_t kLamp = dial::kWiring[0].pin;                                                       ///< The pin of the lamp.
constexpr std::uint32_t kFrame = static_cast<std::uint32_t>(tpp::link::tx_bytes(dial::v1::kLimits));        ///< The largest frame.
constexpr int kOk = google_rpc_Code_OK;                                                                     ///< The command did its job.

/// The device and the host on one wire.
struct Rig {
  tpp::link::memory::Wire<kFrame> wire{TPP_LINK_T_ORDERED};  ///< The wire.
  dial::v1::Store store;                                     ///< The memory of the device's link.
  tpp::fw::Runner runner;                                    ///< The runner of the device.
  App app;                                                   ///< The owner's application.
  tpp::link::Connection device;                              ///< The device's link.
  dial_test::Host host;                                      ///< The host.
  std::uint64_t now = 1000;                                  ///< The clock in milliseconds.

  /// Starts both and opens the session.
  Rig() {
    EXPECT_TRUE(app.wire(runner).ok() && runner.boot(now).ok());
    auto made = tpp::link::memory::Connect(store, wire.a(), dial::v1::LinkConfig());
    EXPECT_TRUE(made);
    device = made.value();
    EXPECT_TRUE(app.bind(device, runner).ok() && runner.start(now).ok() && host.Start(wire.b()));
    EXPECT_TRUE(RunUntil([this] { return host.opened; }));
  }
  /// Closes both ends before the wire goes.
  ~Rig() {
    host.Close();
    device.close();
  }
  /// Runs both one millisecond at a time until done() or five seconds have passed.
  template <class F>
  bool RunUntil(const F& done) {
    for (int i = 0; i < 5000 && !done(); ++i, ++now) {
      runner.run_due(now);
      host.pump(now);
    }
    return done();
  }
  /// Sends a command and gives its result.
  Response Do(const Request& q) {
    EXPECT_TRUE(host.send(q, now).ok());
    EXPECT_TRUE(RunUntil([this] { return host.answer.done; }));
    EXPECT_EQ(host.answer.status, tpp::link::Rpc::Ok);
    return host.answer.value;
  }
  /// A command with no input.
  Response Do(pb_size_t tag) {
    Request q = tpp_firmware_v1_ExecuteCommandRequest_init_zero;
    q.which_command = tag;
    return Do(q);
  }
  /// Writes a setting; put fills the value.
  template <class F>
  int Write(std::int32_t number, pb_size_t member, const F& put) {
    Request q = tpp_firmware_v1_ExecuteCommandRequest_init_zero;
    q.which_command = tpp_firmware_v1_ExecuteCommandRequest_setting_write_tag;
    q.command.setting_write.number = number;
    q.command.setting_write.has_value = true;
    q.command.setting_write.value.which_value = member;
    put(q.command.setting_write.value.value);
    return static_cast<int>(Do(q).reply.setting_write.status);
  }
  /// Writes a number of 32 bits.
  int Number(std::int32_t number, std::int32_t to) {
    return Write(number, tpp_firmware_v1_SettingValue_signed_value_tag, [to](auto& v) { v.signed_value = to; });
  }
  /// Reads a setting.
  tpp_firmware_v1_SettingReadReply Read(std::int32_t number) {
    Request q = tpp_firmware_v1_ExecuteCommandRequest_init_zero;
    q.which_command = tpp_firmware_v1_ExecuteCommandRequest_setting_read_tag;
    q.command.setting_read.number = number;
    return Do(q).reply.setting_read;
  }
};
/// A claimed device on a new chip.
std::unique_ptr<Rig> New() {
  sim::reset();
  EXPECT_TRUE(sim::set_input(dial::kWiring[1].pin, 1));
  auto r = std::make_unique<Rig>();
  EXPECT_EQ(sim::pwm_permille(kLamp), 0u);  // nobody has claimed it: the lamp is safe
  EXPECT_EQ(r->Do(tpp_firmware_v1_ExecuteCommandRequest_claim_tag).reply.claim.status, google_rpc_Code_OK);
  return r;
}
}  // namespace

TEST(Dial, ShinesWithTheDefaultsOfTheYamlAndThenWithWhatAHostWrites) {
  auto r = New();
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);  // 300 - 5
  EXPECT_EQ(r->Number(setting::brightness, 1000), kOk);
  EXPECT_EQ(sim::pwm_permille(kLamp), 995u);  // settings_changed() of the App ran
  EXPECT_EQ(r->Number(setting::trim, -50), kOk);
  EXPECT_EQ(r->Write(setting::night, tpp_firmware_v1_SettingValue_flag_tag, [](auto& v) { v.flag = true; }), kOk);
  EXPECT_EQ(sim::pwm_permille(kLamp), 95u);
  EXPECT_EQ(r->Number(setting::mode, dial_v1_Settings_Mode_MODE_OFF), kOk);
  EXPECT_EQ(sim::pwm_permille(kLamp), 0u);
  EXPECT_EQ(r->Number(setting::mode, 1), kOk);
  r.reset();
  sim::power_loss();
  EXPECT_TRUE(sim::set_input(dial::kWiring[1].pin, 1));
  Rig later;
  EXPECT_EQ(later.runner.life(), tpp::fw::Life::Running);
  EXPECT_EQ(sim::pwm_permille(kLamp), 95u);  // kept: started() reads them
  EXPECT_EQ(later.Do(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag).reply.settings_reset.status, google_rpc_Code_OK);
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);
}

TEST(Dial, HasTheRangesOfTheProto) {
  auto r = New();
  for (const std::int32_t bad : {-1, 1001}) EXPECT_EQ(r->Number(setting::brightness, bad), google_rpc_Code_OUT_OF_RANGE);
  for (const std::int32_t bad : {-51, 51}) EXPECT_EQ(r->Number(setting::trim, bad), google_rpc_Code_OUT_OF_RANGE);
  for (const std::int32_t bad : {0, 3, -1}) EXPECT_EQ(r->Number(setting::mode, bad), google_rpc_Code_OUT_OF_RANGE);
  const auto limit = [&](std::int64_t n) { return r->Write(setting::run_limit, tpp_firmware_v1_SettingValue_unsigned_value_tag, [n](auto& v) { v.unsigned_value = n; }); };
  EXPECT_EQ(limit(0), google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(limit(1), kOk);
  const auto bytes = [&](std::int32_t number, pb_size_t n) { return r->Write(number, tpp_firmware_v1_SettingValue_bytes_value_tag, [n](auto& v) { v.bytes_value.size = n; }); };
  EXPECT_EQ(bytes(setting::label, 13), google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(bytes(setting::label, 12), kOk);
  EXPECT_EQ(bytes(setting::pairing_code, 3), google_rpc_Code_OUT_OF_RANGE);
  EXPECT_EQ(bytes(setting::pairing_code, 4), kOk);
  EXPECT_EQ(r->Read(setting::pairing_code).status, google_rpc_Code_PERMISSION_DENIED);  // INPUT_ONLY: a secret
  EXPECT_EQ(r->app.settings.value(setting::pairing_code).size, 4);                      // the App has it
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);
  EXPECT_EQ(r->Read(tpp::fw::kSettingClaimHold).value.value.unsigned_value, 5000);  // the library's own setting
}

TEST(Dial, RefusesWhatTheAppDoesNotAllow) {
  auto r = New();
  EXPECT_EQ(r->Number(setting::brightness, 4), google_rpc_Code_FAILED_PRECONDITION);  // 4 - 5 is less than nothing
  EXPECT_EQ(r->Read(setting::brightness).value.value.signed_value, 300);
  EXPECT_EQ(r->Number(setting::brightness, 1000), kOk);
  EXPECT_EQ(r->Number(setting::trim, 1), google_rpc_Code_FAILED_PRECONDITION);
  EXPECT_EQ(sim::pwm_permille(kLamp), 995u);
}

TEST(Dial, StartsWithTheDefaultsWhenTheStoreHasWhatTheAppDoesNotAllow) {
  auto r = New();
  tpp::fw::Settings older(r->app.store, dial::kSettings);  // a firmware without the rule
  tpp::fw::SettingValue most{tpp::fw::SettingKind::Signed, 1000, 0, {}};
  ASSERT_TRUE(older.write(setting::brightness, most).ok());
  most.number = 50;
  ASSERT_TRUE(older.write(setting::trim, most).ok());
  r.reset();
  sim::power_loss();
  EXPECT_TRUE(sim::set_input(dial::kWiring[1].pin, 1));
  Rig later;
  EXPECT_EQ(sim::pwm_permille(kLamp), 295u);
  EXPECT_EQ(later.Read(setting::brightness).value.value.signed_value, 300);
}

TEST(Dial, AChangeByTheAppItselfReachesTheLampWithNoLink) {
  auto r = New();
  r->host.Close();
  ASSERT_TRUE(r->RunUntil([&] { return r->runner.life() == tpp::fw::Life::LinkLost; }));
  const tpp::fw::SettingValue most{tpp::fw::SettingKind::Signed, 1000, 0, {}};
  ASSERT_TRUE(r->app.settings.write(setting::brightness, most).ok());
  EXPECT_EQ(sim::pwm_permille(kLamp), 995u);
}
