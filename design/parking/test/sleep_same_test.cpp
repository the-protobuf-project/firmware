// sleep_same_test.cpp: the application is one source for every chip. The same scenario runs on a chip that restarts at each deep sleep (SleepRig) and on one whose
// deepest mode keeps RAM (Rig: no sleep, nothing is saved or put back), and the host hears the same reports (R20 e).
#include "sleep_helpers.hpp"

using namespace tpp_fw_test;

namespace {

/// The scenario, written once: it asks a chip to move the distances and to run to a time (the nominal times of the alarms: 31000, 61000, ...).
template <class Chip>
void Scenario(Chip& c) {
  c.RunTo(100000);                 // three readings: Free, Free (change report at 91000)
  c.Set(true, 300);                // a vehicle arrives at the upper level
  c.RunTo(200000);                 // Occupied after three readings (181000)
  c.Set(false, 0, true);           // the lower part fails for good
  c.RunTo(600000);                 // Unknown at the tenth failure (511000)
  c.Set(false, 1500);              // and works again
  c.Set(true, 500);                // the vehicle is parked close: between the thresholds, nothing changes
  c.RunTo(1200000);                // the lower level is Free again after three readings (661000)
  c.Set(true, 1500);               // the vehicle leaves
  c.RunTo(3300000);                // the upper level is Free again (1261000); then two heartbeats, 900 s after the last report each time
}

/// A chip that keeps RAM, in the shape Scenario wants: Rig, with the distances set on the live parts and a clock that runs to a nominal time.
struct KeepsRam {
  Rig rig;
  bool Start() { return rig.Start() && rig.RunOpen(); }
  void RunTo(std::uint64_t t) { rig.RunTo(t); }
  void Set(bool upper, std::uint32_t mm, bool fails = false) {
    tpp::fw::sim::ScriptedDistance& part = upper ? rig.app.parts.upper : rig.app.parts.lower;
    if (fails) part.hold_failure();
    else part.hold(mm);
  }
  const Host& host() const { return rig.host; }
};

/// A chip that restarts at each deep sleep: SleepRig, run to a nominal time by sleeping from alarm to alarm.
struct Restarts {
  SleepRig rig;
  bool Start() { return rig.PowerOn(); }
  void RunTo(std::uint64_t t) { EXPECT_TRUE(rig.CycleTo(t)); }
  void Set(bool upper, std::uint32_t mm, bool fails = false) { rig.Set(upper, mm, fails); }
  const Host& host() const { return rig.host; }
};

}  // namespace

// (8) The same scenario without any sleep gives the same reports: the same count, in the same order, with the same reason, number, states and distances (the ages may
// differ by the second that the boots add). It is the same application source on both: the only difference is whether a deep sleep happened (1 boot against 108).
TEST(Sleep, TheSameScenarioWithoutSleepGivesTheSameReports) {
  KeepsRam awake;
  Restarts asleep;
  ASSERT_TRUE(awake.Start());
  ASSERT_TRUE(asleep.Start());
  Scenario(awake);
  Scenario(asleep);
  const Host& a = awake.host();
  const Host& s = asleep.host();
  ASSERT_EQ(a.report_count, s.report_count);
  ASSERT_EQ(a.report_count, 8u);  // the start, five changes and two heartbeats
  for (std::size_t i = 0; i < a.report_count; ++i) {
    EXPECT_EQ(a.reports[i].reason, s.reports[i].reason);
    EXPECT_EQ(a.reports[i].sequence, s.reports[i].sequence);
    EXPECT_EQ(a.reports[i].bay.upper.state, s.reports[i].bay.upper.state);
    EXPECT_EQ(a.reports[i].bay.lower.state, s.reports[i].bay.lower.state);
    EXPECT_EQ(a.reports[i].bay.upper.distance_mm, s.reports[i].bay.upper.distance_mm);
    EXPECT_EQ(a.reports[i].bay.lower.distance_mm, s.reports[i].bay.lower.distance_mm);
    const std::int64_t da = a.reports[i].bay.upper.state_age.seconds - s.reports[i].bay.upper.state_age.seconds;
    EXPECT_LE(da, 1);
    EXPECT_GE(da, -1);
  }
  EXPECT_EQ(awake.rig.runner.rounds() > 0, true);
  EXPECT_EQ(asleep.rig.boots, 108u);  // the second chip really restarted at every alarm: power on and 107 wakes; some alarms came less than 5 s after a wake, and it waited for them awake
  EXPECT_EQ(asleep.rig.napped, 4u);
  EXPECT_EQ(asleep.rig.wants, 8u);   // and it asked for the link once for each of the 8 reports, no more: the other 100 wakes had nothing to send
  EXPECT_EQ(a.opens, 1u);            // the first never closed its session
  EXPECT_EQ(asleep.host().opens, 8u);  // the second opened one for each report
}
