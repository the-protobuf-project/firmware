// rig.hpp: the fake board and the sender's own library (tpp/updates/run.h) on the two ends of a wire in memory, and a clock that moves one millisecond at each step.
#ifndef OTA_TEST_RIG_HPP_
#define OTA_TEST_RIG_HPP_

#include <vector>

#include "fake_board.hpp"
#include "gtest/gtest.h"
#include "link/drivers/memory/memory.hpp"
#include "release.h"
#include "tpp/link_hub.h"
#include "tpp/updates/run.h"

namespace ota_test {

/// What a release says, for a test that makes a wrong one.
struct Say {
  const char* product = "otalight-esp32s3";  ///< 16 characters.
  std::uint32_t hw_mask = 1;                 ///< The revisions of the board.
  std::uint32_t key_id = kTestKeyId;         ///< The number of the key.
};
/// The device's part of a release of image, signed with the test key.
ota_release Sign(const std::vector<std::uint8_t>& image, const Say& say = {});

/// The rig.
class Rig {
 public:
  /// A board that nobody flashed yet, and no host.
  Rig();
  /// Flashes version 1 and connects the host. False when any of it failed.
  bool Go(const std::vector<std::uint8_t>& image = MakeImage(1));
  /// Runs for ms milliseconds, or a little longer.
  void RunFor(std::uint32_t ms);
  /// Runs until the host has a session, for at most ms.
  bool RunOpen(std::uint32_t ms = 60000);
  /// The host's program dies without a word and starts again: a new link on the same wire.
  bool HostAgain();
  /// Sends image with release and returns how it ended. The attempt has the number id. With apply 0 it stops when the image is stored and checked.
  tpp_updates_attempt Send(const std::vector<std::uint8_t>& image, const ota_release& release, std::uint32_t in_trial = TPP_UPDATES_IN_TRIAL_WAIT, std::uint32_t id = 7,
                           std::uint32_t apply = 1);
  /// The status as the host reads it.
  tpp_updates_status Ask();

  FakeBoard board;                  ///< The board.
  tpp_updates_host* host = nullptr; ///< The host.
  std::uint64_t now = 1000;         ///< The clock.
  std::uint32_t cut_at = 0;         ///< The host's program dies when the board has stored this many bytes (0: never).

 private:
  /// One millisecond of both ends.
  static std::int32_t Step(void* user, std::uint64_t* now_ms);
  tpp::link::memory::Wire<244, 16> wire_{TPP_LINK_T_ORDERED};  ///< The wire: a byte stream, as a serial line.
  tpp_link_hub hub_{};                                         ///< The host's services.
  tpp_link_conn conn_{};                                       ///< The host's link.
  alignas(8) std::uint8_t link_mem_[16384]{};                  ///< Its memory.
  alignas(8) std::uint8_t host_mem_[16384]{};                  ///< The memory of the host.
};

}  // namespace ota_test

#endif  // OTA_TEST_RIG_HPP_
