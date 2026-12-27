// allowed_test.cpp: settings_allowed() of the App: a combination it refuses is not written, and one that the store has is not used. C++ only, so dial-c does not run it.
#include "rig.hpp"

using namespace dial_test;
namespace setting = dial::setting;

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
