// fake_board.hpp: a board that is not there: the fake flash, bootloader and store of runtime-cpp's updates tests, the simulated chip, and on them the real application and the
// real update service (app/unit.hpp). It restarts as a board does: the memory is gone, the flash stays, and the program that runs is the one in the slot.
#ifndef OTA_TEST_FAKE_BOARD_HPP_
#define OTA_TEST_FAKE_BOARD_HPP_

#include <cstdint>
#include <optional>
#include <vector>

#include "ota_crypto.h"
#include "unit.hpp"
#include "updates/tests/fake/dev.h"

namespace ota_test {

/// The number of the key pair of RFC 6979, A.2.5: a published TEST key, whose number no product may hold.
inline constexpr std::uint32_t kTestKeyId = TPP_UPDATES_TEST_KEY_ID_MIN;
/// The private half of that key. It is printed in the RFC, so it protects nothing.
extern const std::uint8_t kTestKey[OTA_PRIVATE_KEY_BYTES];
/// The keys that the fake board trusts: the public half.
extern const ota_keys kTestKeys;

/// An image as ESP-IDF's: the header, the version where ESP-IDF writes it, then bytes that differ with the version.
std::vector<std::uint8_t> MakeImage(int version, std::uint32_t size = 20000);

/// The board.
class FakeBoard {
 public:
  /// Bytes of a slot and of an erase unit.
  static constexpr std::uint32_t kSlot = 32768, kErase = 4096;
  /// Opens the board's end of a link in store.
  using Open = tpp::link::Result<tpp::link::Connection> (*)(void* user, otalight::LinkStore& store);
  /// Called when the program has ended, before the next one starts.
  using Down = void (*)(void* user);

  /// A board that opens its link with open.
  FakeBoard(Open open, Down down, void* user) : open_(open), down_(down), user_(user) {}
  /// Frees the flash.
  ~FakeBoard();
  /// Not copyable: the tables point into it.
  FakeBoard(const FakeBoard&) = delete;
  /// Not assignable.
  FakeBoard& operator=(const FakeBoard&) = delete;

  /// Flashes image by cable into the first slot, with an empty store, and turns the power on. False when any of it failed.
  bool Flash(const std::vector<std::uint8_t>& image, std::uint64_t now);
  /// One round of the program, or of a board that is off for a moment.
  void Round(std::uint64_t now);
  /// The power goes, and comes back 300 ms later.
  void PowerCut(std::uint64_t now) { GoDown(TPP_UPDATES_RESET_POWER_ON, now); }

  /// The number of the program that runs now: 1, 2 or 3, read from the running slot; 0 while the board is off.
  int program() const;
  /// The bytes of the slot that does not run.
  const std::uint8_t* other_slot() const { return dev_.slots.mem + (1u - dev_.boot.running) * kSlot; }
  /// What the update core says.
  tpp_updates_status status() const;
  /// The fakes, for a test that breaks something.
  fake_dev& fakes() { return dev_; }
  /// How often a program started.
  int starts() const { return starts_; }

 private:
  /// What a restart throws away.
  struct Life {
    otalight::LinkStore store;    ///< The memory of the link.
    otalight::Unit unit;          ///< The application and the updates.
    tpp::link::Connection conn;   ///< The link.
  };
  /// Ends the program; the board is off until 300 ms from now.
  void GoDown(std::uint32_t reason, std::uint64_t now);
  /// Starts the program in the running slot.
  bool GoUp(std::uint64_t now);

  Open open_;                      ///< Opens the link.
  Down down_;                      ///< Told when the program has ended.
  void* user_;                     ///< For both.
  fake_dev dev_{};                 ///< The flash, the bootloader, the store and the clock.
  ota::Platform platform_;         ///< Their tables.
  std::optional<Life> life_;       ///< The program that runs.
  std::uint64_t up_at_ = 0;        ///< When an off board comes back.
  std::uint32_t reason_ = 0;       ///< Why it went off.
  int starts_ = 0;                 ///< See starts().
};

}  // namespace ota_test

#endif  // OTA_TEST_FAKE_BOARD_HPP_
