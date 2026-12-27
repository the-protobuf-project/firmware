// sleep_helpers.hpp: what the tests of the deep sleep share: a chip that has settled, and the checks that every report list must pass.
#ifndef TPP_FW_TEST_SLEEP_HELPERS_HPP_
#define TPP_FW_TEST_SLEEP_HELPERS_HPP_

#include "check.hpp"
#include "helpers.hpp"
#include "sleep_rig.hpp"

namespace tpp_fw_test {

/// A chip at power on, then three deep sleeps: the third reading decides, both levels are Free at 1500 mm. Reports: the start report and one change (at 91000).
/// The chip is awake after the wake of 91000.
inline bool SettledAsleep(SleepRig& r) {
  if (!r.PowerOn()) return false;
  for (int i = 0; i < 3; ++i) {
    if (!r.Cycle()) return false;
  }
  return r.host.report_count == 2 && r.boots == 4;
}

/// The reports have the numbers 1, 2, 3, ... with no gap, and only the first is a start report.
inline bool NumbersGoOn(const SleepRig& r) {
  for (std::size_t i = 0; i < r.host.report_count; ++i) {
    if (Report(r, i).sequence != static_cast<std::int32_t>(i + 1)) return false;
    if ((Report(r, i).reason == pv::kReasonStart) != (i == 0)) return false;
  }
  return true;
}

}  // namespace tpp_fw_test

#endif  // TPP_FW_TEST_SLEEP_HELPERS_HPP_
