// release_test.cpp: the release file: what is made is accepted, and everything else is refused before a byte goes to the device.
#include <pb_decode.h>
#include <pb_encode.h>

#include <cstring>
#include <functional>
#include <string>
#include <vector>

#include "fake_board.hpp"
#include "gtest/gtest.h"
#include "make.h"
#include "otalocal/v1/release.pb.h"

using namespace ota_test;

namespace {
/// The private key of the envelope in these tests: the number 7. Its public half is below.
struct Keys {
  std::uint8_t release[OTA_PRIVATE_KEY_BYTES] = {0};
  /// The number 7, in 32 bytes.
  Keys() { release[31] = 7; }
};
const auto kImage = MakeImage(2, 4000);
/// 7 times the base point of P-256 (the same point is in NIST's list of multiples).
const std::uint8_t kTrust[OTA_PUBLIC_KEY_BYTES] = {0x04,
                                                0x8E, 0x53, 0x3B, 0x6F, 0xA0, 0xBF, 0x7B, 0x46, 0x25, 0xBB, 0x30, 0x66, 0x7C, 0x01, 0xFB, 0x60,
                                                0x7E, 0xF9, 0xF8, 0xB8, 0xA8, 0x0F, 0xEF, 0x5B, 0x30, 0x06, 0x28, 0x70, 0x31, 0x87, 0xB2, 0xA3,
                                                0x73, 0xEB, 0x1D, 0xBD, 0xE0, 0x33, 0x18, 0x36, 0x6D, 0x06, 0x9F, 0x83, 0xA6, 0xF5, 0x90, 0x00,
                                                0x53, 0xC7, 0x36, 0x33, 0xCB, 0x04, 0x1B, 0x21, 0xC5, 0x5E, 0x1A, 0x86, 0xC1, 0xF4, 0x00, 0xB4};
constexpr std::int64_t kNow = 1800000000;

/// Makes a release after change had its way with the manifest and the facts.
std::vector<std::uint8_t> Make(const std::function<void(ota_manifest&, ota_facts&)>& change = {}, const char** why = nullptr) {
  static ota_manifest m;
  ota_facts f{};
  f.image = kImage.data(), f.size = kImage.size(), f.version.major = 2, f.sequence = 5, f.expires = kNow + 1000, f.security_version = 1, f.hw_mask = 1, f.key_id = kTestKeyId;
  std::memcpy(f.product, "otalight-esp32s3", 16);
  f.vendor[0] = 1;
  std::vector<std::uint8_t> file(OTA_RELEASE_MAX);
  std::size_t n = 0;
  EXPECT_EQ(ota_manifest_fill(&m, &f), 0);
  if (change) change(m, f);
  const char* said = ota_release_make(&m, &f, kTestKey, Keys().release, file.data(), &n);
  if (why != nullptr) *why = said;
  file.resize(said == nullptr ? n : 0);
  return file;
}
/// What the check says, "" when it accepts.
std::string Check(const std::vector<std::uint8_t>& file, std::int64_t now = kNow, const std::uint8_t* trust = kTrust) {
  ota_release out{};
  const char* why = ota_release_check(file.data(), file.size(), trust, now, &out);
  return why == nullptr ? "" : why;
}
/// What the command says when it is asked to make a release that the device cannot carry.
std::string Refusal(const std::function<void(ota_manifest&, ota_facts&)>& change) {
  const char* why = nullptr;
  (void)Make(change, &why);
  return why == nullptr ? "" : why;
}
/// Signs a good release again after change had its way with the manifest alone: an author who asks for more than the device can do. The device's part stays as it was.
std::vector<std::uint8_t> Resign(const std::function<void(ota_manifest&)>& change) {
  static otalocal_v1_LocalRelease r;
  static ota_manifest m;
  const auto good = Make();
  auto& bytes = r.envelope.manifest;
  pb_istream_t in = pb_istream_from_buffer(good.data(), good.size());
  EXPECT_TRUE(pb_decode(&in, otalocal_v1_LocalRelease_fields, &r));
  in = pb_istream_from_buffer(bytes.bytes, bytes.size);
  EXPECT_TRUE(pb_decode(&in, protobuf_rfc9124_manifest_v1_Manifest_fields, &m));
  change(m);
  pb_ostream_t out = pb_ostream_from_buffer(bytes.bytes, sizeof bytes.bytes);
  EXPECT_TRUE(pb_encode(&out, protobuf_rfc9124_manifest_v1_Manifest_fields, &m));
  bytes.size = static_cast<pb_size_t>(out.bytes_written);
  EXPECT_EQ(ota_sign(Keys().release, bytes.bytes, bytes.size, r.envelope.signatures[0].value.bytes), 0);
  std::vector<std::uint8_t> file(OTA_RELEASE_MAX);
  out = pb_ostream_from_buffer(file.data(), file.size());
  EXPECT_TRUE(pb_encode(&out, otalocal_v1_LocalRelease_fields, &r));
  file.resize(out.bytes_written);
  return file;
}
/// The payload of a manifest.
auto& Payload(ota_manifest& m) { return m.components[0].payloads[0]; }
/// True when text has part in it.
bool Has(const std::string& text, const char* part) { return text.find(part) != std::string::npos; }
}  // namespace

