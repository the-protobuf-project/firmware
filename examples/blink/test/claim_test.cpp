// claim_test.cpp: the same owner's App with the claim on: the base that the plugin writes for "claim: reset_button" (plugin/testdata/claim), over Blink's real table. A new device
// waits with the LED at its safe level until a host sends the command claim (id 32, member 18); holding the button gives the claim up.
#include "rig.hpp"
#include "tpp/hw_sim_store.hpp"

using blink_test::LedLit;
using blink_test::Raw;
using blink_test::Rig;
using tpp::fw::Life;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
constexpr std::uint32_t kButtonPin = ::blink::kWiring[1].pin;  ///< The pin of the part "reset_button", to ground.

/// Sends the claim and waits: the status inside the reply (google.rpc.Code), or 100 when the call failed.
int Claim(Rig& r) {
  constexpr tpp::link::Method<Raw, Raw> kExecuteCommand{.id = 32, .channel = 2};
  bool done = false;
  int status = 100;
  auto call = r.host.conn()->call(kExecuteCommand, Raw{3, {0x92, 0x01, 0x00}}, 5000, [&done, &status](const tpp::link::Outcome<Raw>& o) {
    done = true;
    if (o.status == Rpc::Ok && o.value.size >= 3 && o.value.data[0] == 0x92 && o.value.data[1] == 0x01) status = o.value.size > 4 ? o.value.data[4] : 0;
  }, r.now);
  return call.ok() && r.RunUntil([&done] { return done; }) ? status : 100;
}
}  // namespace

TEST(BlinkClaim, WaitsForTheClaimThenRunsAndGivesItUpWhenTheButtonIsHeld) {
  sim::reset();
  sim::set_input(kButtonPin, 1);
  {
    Rig r;
    ASSERT_TRUE(r.Start());
    ASSERT_TRUE(r.RunUntil([&r] { return r.host.opened; }));
    r.RunFor(20);
    EXPECT_EQ(r.runner.life(), Life::Unclaimed);
    ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
    ASSERT_TRUE(r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, Rpc::FailedPrecondition);
    EXPECT_FALSE(LedLit());
    EXPECT_EQ(Claim(r), 0);
    r.RunFor(5);
    ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
    ASSERT_TRUE(r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, Rpc::Ok);
    EXPECT_TRUE(LedLit());
    EXPECT_EQ(Claim(r), 6);  // ALREADY_EXISTS
  }
  sim::power_loss();
  {
    Rig r;
    ASSERT_TRUE(r.Start() && r.RunOpen());  // claimed still
    sim::set_input(kButtonPin, 0);
    r.RunFor(5100);
    EXPECT_EQ(sim::restart_requests(), 1u);
  }
  sim::warm_restart();
  Rig r;
  ASSERT_TRUE(r.Start());
  EXPECT_EQ(r.runner.life(), Life::Unclaimed);
}
