// light_test.cpp: the application's own service answers beside the updates, on the same link; the device then runs another version. The host is Link's generated C++.
#include <cstring>

#include "fake_board.hpp"
#include "gtest/gtest.h"
#include "link/drivers/memory/memory.hpp"
#include "otalight/v1/OtaLightHost.service.hpp"
#include "tpp/hw_sim.hpp"

using namespace ota_test;
namespace hl = otalight::v1::host_link;

namespace {
/// The host's link: the same table as the device.
constexpr tpp::link::Limits kHost{.max_packet = 244, .mtu = 244, .channels = otalight_host_table::kChannelsNeeded, .max_message = otalight_host_table::kMaxMessage,
                                  .rx_slots = 2, .tx_slots = 2, .max_calls = 2, .handlers = otalight_host_table::kHandlersNeeded, .stream = true, .stream_window = 2};

/// The board with one version, and a computer that knows the light's own service.
struct Pair {
  tpp::link::memory::Wire<244, 16> wire{TPP_LINK_T_ORDERED};  ///< The wire.
  FakeBoard board{[](void* u, otalight::LinkStore& s) { return tpp::link::memory::Use(s, static_cast<Pair*>(u)->wire.a(), otalight::LinkConfig()); }, nullptr, this};  ///< The board.
  tpp::link::Storage<kHost> store;                            ///< The memory of the host.
  tpp::link::Connection conn;                                 ///< The host's link.
  std::uint64_t now = 1000;                                   ///< The clock.

  /// Flashes the version, opens the link and asks for the light. False when it did not answer with Ok.
  bool Light(int version, const char* name, otalight::v1::Light* light, tpp::link::Rpc* status) {
    if (!board.Flash(MakeImage(version), now)) return false;
    auto made = tpp::link::memory::Use(store, wire.b(), {.names = otalight_host_table::kNames, .schema_digest = otalight_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}});
    if (!made) return false;
    conn = made.value();
    bool open = false, done = false;
    conn->on_event([&open](const tpp::link::Event& e) { open = open || e.code == tpp::link::Ev::Open; });
    const auto service = hl::OtaLight::Use(conn, hl::OtaLight::Codecs{});
    if (!service.status().ok() || !Run(open)) return false;
    otalight::v1::GetLightRequest request = otalight_v1_GetLightRequest_init_zero;
    std::strncpy(request.name, name, sizeof request.name - 1);
    auto call = service.GetLight().Call(request, [&](const tpp::link::Outcome<otalight::v1::Light>& o) { done = true, *status = o.status, *light = o.value; }, now);
    return call.ok() && Run(done);
  }
  /// Runs both ends until flag is true, for at most five seconds.
  bool Run(const bool& flag) {
    for (int i = 0; i < 5000 && !flag; ++i, ++now) board.Round(now), conn.pump(now);
    return flag;
  }
  /// Closes the host's end before the wire goes.
  ~Pair() { conn.close(); }
};
}  // namespace

TEST(Light, EachVersionSaysWhichOneItIsBesideTheUpdates) {
  for (int version = 1; version <= 3; ++version) {
    Pair p;
    otalight::v1::Light light = otalight_v1_Light_init_zero;
    tpp::link::Rpc status = tpp::link::Rpc::Unavailable;
    ASSERT_TRUE(p.Light(version, "light", &light, &status));
    EXPECT_EQ(status, tpp::link::Rpc::Ok);
    EXPECT_STREQ(light.name, "light");
    EXPECT_STREQ(light.firmware_version, kPrograms[version - 1].version);
    EXPECT_EQ(light.color, kPrograms[version - 1].color);
    EXPECT_EQ(p.board.status().running.major, version);  // the update core is there too, and agrees
    const bool never = false;
    (void)p.Run(never);
    EXPECT_NE(tpp::fw::sim::rgb(otalight::kWiring[0].pin), 0u);  // and the LED shines
  }
}

TEST(Light, AnotherNameIsRefused) {
  Pair p;
  otalight::v1::Light light = otalight_v1_Light_init_zero;
  tpp::link::Rpc status = tpp::link::Rpc::Ok;
  ASSERT_TRUE(p.Light(1, "lamp", &light, &status));
  EXPECT_EQ(status, tpp::link::Rpc::InvalidArgument);
}
