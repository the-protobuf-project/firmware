// claim_rig.hpp: the device of the other tests with the claim turned on.
#ifndef BENCH_TEST_CLAIM_RIG_HPP_
#define BENCH_TEST_CLAIM_RIG_HPP_

#include "rig.hpp"
#include "tpp/hw_sim_store.hpp"

namespace bench_test {

inline constexpr std::uint32_t kButtonPin = 5;  ///< A free pin of the board: the button that gives the claim up.
inline constexpr pb_size_t kClaimTag = tpp_firmware_v1_ExecuteCommandRequest_claim_tag;        ///< The command claim.
inline constexpr pb_size_t kDescribeTag = tpp_firmware_v1_ExecuteCommandRequest_describe_tag;  ///< The command describe.

/// The device of the other tests with the claim turned on, as the generated base does it for the line "claim:".
struct Owned {
  tpp::fw::Store store;                                                                                        ///< The store.
  tpp::fw::Button button{tpp::fw::Wire{"key", kButtonPin, tpp::fw::Role::Input, tpp::fw::Active::Low, 0, false}};  ///< The button.
  tpp::fw::Claim claim{store, button};                                                                         ///< The claim.
  Rig rig;                                                                                                     ///< The device and the host; it goes first.
  /// Starts it and opens the session.
  explicit Owned(tpp::fw::Reach reach = tpp::fw::Reach::Cable) {
    EXPECT_TRUE(sim::set_input(kButtonPin, 1));
    EXPECT_TRUE(rig.runner.add(button).ok());
    rig.runner.claim_by(claim);
    rig.app.device.claim_by(claim);
    EXPECT_TRUE(rig.Start(reach));
    EXPECT_TRUE(rig.RunOpen());
  }
  /// Sends a command and gives the status of the call.
  int Status(const Request& q) {
    EXPECT_TRUE(rig.host.send(q, rig.now).ok());
    EXPECT_TRUE(rig.RunUntil([&] { return rig.host.answer.done; }));
    return static_cast<int>(rig.host.answer.status);
  }
};

}  // namespace bench_test

#endif  // BENCH_TEST_CLAIM_RIG_HPP_