TEST(Release, AGoodOneIsAcceptedAndSaysWhatWasAsked) {
  const auto file = Make();
  ota_release r{};
  ASSERT_EQ(ota_release_check(file.data(), file.size(), kTrust, kNow, &r), nullptr);
  EXPECT_EQ(r.says.version.major, 2);
  EXPECT_EQ(r.says.image_size, kImage.size());
  EXPECT_EQ(r.says.security_version, 1u);
  EXPECT_EQ(r.says.hw_mask, 1u);
  EXPECT_EQ(r.sequence, 5);
  EXPECT_EQ(r.expires, kNow + 1000);
}

TEST(Release, OneThatExpiredIsRefused) {
  EXPECT_TRUE(Has(Check(Make(), kNow + 1000), "expired"));
  EXPECT_EQ(Check(Make([](ota_manifest& m, ota_facts&) { m.has_expire_time = false; }), kNow * 2), "");  // one that never expires
}

TEST(Release, AnotherSignerIsRefused) {
  std::uint8_t other[OTA_PUBLIC_KEY_BYTES];
  std::memcpy(other, kTestKeys.rows[0].key, sizeof other);
  EXPECT_TRUE(Has(Check(Make(), kNow, other), "signature"));
}

TEST(Release, EveryChangedByteIsRefusedOrIsTheDevicesOwnSignature) {
  const auto good = Make();
  std::size_t accepted = 0;
  for (std::size_t i = 0; i < good.size(); ++i) {
    auto file = good;
    file[i] ^= 1;
    if (Check(file).empty()) ++accepted;
  }
  // The device's signature (64 bytes), the number of its key (5), security_version and hw_mask (8) are checked by the device alone. The name of the algorithm of the envelope is a
  // negative number, of which a protobuf reader ignores the upper half (5).
  EXPECT_LE(accepted, 64u + 5u + 8u + 5u);
}

TEST(Release, OneThatWasCutIsRefused) {
  const auto good = Make();
  for (std::size_t n = 0; n < good.size(); ++n) EXPECT_NE(Check({good.begin(), good.begin() + static_cast<std::ptrdiff_t>(n)}), "");
}

TEST(Release, AFieldThatNobodyKnowsIsRefused) {
  auto file = Make();
  file.insert(file.end(), {0xF8, 0x01, 0x01});  // field 31, the number 1
  EXPECT_NE(Check(file), "");
}

TEST(Release, ADeviceThatIsToldSomethingElseIsRefused) {
  const auto a = Make(), b = Make([](ota_manifest& m, ota_facts&) { Payload(m).version.segments[1] = 1; });
  // The envelope of one with the device's part of the other: both signatures are good. Field 1 is the envelope and field 2 the device's part, each with its length.
  const auto cut = [](const std::vector<std::uint8_t>& f) { return f.size() - (2 + 1 + 2 + 108 + 6 + 2 + 64); };
  std::vector<std::uint8_t> mixed(a.begin(), a.begin() + static_cast<std::ptrdiff_t>(cut(a)));
  ASSERT_EQ(a[cut(a)], 0x12);
  mixed.insert(mixed.end(), b.begin() + static_cast<std::ptrdiff_t>(cut(b)), b.end());
  EXPECT_TRUE(Has(Check(mixed), "does not say what the manifest says"));
}

TEST(Release, ASignedManifestThatAsksForMoreIsRefusedByTheSender) {
  using M = ota_manifest;
  EXPECT_EQ(Check(Resign([](M&) {})), "");  // the control of the lines below
  EXPECT_TRUE(Has(Check(Resign([](M& m) { Payload(m).has_encryption_wrapper = true; })), "encrypted"));
  EXPECT_TRUE(Has(Check(Resign([](M& m) { Payload(m).processing_steps_count = 1; })), "compressed"));
  EXPECT_TRUE(Has(Check(Resign([](M& m) { Payload(m).has_precursor_digest = true; })), "difference"));
  EXPECT_TRUE(Has(Check(Resign([](M& m) { m.dependencies_count = 1; })), "depends"));
  EXPECT_TRUE(Has(Check(Resign([](M& m) { m.device_classes[0].class_id.bytes[0] = 'x'; })), "does not say"));
  EXPECT_TRUE(Has(Check(Resign([](M& m) { Payload(m).size_bytes += 1; })), "does not say"));
  EXPECT_TRUE(Has(Check(Resign([](M& m) { Payload(m).digests[0].value.bytes[0] ^= 1; })), "does not say"));
}

TEST(Release, WhatTheDeviceCannotCarryIsRefused) {
  using M = ota_manifest;
  using F = ota_facts;
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { Payload(m).has_encryption_wrapper = true; }), "encrypted"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { Payload(m).processing_steps_count = 1; }), "compressed"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { Payload(m).has_precursor_digest = true; }), "difference"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { m.dependencies_count = 1; }), "depends"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { m.instructions_count = 1; }), "instructions"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { Payload(m).has_xip_address = true; }), "load or start"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { m.components_count = 2; }), "one image"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { Payload(m).format[0] = 'x'; }), "format"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { Payload(m).digests[0].algorithm = -43; }), "SHA-256"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { Payload(m).version.segments[0] = 256; }), "version"));
  EXPECT_TRUE(Has(Refusal([](M& m, F&) { m.device_classes_count = 2; }), "one product"));
  EXPECT_TRUE(Has(Refusal([](M&, F& f) { f.hw_mask = 0; }), "revision"));
}
