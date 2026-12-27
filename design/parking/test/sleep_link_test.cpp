// sleep_link_test.cpp: the session on demand (R21). At a wake the measuring alarm runs before any session is open; the application keeps the report it owes and asks for the
// link; the host, as a gateway, connects after that. Times are the test's clock: the chip wakes 100 ms after its alarm, the gateway answers 100 ms after the ask.
#include "sleep_helpers.hpp"

using namespace tpp_fw_test;

// (a) A change found at a wake is reported when the session opens, once: the alarm that found it ran with no session, the report was owed in "kept", and the number was
// taken only when it was sent, so the host sees no gap. (In the scratch try of the first round, 6 wakes gave 1 report.)
TEST(Link, ChangeFoundAtAWakeIsReportedWhenTheSessionOpens) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  ASSERT_EQ(r.host.opens, 2u);  // the start report and the first change each opened a session
  r.Set(true, 300);
  ASSERT_TRUE(r.Cycle());
  ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.opens, 2u);  // two readings of three: the device asked for no link
  ASSERT_TRUE(r.Cycle());       // the third reading is in this wake: the alarm runs at once, the report goes when the host has connected
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 2).sequence, 3);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateOccupied);
  EXPECT_GE(r.host.heard_at[2], r.woke_at.back() + Gateway::kConnectMs);  // not before the host connected
  EXPECT_EQ(r.app().kept.owed, pv::kReasonNone);                          // paid
  EXPECT_EQ(r.app().kept.sequence, 3);
  EXPECT_EQ(r.host.opens, 3u);
  for (int i = 0; i < 5; ++i) ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.report_count, 3u);  // once
  EXPECT_EQ(r.host.opens, 3u);
  EXPECT_TRUE(NumbersGoOn(r));
}

// (b) With no change over many wakes the device never asks for the link, so the radio stays off, until the heartbeat: then it asks once.
TEST(Link, RadioStaysOffWithoutAChangeUntilTheHeartbeat) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  const std::size_t wants = r.wants;
  const std::uint64_t radio = r.link_ms;
  const std::uint32_t moves[] = {1400, 1300, 950, 1200, 800, 1000};
  for (int i = 0; i < 25; ++i) {
    r.Set(true, moves[i % 6]);
    r.Set(false, moves[(i + 3) % 6]);
    ASSERT_TRUE(r.Cycle());
    ASSERT_EQ(r.packets_out(), 0u);  // the link of this wake sent nothing: its transport was never started
  }
  EXPECT_EQ(r.wants, wants);      // no ask in 25 wakes
  EXPECT_EQ(r.link_ms, radio);    // so no millisecond of radio
  EXPECT_EQ(r.gateway.connects(), wants);
  ASSERT_TRUE(r.CycleTo(kHeartbeat + 2000));
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonHeartbeat);
  EXPECT_EQ(r.wants, wants + 1);  // the heartbeat asked once
  EXPECT_LT(r.link_ms - radio, 1500u);  // and the radio was on for about 0.8 s
  EXPECT_TRUE(NumbersGoOn(r));
}

// (c) No gateway: the wait ends after LinkWant::kWaitMs and the device sleeps; the report is still owed after the sleep, tried again at each wake, and goes out once at
// the next chance, with the number 1 (nothing was used up by the failed tries).
TEST(Link, NoGatewayTheWaitEndsAndTheReportIsStillOwed) {
  SleepRig r;
  r.gateway.present = false;
  ASSERT_TRUE(r.PowerOn());
  EXPECT_EQ(r.now, 1000 + tpp::fw::LinkWant::kWaitMs);  // it waited for the session, and not longer
  EXPECT_FALSE(r.runner().link_wanted());               // then gave up: the radio is off
  EXPECT_EQ(r.link_ms, tpp::fw::LinkWant::kWaitMs);
  EXPECT_EQ(r.host.report_count, 0u);
  EXPECT_EQ(r.app().kept.owed, pv::kReasonStart);
  EXPECT_EQ(r.app().kept.sequence, 0);
  ASSERT_TRUE(r.Cycle());  // it sleeps and wakes: the debt is in the retained block
  EXPECT_TRUE(r.runner().restored());
  EXPECT_EQ(r.app().kept.owed, pv::kReasonStart);
  EXPECT_EQ(r.wants, 2u);  // and it asked again at the wake
  EXPECT_EQ(r.host.report_count, 0u);
  r.gateway.present = true;  // the gateway is back
  ASSERT_TRUE(r.Cycle());
  ASSERT_EQ(r.host.report_count, 1u);
  EXPECT_EQ(Report(r, 0).reason, pv::kReasonStart);
  EXPECT_EQ(Report(r, 0).sequence, 1);
  EXPECT_EQ(r.app().kept.owed, pv::kReasonNone);
  for (int i = 0; i < 3; ++i) ASSERT_TRUE(r.Cycle());
  EXPECT_EQ(r.host.report_count, 2u);  // the start report was not sent again; the change came after it
  EXPECT_EQ(Report(r, 1).reason, pv::kReasonChange);
  EXPECT_TRUE(NumbersGoOn(r));
}

// (d) A change and a heartbeat are owed at once (no gateway for a long time): one report goes, with the reason that ranks higher, change over heartbeat; the number is one.
TEST(Link, TwoDebtsAreOneReportWithTheHigherReason) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.gateway.present = false;
  r.Set(true, 300);
  ASSERT_TRUE(r.CycleTo(91100 + 3 * kPeriod));  // the change is found, and nobody hears it
  EXPECT_EQ(r.app().kept.owed, pv::kReasonChange);
  ASSERT_TRUE(r.CycleTo(kHeartbeat + 2000));    // the heartbeat falls due: the change is still the reason
  EXPECT_EQ(r.app().kept.owed, pv::kReasonChange);
  EXPECT_EQ(r.host.report_count, 2u);
  r.gateway.present = true;
  ASSERT_TRUE(r.Cycle());
  ASSERT_EQ(r.host.report_count, 3u);
  EXPECT_EQ(Report(r, 2).reason, pv::kReasonChange);
  EXPECT_EQ(Report(r, 2).sequence, 3);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateOccupied);
  EXPECT_TRUE(NumbersGoOn(r));
}

// (e) A chip that stays awake (an interval under 5 s never sleeps deep) opens a new session on the same wire for each report: the second one is a new handshake, and works.
TEST(Link, ASecondSessionInTheSameWake) {
  SleepRig r;
  ASSERT_TRUE(SettledAsleep(r));
  r.app().settings.measure_interval_s = 2;
  r.app().settings.confirm_count = 1;
  r.app().settings_changed();
  const std::size_t boots = r.boots;
  r.Set(true, 300);
  r.RunTo(r.now + 4000);
  EXPECT_TRUE(r.Settle());
  r.Set(false, 300);
  r.RunTo(r.now + 4000);
  EXPECT_TRUE(r.Settle());
  EXPECT_EQ(r.boots, boots);  // no sleep
  ASSERT_EQ(r.host.report_count, 4u);
  EXPECT_EQ(Report(r, 2).bay.upper.state, pv::kStateOccupied);
  EXPECT_EQ(Report(r, 3).bay.lower.state, pv::kStateOccupied);
  EXPECT_EQ(r.host.opens, 4u);  // power on, the first change, and two more sessions in this wake
  EXPECT_TRUE(NumbersGoOn(r));
}
