// retained_test.cpp: the retained block and the runner's two steps of R20 (save before a deep sleep, start from a retained block), alone, with no Link and no application.
#include <cstring>

#include "check.hpp"
#include "fw/runner.hpp"
#include "parking.hpp"

using tpp::fw::AlarmId;
using tpp::fw::RetainedBlock;
using tpp::fw::Runner;

namespace {

/// What a small application keeps (plain data).
struct Small {
  std::uint32_t count = 0;
  std::uint8_t flag = 0;
};

/// A runner and a small "application" that arms the same two alarms, in the same order, in its start hook: an alarm every 1000 ms (order 0), and one at start + 5000 (order 1).
struct Box {
  Runner runner;
  Small kept;
  AlarmId every = 0, once = 0;
  int every_ran = 0, once_ran = 0;
  explicit Box(std::size_t size = sizeof(Small)) {
    EXPECT_TRUE(runner.keep(&kept, size).ok());
    runner.on_start(tpp::fw::Hook<std::uint64_t>([this](std::uint64_t now) {
      every = runner.every(1000, [this](std::uint64_t) { ++every_ran; }).value_or(0);
      once = runner.once(now + 5000, [this](std::uint64_t) { ++once_ran; }).value_or(0);
    }));
  }
};

}  // namespace

// The block is plain bytes and small: at most 512 in all (R20 f, replaced), of which "kept" may take 128 and the copy of the settings 32. The parking sensor keeps far less.
TEST(Retained, BlockIsPlainAndSmall) {
  EXPECT_LE(sizeof(RetainedBlock), 512u);
  EXPECT_LE(sizeof(App::Kept), 128u);
  EXPECT_LE(sizeof(App::Kept), 64u);
  EXPECT_EQ(sizeof(RetainedBlock), 16u + 4 * 8 + 4 * 8 + 128 + 32);  // header, due times, periods, kept, settings
  EXPECT_LE(sizeof(parking::v1::Settings), 32u);                      // five int32: 20 bytes
}

// A block that nothing wrote, and a block with one bit changed anywhere, fail the check; the one that save_retained wrote passes.
TEST(Retained, EveryByteOfTheBlockIsChecked) {
  Box box;
  ASSERT_TRUE(box.runner.start(1000).ok());
  RetainedBlock block;
  EXPECT_FALSE(tpp::fw::retained_valid(block));  // never written
  box.runner.save_retained(block);
  EXPECT_TRUE(tpp::fw::retained_valid(block));
  for (std::size_t i = 0; i < sizeof block; ++i) {
    RetainedBlock damaged = block;
    reinterpret_cast<unsigned char*>(&damaged)[i] ^= 0x10;
    EXPECT_FALSE(tpp::fw::retained_valid(damaged));
  }
}

// At a wake an alarm armed in the start hook takes the due time of the row with its order number; "kept" is back; an alarm that was due fires right after the start.
TEST(Retained, AlarmsTakeTheDueTimesOfTheirOrderNumbers) {
  RetainedBlock block;
  {
    Box first;
    ASSERT_TRUE(first.runner.start(1000).ok());
    EXPECT_FALSE(first.runner.restored());
    first.kept.count = 77;
    first.runner.run_due(3000);  // the first alarm ran at 2000 and 3000 (a missed one is not run twice)
    EXPECT_EQ(first.every_ran, 1);
    EXPECT_EQ(first.runner.next_alarm(), 4000u);
    first.runner.save_retained(block);
  }  // everything of the first life is gone
  Box second;
  ASSERT_TRUE(second.runner.start_from(block, 4200).ok());
  EXPECT_TRUE(second.runner.restored());
  EXPECT_EQ(second.kept.count, 77u);
  EXPECT_EQ(second.runner.next_alarm(), 4000u);  // the due time of the row, not 5200 (every, from the start) nor 9200 (once)
  second.runner.run_due(4200);
  EXPECT_EQ(second.every_ran, 1);  // it was due: it ran right after the start
  EXPECT_EQ(second.once_ran, 0);
  EXPECT_EQ(second.runner.next_alarm(), 5000u);
  second.runner.run_due(6000);
  EXPECT_EQ(second.once_ran, 1);  // the once alarm had its saved due time, 6000
}

