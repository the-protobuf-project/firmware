// bad_test.cpp: commands that must not work, and what each of them does to the device: nothing. Each test says what refused it, measured on the link and on the pin.
#include "rig.hpp"

using blink_test::CountersOf;
using blink_test::kLedPin;
using blink_test::Raw;
using blink_test::Rig;
using tpp::link::Rpc;
using tpp::link::Status;
namespace sim = tpp::fw::sim;

namespace {
/// A Raw of the bytes.
template <std::size_t N>
Raw Bytes(const std::uint8_t (&b)[N]) {
  Raw raw;
  raw.size = static_cast<std::uint8_t>(N);
  for (std::size_t i = 0; i < N; ++i) raw.data[i] = b[i];
  return raw;
}
/// An open rig with the LED off.
struct Open : Rig {
  /// Starts and opens the session; false when it did not.
  bool Go() { return Start() && RunOpen(); }
  /// True when the device still answers GetLed with Ok: it is alive and nothing broke.
  bool Alive() {
    return host.get_led(now).ok() && RunAnswer() && host.answer.status == Rpc::Ok;
  }
};
}  // namespace

TEST(Bad, TheRawBytesOfAGoodRequestWork) {  // the control of the tests below: a request made by hand is accepted
  sim::reset();
  Open r;
  ASSERT_TRUE(r.Go());
  const std::uint8_t good[] = {0x0A, 0x03, 'l', 'e', 'd', 0x10, 0x01};
  ASSERT_TRUE(r.host.call_raw(Bytes(good), r.now).ok());
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Ok);
  EXPECT_EQ(sim::level(kLedPin), 1);
}

TEST(Bad, AnIdThatIsNotInTheTableIsRefusedBeforeAnythingIsSent) {
  sim::reset();
  Open r;
  ASSERT_TRUE(r.Go());
  const std::size_t actions = sim::action_count();
  const auto before = CountersOf(r.host.conn());
  EXPECT_EQ(r.host.call_unknown_id(r.now), Status::UnknownId);
  r.RunFor(100);
  EXPECT_EQ(CountersOf(r.host.conn()).packets_out, before.packets_out);  // nothing left the host
  EXPECT_EQ(sim::action_count(), actions);
  EXPECT_TRUE(r.Alive());
}

TEST(Bad, APayloadThatIsTooLongIsRefusedByLinkAndNeverReachesTheDevice) {
  sim::reset();
  Open r;
  ASSERT_TRUE(r.Go());
  const std::size_t actions = sim::action_count();
  const std::uint8_t twelve[12] = {0x0A, 0x03, 'l', 'e', 'd', 0x10, 0x01, 0, 0, 0, 0, 0};  // the largest message the device announced
  const std::uint8_t thirteen[13] = {0x0A, 0x03, 'l', 'e', 'd', 0x10, 0x01, 0, 0, 0, 0, 0, 0};
  const auto before = CountersOf(r.device);
  EXPECT_EQ(r.host.call_raw(Bytes(thirteen), r.now), Status::TooLarge);  // one byte more than the device said it takes
  r.RunFor(200);
  EXPECT_EQ(CountersOf(r.device).packets_in, before.packets_in);  // nothing arrived
  EXPECT_EQ(sim::action_count(), actions);
  ASSERT_TRUE(r.host.call_raw(Bytes(twelve), r.now).ok());  // and the largest that fits is let through (zero bytes are not a field: the device refuses them)
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument);  // it arrived (12 bytes), and the device refused it: a zero byte is no field
  EXPECT_EQ(r.runner.life(), tpp::fw::Life::Running);
  EXPECT_TRUE(r.Alive());
}

TEST(Bad, BytesThatAreNotTheRequestAreRefusedAndTheMethodDoesNotRun) {
  sim::reset();
  Open r;
  ASSERT_TRUE(r.Go());
  const std::size_t actions = sim::action_count();
  const std::uint8_t cut[] = {0x0A, 0x7F, 'l'};                            // a name that claims 127 bytes and has 1
  const std::uint8_t noise[] = {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF};      // not a field at all
  const std::uint8_t nine[] = {0x0A, 0x09, 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'};  // valid protobuf, a name over the 8 bytes of the proto
  for (const Raw& bad : {Bytes(cut), Bytes(noise), Bytes(nine)}) {
    ASSERT_TRUE(r.host.call_raw(bad, r.now).ok());
    ASSERT_TRUE(r.RunAnswer());
    EXPECT_EQ(r.host.answer.status, Rpc::InvalidArgument);
    EXPECT_EQ(sim::action_count(), actions);  // SwitchLed did not run: no pin was written
    EXPECT_EQ(sim::level(kLedPin), 0);
  }
  EXPECT_TRUE(r.Alive());
}

TEST(Bad, TheStandardServiceThisBuildDoesNotHaveIsAnsweredNotImplementedAndTouchesNothing) {
  sim::reset();
  Open r;
  ASSERT_TRUE(r.Go());
  const std::size_t actions = sim::action_count();
  ASSERT_TRUE(r.host.call_standard(r.now).ok());  // row 32, tpp.firmware.v1.Device.ExecuteCommand: in the table, with no handler
  ASSERT_TRUE(r.RunAnswer());
  EXPECT_EQ(r.host.answer.status, Rpc::Unimplemented);  // measured: this is what the host sees
  EXPECT_EQ(sim::action_count(), actions);
  EXPECT_EQ(sim::level(kLedPin), 0);
  EXPECT_TRUE(r.Alive());
}
