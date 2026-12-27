// drop_test.cpp: a full queue drops the newest change of a watched pin; the last event still tells the true level.
#include "rig.hpp"

using namespace bench_test;

namespace {
constexpr pb_size_t kChanged = tpp_firmware_v1_PublishEventRequest_pin_changed_tag;  ///< The event "pin_changed".
/// A device that watches its free pin, which is low.
std::unique_ptr<Rig> Watching() {
  auto r = Open();
  (void)r->Do(Setup(kFreePin, tpp_firmware_v1_PinMode_PIN_MODE_INPUT_PULL_DOWN));
  EXPECT_EQ(r->Do(Watch(kFreePin, true)).reply.pin_watch.status, google_rpc_Code_OK);
  return r;
}
/// The level that the last event told.
int Told(Rig& r) { return static_cast<int>(r.host.last(kChanged).event.pin_changed.level); }
}  // namespace

TEST(Drop, TheLastEventTellsTheTrueLevelAfterABurst) {
  for (int edges = 9; edges < 13; ++edges) {
    auto r = Watching();
    for (int i = 0; i < edges; ++i) (void)sim::set_input(kFreePin, (i & 1) == 0 ? 1 : 0);
    r->RunFor(1000);
    EXPECT_EQ(Told(*r), sim::level(kFreePin) != 0 ? tpp_firmware_v1_Level_LEVEL_HIGH : tpp_firmware_v1_Level_LEVEL_LOW) << edges;
  }
}

TEST(Drop, AChangeThatOtherPostsPushedOutIsTold) {
  auto r = Watching();
  while (r->runner.post(tpp::fw::Record{1, 0}).ok()) {
  }
  (void)sim::set_input(kFreePin, 1);
  r->RunFor(200);
  EXPECT_EQ(r->host.count(kChanged), 1);
  EXPECT_EQ(Told(*r), tpp_firmware_v1_Level_LEVEL_HIGH);
}

TEST(Drop, WithNoChangeTellsNothing) {
  auto r = Watching();
  while (r->runner.post(tpp::fw::Record{1, 0}).ok()) {
  }
  r->RunFor(200);
  EXPECT_EQ(r->host.count(kChanged), 0);
}
