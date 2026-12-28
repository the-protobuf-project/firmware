// secure_test.cpp: a device with encryption on (config/encryption.ini). Without encryption this file has no test. A host that has no key must get nothing. The right
// key, a wrong one and a wrong number are in secure_e2e.sh; an old recording is in the tests of the device library.
#include "rig.hpp"

#if TPP_LINK_SECURITY
namespace buildlight_test {

TEST(Encrypted, TheGeneratedFilesAskForTheProtectionWithTheNumberOfTheKey) {
  static_assert(buildlight::v1::kLimits.secure);
  const tpp::link::Config c = buildlight::v1::LinkConfig();
  ASSERT_TRUE(c.security.crypto != nullptr);
  EXPECT_EQ(c.security.key_id, 1u);
  std::uint8_t key[32];
  EXPECT_EQ(c.security.key_for(c.security.user, 1, key), TPP_LINK_OK);
  EXPECT_EQ(c.security.key_for(c.security.user, 2, key), TPP_LINK_E_NOT_FOUND);
}

TEST(Encrypted, AHostWithoutAKeyOpensNothingAndChangesNothing) {
  tpp::fw::sim::reset();
  Rig rig;
  rig.host.keyless = true;
  ASSERT_TRUE(rig.Start());
  EXPECT_FALSE(rig.RunUntil([&rig] { return rig.host.opened || rig.runner.life() == tpp::fw::Life::Running; }, 30000));
  (void)rig.host.report(kFailed, "b", rig.now);
  rig.RunFor(5000);
  EXPECT_FALSE(rig.host.answer.done && rig.host.answer.status == tpp::link::Rpc::Ok);
  EXPECT_EQ(Led(), kAlone);
}

}  // namespace buildlight_test
#endif  // TPP_LINK_SECURITY
