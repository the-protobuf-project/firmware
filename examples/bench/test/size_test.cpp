// size_test.cpp: a request and an answer of the largest size cross the wire.
#include "rig.hpp"

using namespace bench_test;

TEST(Size, TheLargestRequestArrivesAndTheDeviceAnswers) {
  auto r = Open();
  static_assert(bench_table::kMaxMessage == sizeof(Raw::data), "the largest message");
  Raw raw;
  raw.size = sizeof raw.data;
  const std::uint8_t head[] = {0xFA, 0x01, 0xEC, 0x01};  // member 31, which nobody knows, with 236 bytes
  for (std::size_t i = 0; i < sizeof raw.data; ++i) raw.data[i] = i < sizeof head ? head[i] : 0xFF;
  ASSERT_TRUE(r->host.send_raw(raw, r->now).ok());
  ASSERT_TRUE(r->RunUntil([&] { return r->host.answer.done; }));
  EXPECT_EQ(r->host.answer.status, tpp::link::Rpc::Ok);
  EXPECT_EQ(r->host.answer.value.which_reply, tpp_firmware_v1_ExecuteCommandResponse_unknown_tag);
}
