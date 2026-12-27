// small_test.cpp: what only a C app has: a method left out of the table, the optional functions, and a status returned as a number. The rest of the behaviour is
// tested by the test program of ../blink, which runs on app/app.c too.
#include "rig.hpp"
#include "small_app.h"

using blink_test::Raw;
using blink_test::Rig;
using tpp::link::Rpc;
namespace sim = tpp::fw::sim;

namespace {
/// A rig on a new chip with the session open; the counts start at zero.
struct Open : Rig {
  /// Starts and opens; false when it did not.
  bool Go() {
    sim::reset();
    small = small_seen{};
    return Start() && RunOpen();
  }
};
}  // namespace

TEST(Small, AMethodLeftOutIsNotImplementedWhateverTheRequest) {
  Open r;
  ASSERT_TRUE(r.Go());
  const std::size_t actions = sim::action_count();
  ASSERT_TRUE(r.host.switch_led(true, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  ASSERT_TRUE(r.host.switch_named("lamp", r.now).ok());  // not InvalidArgument: nothing looks at the request
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  ASSERT_TRUE(r.host.call_raw(Raw{2, {0xFF, 0xFF}}, r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);
  EXPECT_EQ(sim::action_count(), actions);
  ASSERT_TRUE(r.host.get_led(r.now).ok());  // the method beside it is served
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
}

TEST(Small, TheNumberAHandlerReturnsIsTheStatusOfTheCall) {
  Open r;
  ASSERT_TRUE(r.Go());
  const struct { std::int32_t answer; Rpc seen; } cases[] = {{TPP_LINK_STATUS_FAILED_PRECONDITION, Rpc::FailedPrecondition}, {TPP_LINK_E_IO, Rpc::Internal}, {0, Rpc::Ok}};
  for (const auto& c : cases) {
    small.answer = c.answer;
    ASSERT_TRUE(r.host.get_led(r.now).ok());
    ASSERT_TRUE(r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, c.seen);
  }
}

TEST(Small, TheOptionalFunctionsRunWithTheRunnerThere) {
  Open r;
  ASSERT_TRUE(r.Go());
  EXPECT_EQ(small.started, 1);
  EXPECT_EQ(small.up, 1);
  EXPECT_EQ(small.lost, 0);
  const std::uint32_t before = small.alarms;
  r.RunFor(100);
  EXPECT_EQ(small.alarms - before, 10u);
  r.host.Close();
  EXPECT_TRUE(r.RunUntil([] { return small.lost == 1; }, 60000));
}
