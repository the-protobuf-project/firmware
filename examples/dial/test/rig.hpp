// rig.hpp: the device of the dial and a host on one wire, for the tests of dial and dial-c.
#ifndef DIAL_TEST_RIG_HPP_
#define DIAL_TEST_RIG_HPP_

#include <cstring>
#include <memory>

#include "app.hpp"
#include "gtest/gtest.h"
#include "host.hpp"
#include "tpp/hw_sim_analog.hpp"
#include "tpp/hw_sim_store.hpp"

namespace dial_test {
namespace sim = tpp::fw::sim;

inline constexpr std::uint32_t kLamp = dial::kWiring[0].pin;                                                       ///< The pin of the lamp.
inline constexpr std::uint32_t kFrame = static_cast<std::uint32_t>(tpp::link::tx_bytes(dial::v1::kLimits));        ///< The largest frame.
inline constexpr int kOk = google_rpc_Code_OK;                                                                     ///< The command did its job.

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
    EXPECT_TRUE(app.bind(device, runner, tpp::fw::Reach::Cable).ok() && runner.start(now).ok() && host.Start(wire.b()));
    EXPECT_TRUE(RunUntil([this] { return host.opened && runner.life() != tpp::fw::Life::LinkWait; }));  // with encryption the host is first by a round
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
inline std::unique_ptr<Rig> New() {
  sim::reset();
  EXPECT_TRUE(sim::set_input(dial::kWiring[1].pin, 1));
  auto r = std::make_unique<Rig>();
  EXPECT_EQ(sim::pwm_permille(kLamp), 0u);  // nobody has claimed it: the lamp is safe
  EXPECT_EQ(r->Do(tpp_firmware_v1_ExecuteCommandRequest_claim_tag).reply.claim.status, google_rpc_Code_OK);
  return r;
}
}  // namespace dial_test

#endif  // DIAL_TEST_RIG_HPP_
