// refuse_test.cpp: releases that must not be installed. After each of them the program that ran still runs, and its slot was not touched.
#include <algorithm>
#include <cstring>

#include "rig.hpp"
#include "sign.h"

using namespace ota_test;

namespace {
const auto kV1 = MakeImage(1), kV2 = MakeImage(2);
/// Sends a release that must end with outcome and reason, and looks at the board.
void Expect(const std::vector<std::uint8_t>& image, const ota_release& release, std::uint32_t outcome, std::uint32_t reason) {
  Rig r;
  ASSERT_TRUE(r.Go());
  const auto rec = r.Send(image, release, TPP_UPDATES_IN_TRIAL_CONFIRM);
  EXPECT_EQ(rec.outcome, outcome);
  EXPECT_EQ(rec.outcome_reason, reason);
  EXPECT_EQ(r.board.program(), 1);
  EXPECT_EQ(r.board.starts(), 1);  // no restart
  EXPECT_EQ(std::memcmp(r.board.fakes().slots.mem, kV1.data(), kV1.size()), 0);
  const auto st = r.Ask();
  EXPECT_EQ(st.running.major, 1);
  EXPECT_EQ(st.running_confirmed, 1u);
}
/// A refusal of the offer: no byte of the image is sent.
void ExpectRefused(const ota_release& release, std::uint32_t reason) { Expect(kV2, release, TPP_UPDATES_OUTCOME_REFUSED, reason); }
}  // namespace

TEST(Refuse, AWrongSignature) {
  auto release = Sign(kV2);
  release.signature[40] ^= 1;
  ExpectRefused(release, TPP_UPDATES_REASON_BAD_SIGNATURE);
}

TEST(Refuse, AReleaseThatWasChangedAfterItWasSigned) {
  auto release = Sign(kV2);
  release.says.version.minor = 9;
  ASSERT_EQ(tpp_updates_manifest_write(&release.says, release.body), TPP_UPDATES_OK);
  ExpectRefused(release, TPP_UPDATES_REASON_BAD_SIGNATURE);
}

TEST(Refuse, TheKeyOfSomebodyElse) {
  auto release = Sign(kV2);
  std::uint8_t other[OTA_PRIVATE_KEY_BYTES] = {0};
  other[31] = 5;
  ASSERT_EQ(ota_sign(other, release.body, sizeof release.body, release.signature), 0);
  ExpectRefused(release, TPP_UPDATES_REASON_BAD_SIGNATURE);
}

TEST(Refuse, AKeyThatTheDeviceDoesNotKnow) { ExpectRefused(Sign(kV2, {.key_id = 99}), TPP_UPDATES_REASON_UNKNOWN_KEY); }

TEST(Refuse, AnotherProduct) { ExpectRefused(Sign(kV2, {.product = "otherlamp-esp323"}), TPP_UPDATES_REASON_WRONG_PRODUCT); }

TEST(Refuse, AnotherRevisionOfTheBoard) { ExpectRefused(Sign(kV2, {.hw_mask = 2}), TPP_UPDATES_REASON_WRONG_HARDWARE); }

TEST(Refuse, AnOlderVersion) {
  const auto old = MakeImage(0);
  Expect(old, Sign(old), TPP_UPDATES_OUTCOME_REFUSED, TPP_UPDATES_REASON_DOWNGRADE);
}

TEST(Refuse, AnImageThatIsLargerThanTheSlot) {
  const auto large = MakeImage(2, FakeBoard::kSlot + 16);
  Expect(large, Sign(large), TPP_UPDATES_OUTCOME_REFUSED, TPP_UPDATES_REASON_TOO_LARGE);
}

TEST(Refuse, AnImageWithOneWrongByte) {
  auto image = kV2;
  image[15000] ^= 1;
  Expect(image, Sign(kV2), TPP_UPDATES_OUTCOME_FAILED, TPP_UPDATES_REASON_DIGEST_MISMATCH);
}

TEST(Refuse, AnImageThatEndsTooEarly) {
  auto image = kV2;
  std::fill(image.begin() + 12000, image.end(), std::uint8_t{0xFF});  // what a file that was cut short leaves in the flash
  Expect(image, Sign(kV2), TPP_UPDATES_OUTCOME_FAILED, TPP_UPDATES_REASON_DIGEST_MISMATCH);
}

TEST(Crypto, TheSignatureOfTheRfcIsAccepted) {  // RFC 6979, A.2.5, SHA-256 of "sample"
  static const std::uint8_t kSig[64] = {0xEF, 0xD4, 0x8B, 0x2A, 0xAC, 0xB6, 0xA8, 0xFD, 0x11, 0x40, 0xDD, 0x9C, 0xD4, 0x5E, 0x81, 0xD6,
                                                0x9D, 0x2C, 0x87, 0x7B, 0x56, 0xAA, 0xF9, 0x91, 0xC3, 0x4D, 0x0E, 0xA8, 0x4E, 0xAF, 0x37, 0x16,
                                                0xF7, 0xCB, 0x1C, 0x94, 0x2D, 0x65, 0x7C, 0x41, 0xD4, 0x36, 0xC7, 0xA1, 0xB6, 0xE2, 0x9F, 0x65,
                                                0xF3, 0xE9, 0x00, 0xDB, 0xB9, 0xAF, 0xF4, 0x06, 0x4D, 0xC4, 0xAB, 0x2F, 0x84, 0x3A, 0xCD, 0xA8};
  tpp_updates_crypto_ops ops{};
  const auto* text = reinterpret_cast<const std::uint8_t*>("sample");
  ASSERT_EQ(ota_crypto_open(&ops, &kTestKeys), TPP_UPDATES_OK);
  EXPECT_EQ(ops.verify(ops.user, TPP_UPDATES_SIG_ECDSA_P256, kTestKeyId, text, 6, kSig, 64), TPP_UPDATES_OK);
  EXPECT_EQ(ops.verify(ops.user, TPP_UPDATES_SIG_ECDSA_P256, kTestKeyId, text, 5, kSig, 64), TPP_UPDATES_E_BAD_SIGNATURE);
  EXPECT_EQ(ops.verify(ops.user, TPP_UPDATES_SIG_ECDSA_P256, kTestKeyId, text, 6, kSig, 63), TPP_UPDATES_E_BAD_SIGNATURE);
  EXPECT_EQ(ops.verify(ops.user, TPP_UPDATES_SIG_ED25519, kTestKeyId, text, 6, kSig, 64), TPP_UPDATES_E_UNSUPPORTED);
  EXPECT_EQ(ops.verify(ops.user, TPP_UPDATES_SIG_ECDSA_P256, 1, text, 6, kSig, 64), TPP_UPDATES_E_UNKNOWN_KEY);
}