// An alarm that the application cancels and arms again in the same step keeps its place in the table (the parking sensor does it at every report).
TEST(Retained, AnAlarmArmedAgainInTheSameStepKeepsItsPlace) {
  Box box;
  ASSERT_TRUE(box.runner.start(1000).ok());
  EXPECT_TRUE(box.runner.cancel(box.once).ok());
  box.once = box.runner.once(9000, [&box](std::uint64_t) { ++box.once_ran; }).value_or(0);
  RetainedBlock block;
  box.runner.save_retained(block);
  EXPECT_EQ(block.used, 3u);
  EXPECT_EQ(block.when[1], 9000u);
  EXPECT_EQ(block.when[0], 2000u);
  EXPECT_EQ(block.period[0], 1000u);
  EXPECT_EQ(block.period[1], 0u);
}

// An alarm that runs once and arms itself again from its own call keeps its place too.
TEST(Retained, AnAlarmThatRanOnceAndArmsItselfAgainKeepsItsPlace) {
  Box box;
  ASSERT_TRUE(box.runner.start(1000).ok());
  box.runner.run_due(6000);  // the once alarm (6000) ran; Box does not arm it again
  RetainedBlock block;
  box.runner.save_retained(block);
  EXPECT_EQ(block.used, 1u);  // its row is empty: it is not armed
  Runner r;
  AlarmId id = 0;
  int ran = 0;
  r.on_start(tpp::fw::Hook<std::uint64_t>([&](std::uint64_t) { id = r.once(100, [&](std::uint64_t now) { ++ran; r.once(now + 500, [](std::uint64_t) {}); }).value_or(0); }));
  ASSERT_TRUE(r.start(0).ok());
  r.run_due(100);
  EXPECT_EQ(ran, 1);
  r.save_retained(block);
  EXPECT_EQ(block.used, 1u);
  EXPECT_EQ(block.when[0], 600u);
}

// An alarm that is cancelled and not armed again in the step, or armed outside the start hook by itself, has no row and is not kept.
TEST(Retained, AnAlarmArmedOnItsOwnLaterIsNotKept) {
  Box box;
  ASSERT_TRUE(box.runner.start(1000).ok());
  EXPECT_TRUE(box.runner.cancel(box.once).ok());
  box.runner.run_due(1500);  // the step ends: the place of the cancelled alarm is given up
  EXPECT_TRUE(box.runner.once(8000, [](std::uint64_t) {}).ok());
  RetainedBlock block;
  box.runner.save_retained(block);
  EXPECT_EQ(block.used, 1u);  // only the first
}

// A start from a block of another size of "kept" (a new version of the application) is a clean start: kept is zero and no due time is taken.
TEST(Retained, KeptOfAnotherSizeIsACleanStart) {
  RetainedBlock block;
  {
    Box first;
    ASSERT_TRUE(first.runner.start(1000).ok());
    first.kept.count = 5;
    first.runner.save_retained(block);
  }
  Box second(sizeof(std::uint32_t));
  second.kept.count = 9;
  ASSERT_TRUE(second.runner.start_from(block, 1500).ok());
  EXPECT_FALSE(second.runner.restored());
  EXPECT_EQ(second.kept.count, 0u);
  EXPECT_EQ(second.runner.next_alarm(), 2500u);  // from this start
}

// keep() refuses what R20 a forbids: nothing, more than 128 bytes, no place.
TEST(Retained, KeepRefusesABadSize) {
  Runner r;
  unsigned char bytes[200] = {};
  EXPECT_FALSE(r.keep(bytes, 0).ok());
  EXPECT_FALSE(r.keep(bytes, 129).ok());
  EXPECT_FALSE(r.keep(nullptr, 4).ok());
  EXPECT_TRUE(r.keep(bytes, 128).ok());
}

// A start at power on makes kept zero, whatever was in it.
TEST(Retained, PowerOnMakesKeptZero) {
  Box box;
  box.kept.count = 1234;
  box.kept.flag = 9;
  ASSERT_TRUE(box.runner.start(1000).ok());
  EXPECT_EQ(box.kept.count, 0u);
  EXPECT_EQ(box.kept.flag, 0u);
}
