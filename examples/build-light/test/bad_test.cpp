// bad_test.cpp: reports that must not work, and what each of them does to the light: nothing.
#include "rig.hpp"

using namespace buildlight_test;
using tpp::link::Rpc;
using tpp::link::Status;
namespace sim = tpp::fw::sim;

namespace {
/// A report as bytes: the name "light", the phase as one byte, a build of the given length.
Raw Request(std::uint8_t phase, std::uint8_t build) {
  Raw raw{9, {0x0A, 5, 'l', 'i', 'g', 'h', 't', 0x10, phase}};
  if (build == 0) return raw;
  raw.data[raw.size++] = 0x1A;
  raw.data[raw.size++] = build;
  for (std::uint8_t i = 0; i < build; ++i) raw.data[raw.size++] = 'b';
  return raw;
}
/// An open rig whose light is green.
struct Green : Rig {
  /// Gets there; false when it did not.
  bool Go() {
    sim::reset();
    return Start() && RunOpen() && Report(kPassed, "good");
  }
  /// True when the light is as it was: green, and it says so.
  bool Untouched() {
    RunFor(1100);
    return Led() == kGreen && host.get(now).ok() && RunAnswer() && host.answer.light.phase == kPassed && std::strcmp(host.answer.light.build, "good") == 0;
  }
};
}  // namespace

TEST(Bad, TheRawBytesOfAGoodReportWork) {  // the control of the tests below
  Green r;
  ASSERT_TRUE(r.Go());
  ASSERT_TRUE(r.host.report_raw(Request(3, 32), r.now).ok() && r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  r.RunFor(1100);
  EXPECT_EQ(Led(), kRed);
}

TEST(Bad, APhaseThatIsNotOneIsRefused) {
  Green r;
  ASSERT_TRUE(r.Go());
  for (const std::uint8_t phase : {std::uint8_t{0}, std::uint8_t{5}, std::uint8_t{7}, std::uint8_t{99}, std::uint8_t{127}}) {
    ASSERT_TRUE(r.host.report_raw(Request(phase, 0), r.now).ok() && r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument) << int{phase};
    EXPECT_TRUE(r.Untouched());
  }
  Raw none{7, {0x0A, 5, 'l', 'i', 'g', 'h', 't'}};  // no phase at all
  ASSERT_TRUE(r.host.report_raw(none, r.now).ok() && r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument);
  EXPECT_TRUE(r.Untouched());
}

TEST(Bad, AnotherNameIsRefused) {
  Green r;
  ASSERT_TRUE(r.Go());
  for (const char* name : {"", "lamp", "lights", "lightsss"}) {
    ASSERT_TRUE(r.host.report(kFailed, "", r.now, name).ok() && r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument) << name;
    EXPECT_TRUE(r.Untouched());
  }
}

TEST(Bad, ABuildNameThatIsTooLongIsRefused) {
  Green r;
  ASSERT_TRUE(r.Go());
  ASSERT_TRUE(r.host.report_raw(Request(3, 33), r.now).ok() && r.RunAnswer());  // one byte more than the proto allows
  EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument);
  EXPECT_TRUE(r.Untouched());
  EXPECT_EQ(r.host.report_raw(Request(3, 50), r.now), Status::TooLarge);  // more than the device said it takes: it is not even sent
  EXPECT_TRUE(r.Untouched());
}

TEST(Bad, BytesThatAreNoReportAreRefused) {
  Green r;
  ASSERT_TRUE(r.Go());
  for (const Raw& raw : {Raw{3, {0x0A, 0x7F, 'l'}}, Raw{6, {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF}}, Raw{0, {}}}) {
    ASSERT_TRUE(r.host.report_raw(raw, r.now).ok() && r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument);
    EXPECT_TRUE(r.Untouched());
  }
}
