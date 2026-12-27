// WRITTEN BY HAND in this sketch. A later generator would write it from the Settings message of parking.proto: the number, the range (buf.validate) and the default of each field.
// Open: the defaults are written only in the comments of parking.proto ("Default 2."), where a generator can read them only by parsing prose. A machine-readable default
// (a field option of the standard service, or a line of firmware.yaml) is a decision that this sketch does not take.
#ifndef PARKING_V1_SETTINGS_HPP_
#define PARKING_V1_SETTINGS_HPP_

#include "fw/settings.hpp"
#include "types.hpp"

namespace parking::v1 {

/// The rows of the table: field number, member, smallest, largest, default. The ranges are those of parking.proto.
inline constexpr tpp::fw::SettingRow<Settings> kSettingRows[] = {
    {1, &Settings::measure_interval_s, 1, 3600, 2},
    {2, &Settings::heartbeat_s, 10, 86400, 900},
    {3, &Settings::occupied_below_mm, 50, 4000, 600},
    {4, &Settings::free_above_mm, 100, 4000, 900},
    {5, &Settings::confirm_count, 1, 10, 3},
};

/// The table of the settings of the parking sensor.
inline constexpr tpp::fw::SettingRows<Settings> kSettingTable{kSettingRows};

}  // namespace parking::v1

#endif  // PARKING_V1_SETTINGS_HPP_
