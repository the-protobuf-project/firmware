// settings_rig.hpp: the device of the other tests with a claim and settings, as the generated base makes them for a proto that has a message Settings.
#ifndef BENCH_TEST_SETTINGS_RIG_HPP_
#define BENCH_TEST_SETTINGS_RIG_HPP_

#include "claim_rig.hpp"
#include "more_commands.hpp"
#include "tpp/firmware/settings.hpp"

namespace bench_test {

inline constexpr std::int32_t kInterval = 1;  ///< A signed number, 1 to 3600, default 30.
inline constexpr std::int32_t kBeep = 2;      ///< A flag, default no.
inline constexpr std::int32_t kSerial = 5;    ///< An unsigned number, default 0.
inline constexpr std::int32_t kLabel = 6;     ///< Up to 16 bytes.
inline constexpr std::int32_t kPin = 7;       ///< Secret bytes, 4 to 16.
inline constexpr std::int32_t kHold = tpp::fw::kSettingClaimHold;  ///< The hold time of the claim.

/// The table of the settings.
inline constexpr tpp::fw::SettingRow kSettingRows[] = {{kInterval, tpp::fw::SettingKind::Signed, false, 1, 3600, 30},
                                                       {kBeep, tpp::fw::SettingKind::Flag, false, 0, 1, 0},
                                                       {kSerial, tpp::fw::SettingKind::Unsigned, false, 0, 4294967295, 0},
                                                       {kLabel, tpp::fw::SettingKind::Bytes, false, 0, 16, 0},
                                                       {kPin, tpp::fw::SettingKind::Bytes, true, 4, 16, 0}};

/// A device with settings. The simulated chip is not reset, so that a test can start a second one on the same flash.
struct Kept {
  Owned device;                                          ///< The device with the claim, and the host.
  tpp::fw::Settings settings{device.store, kSettingRows};  ///< The settings.
  /// Joins the settings to the service and, unless the test wants it unclaimed, claims the device.
  explicit Kept(tpp::fw::Reach reach = tpp::fw::Reach::Cable, bool claim = true) : device(reach) {
    settings.claim_by(device.claim);
    device.rig.app.device.settings_by(settings);
    if (claim) (void)device.rig.Do(Command(kClaimTag));
  }
  /// The device and the host.
  Rig& rig() { return device.rig; }
  /// Reads a setting.
  tpp_firmware_v1_SettingReadReply read(std::int32_t number) { return rig().Do(ReadSetting(number)).reply.setting_read; }
  /// Writes a setting and gives the status.
  int write(std::int32_t number, const Value& value) { return static_cast<int>(rig().Do(WriteSetting(number, value)).reply.setting_write.status); }
  /// Resets the settings and gives the status.
  int reset() { return static_cast<int>(rig().Do(Command(tpp_firmware_v1_ExecuteCommandRequest_settings_reset_tag)).reply.settings_reset.status); }
};

/// A device with settings on a new chip.
inline std::unique_ptr<Kept> OpenKept(tpp::fw::Reach reach = tpp::fw::Reach::Cable, bool claim = true) {
  sim::reset();
  return std::make_unique<Kept>(reach, claim);
}

}  // namespace bench_test

#endif  // BENCH_TEST_SETTINGS_RIG_HPP_
