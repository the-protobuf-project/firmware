// fake_board.cpp: see fake_board.hpp.
#include "fake_board.hpp"

#include <cstdio>
#include <cstring>

#include "tpp/hw_sim.hpp"

// What the fakes of runtime-cpp ask of their own test cryptography. The board of these tests uses ours (crypto/ota_crypto.c), so nothing is needed here.
extern "C" int32_t tpp_test_keys_add(tpp_test_keys*, uint32_t, uint32_t, const uint8_t*) { return 0; }
extern "C" void tpp_test_crypto(tpp_updates_crypto_ops*, tpp_test_keys*) {}

namespace ota_test {

const std::uint8_t kTestKey[OTA_PRIVATE_KEY_BYTES] = {0xC9, 0xAF, 0xA9, 0xD8, 0x45, 0xBA, 0x75, 0x16, 0x6B, 0x5C, 0x21, 0x57, 0x67, 0xB1, 0xD6, 0x93,
                                                0x4E, 0x50, 0xC3, 0xDB, 0x36, 0xE8, 0x9B, 0x12, 0x7B, 0x8A, 0x62, 0x2B, 0x12, 0x0F, 0x67, 0x21};
static const std::uint8_t kPublic[OTA_PUBLIC_KEY_BYTES] = {0x04,
                                                0x60, 0xFE, 0xD4, 0xBA, 0x25, 0x5A, 0x9D, 0x31, 0xC9, 0x61, 0xEB, 0x74, 0xC6, 0x35, 0x6D, 0x68,
                                                0xC0, 0x49, 0xB8, 0x92, 0x3B, 0x61, 0xFA, 0x6C, 0xE6, 0x69, 0x62, 0x2E, 0x60, 0xF2, 0x9F, 0xB6,
                                                0x79, 0x03, 0xFE, 0x10, 0x08, 0xB8, 0xBC, 0x99, 0xA4, 0x1A, 0xE9, 0xE9, 0x56, 0x28, 0xBC, 0x64,
                                                0xF2, 0xF1, 0xB2, 0x0C, 0x2D, 0x7E, 0x9F, 0x51, 0x77, 0xA3, 0xC2, 0x94, 0xD4, 0x46, 0x22, 0x99};
static const tpp_updates_key_entry kRows[] = {{kTestKeyId, TPP_UPDATES_SIG_ECDSA_P256, kPublic, sizeof kPublic}};
const ota_keys kTestKeys = {kRows, 1};

std::vector<std::uint8_t> MakeImage(int version, std::uint32_t size) {
  static const std::uint8_t kMagic[4] = {0x32, 0x54, 0xCD, 0xAB};
  std::vector<std::uint8_t> image(size);
  std::uint32_t x = 2463534242u + static_cast<std::uint32_t>(version);
  for (auto& b : image) x ^= x << 13, x ^= x >> 17, x ^= x << 5, b = static_cast<std::uint8_t>(x);
  image[0] = 0xE9;
  std::memcpy(&image[32], kMagic, 4);
  std::memset(&image[48], 0, 32);
  std::snprintf(reinterpret_cast<char*>(&image[48]), 32, "%d.0.0", version);
  return image;
}

FakeBoard::~FakeBoard() {
  if (life_) life_->conn.close();
  life_.reset();
  fake_dev_free(&dev_);
}

int FakeBoard::program() const { return life_ ? dev_.slots.mem[dev_.boot.running * kSlot + 48] - '0' : 0; }

tpp_updates_status FakeBoard::status() const { return life_ ? life_->unit.updates.status() : tpp_updates_status{}; }

bool FakeBoard::Flash(const std::vector<std::uint8_t>& image, std::uint64_t now) {
  const std::uint8_t version[8] = {static_cast<std::uint8_t>(image[48] - '0')};
  if (fake_dev_init(&dev_, FAKE_BOOT_ESP, kSlot, kErase, 2, 2) != 0 || ota_crypto_open(&dev_.crypto, &kTestKeys) != TPP_UPDATES_OK) return false;
  platform_ = {&dev_.boot.ops, &dev_.slot.ops, &dev_.store.ops, &dev_.crypto, &dev_.clock};
  fake_dev_install(&dev_, 0, image.data(), static_cast<std::uint32_t>(image.size()), version);
  fake_dev_start(&dev_);
  tpp::fw::sim::reset();
  return GoUp(now);
}

bool FakeBoard::GoUp(std::uint64_t now) {
  dev_.now_ms = now, up_at_ = 0, ++starts_;
  life_.emplace();
  otalight::Unit& unit = life_->unit;
  const int n = program();
  if (n >= 1 && n <= 3) unit.app.program = &kPrograms[n - 1];
  if (!unit.Boot(&platform_, now)) return false;
  auto conn = open_(user_, life_->store);
  if (!conn) return false;
  life_->conn = conn.value();
  return unit.Start(life_->conn, now) && unit.code == TPP_UPDATES_OK;
}

void FakeBoard::GoDown(std::uint32_t reason, std::uint64_t now) {
  if (!life_) return;
  const tpp_updates_status st = status();
  if (dev_.boot.unconfirmed == 0 && st.size != 0 && st.offset == st.size && (st.state == TPP_UPDATES_STATE_READY || st.state == TPP_UPDATES_STATE_SWITCHING || st.state == TPP_UPDATES_STATE_FAILED)) {
    // The fake bootloader checks that it starts the image that a test registered: here, the one that the device says it checked.
    const std::uint8_t version[8] = {st.to_version.major, st.to_version.minor, static_cast<std::uint8_t>(st.to_version.revision), static_cast<std::uint8_t>(st.to_version.revision >> 8)};
    fake_dev_expect(&dev_, 1u - dev_.boot.running, other_slot(), st.size, version);
  }
  life_->conn.close();
  life_.reset();
  if (down_ != nullptr) down_(user_);
  up_at_ = now + 300, reason_ = reason;
}

void FakeBoard::Round(std::uint64_t now) {
  dev_.now_ms = now;
  if (life_) {
    life_->unit.runner.run_due(now);
    if (dev_.cut.dead != 0) GoDown(dev_.cut.fired != 0 ? TPP_UPDATES_RESET_POWER_ON : TPP_UPDATES_RESET_SOFTWARE, now);  // the power went, or the core asked for a restart
    return;
  }
  if (now < up_at_) return;
  if (reason_ == TPP_UPDATES_RESET_POWER_ON) tpp::fw::sim::power_loss();
  else tpp::fw::sim::warm_restart();
  fake_dev_restart(&dev_, reason_);
  dev_.cut.fired = 0;
  (void)GoUp(now);
}

}  // namespace ota_test
