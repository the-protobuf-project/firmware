// runner_link_test.cpp: the runner's part of R21 and R20 h, alone, with no Link session and no application: the wish for a link, the wait that ends, and the settings copy.
#include "check.hpp"
#include "fw/runner.hpp"

using tpp::fw::LinkWant;
using tpp::fw::RetainedBlock;
using tpp::fw::Runner;

namespace {

/// A small set of settings, plain data.
struct Two {
  std::int32_t a = 5, b = 6;
};

}  // namespace

// On a chip that keeps a session open (the default), want_link does nothing and nothing keeps the chip awake: the same source runs there (R21 e).
TEST(Link, WantLinkDoesNothingWhereTheSessionStands) {
  Runner r;
  ASSERT_TRUE(r.start(1000).ok());
  r.want_link();
  EXPECT_FALSE(r.link_wanted());
  EXPECT_EQ(r.awake_until(), 0u);
  r.run_due(60000);
  EXPECT_FALSE(r.link_wanted());
}

// On demand, want_link asks for the transport and keeps the chip awake for the wait, and not a millisecond longer when no session opens; asking again later works.
TEST(Link, WaitEndsWhenNoSessionOpens) {
  Runner r;
  r.link_on_demand(true);
  ASSERT_TRUE(r.start(1000).ok());
  EXPECT_FALSE(r.link_wanted());
  r.run_due(2000);
  r.want_link();
  EXPECT_TRUE(r.link_wanted());
  EXPECT_EQ(r.awake_until(), 2000 + LinkWant::kWaitMs);
  r.want_link();  // asking twice changes nothing
  EXPECT_EQ(r.awake_until(), 2000 + LinkWant::kWaitMs);
  EXPECT_EQ(r.run_due(2000 + LinkWant::kWaitMs - 1), 2000 + LinkWant::kWaitMs);  // it comes back at the end of the wait
  EXPECT_TRUE(r.link_wanted());
  r.run_due(2000 + LinkWant::kWaitMs);
  EXPECT_FALSE(r.link_wanted());
  EXPECT_EQ(r.awake_until(), 0u);
  r.run_due(9000);
  r.want_link();  // the next report asks again
  EXPECT_EQ(r.awake_until(), 9000 + LinkWant::kWaitMs);
}

// The settings copy: saved with the block, put back before the start hook, and a block with another size of settings is a clean start (the settings keep what the application made).
TEST(Retained, SettingsCopyComesBack) {
  RetainedBlock block;
  {
    Runner first;
    Two settings;
    ASSERT_TRUE(first.keep_settings(&settings, sizeof settings).ok());
    ASSERT_TRUE(first.start(1000).ok());
    settings.b = 99;  // a setting_write
    first.save_retained(block);
  }
  EXPECT_EQ(block.settings_size, sizeof(Two));
  Runner second;
  Two settings;  // the defaults, as the constructor of the application made them
  ASSERT_TRUE(second.keep_settings(&settings, sizeof settings).ok());
  std::int32_t at_start = 0;
  second.on_start(tpp::fw::Hook<std::uint64_t>([&](std::uint64_t) { at_start = settings.b; }));
  ASSERT_TRUE(second.start_from(block, 2000).ok());
  EXPECT_TRUE(second.restored());
  EXPECT_EQ(settings.b, 99);
  EXPECT_EQ(at_start, 99);  // already there when started() runs
  Runner third;
  std::int32_t one = 7;
  ASSERT_TRUE(third.keep_settings(&one, sizeof one).ok());
  ASSERT_TRUE(third.start_from(block, 2000).ok());
  EXPECT_FALSE(third.restored());
  EXPECT_EQ(one, 7);
}

// keep_settings refuses what the block cannot hold: nothing, more than 32 bytes, no place.
TEST(Retained, KeepSettingsRefusesABadSize) {
  Runner r;
  unsigned char bytes[64] = {};
  EXPECT_FALSE(r.keep_settings(bytes, 0).ok());
  EXPECT_FALSE(r.keep_settings(bytes, 33).ok());
  EXPECT_FALSE(r.keep_settings(nullptr, 4).ok());
  EXPECT_TRUE(r.keep_settings(bytes, 32).ok());
}
