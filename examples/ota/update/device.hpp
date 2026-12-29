// device.hpp: a device that takes updates: the update core of runtime-cpp in memory of its own, the service on the link, and a turn in each round of the runner. It knows
// nothing of the application but the answer to one question: does this program work?
#ifndef OTA_UPDATE_DEVICE_HPP_
#define OTA_UPDATE_DEVICE_HPP_

#include <cstdint>

#include "service.hpp"
#include "tpp/firmware/listener.hpp"
#include "tpp/firmware/runner.hpp"

namespace ota {

/// The platform of the device: the slots, the bootloader, the store, the cryptography and the clock. The tables must outlive the Device.
struct Platform {
  const tpp_updates_boot_ops* boot = nullptr;      ///< Which program runs, and the switch.
  const tpp_updates_slot_ops* slot = nullptr;      ///< Where the new program is written.
  const tpp_updates_store_ops* store = nullptr;    ///< The journal that survives a power cut.
  const tpp_updates_crypto_ops* crypto = nullptr;  ///< The digest and the signature.
  const tpp_updates_clock_ops* clock = nullptr;    ///< Milliseconds since the start.
};

/// What a release must name to be for this device, and how long a new program may stay on trial.
struct Identity {
  char product[16];                        ///< The product: exactly 16 characters, no zero at the end.
  std::uint32_t hw_rev = 0;                ///< The revision of the board, 0 to 31.
  std::uint32_t trial_timeout_ms = 60000;  ///< Not confirmed after this long: the device goes back by itself.
};

/// The sizes that the link of the device needs for the update service: a chunk of 192 bytes with its frame, and two chunks on the way.
inline constexpr std::uint32_t kChunk = 192, kWindow = 2;

/// The device side of updates.
class Device final : public tpp::fw::RunnerListener {
 public:
  /// Says whether the program works: it is asked while a new program is on trial, and only a program that works can be confirmed. Runs on the runner's task.
  using Works = bool (*)(void* user);

  /// Starts the core: reads the journal and decides what the last restart meant. Before the link opens. TPP_UPDATES_OK, or a negative code; the program then runs without updates.
  std::int32_t start(const Platform& platform, const Identity& identity, Works works, void* user);
  /// Serves the updates on conn and takes a turn in each round of runner. Ok, or why the link refused.
  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner);
  /// The status of the core.
  tpp_updates_status status() const;

  /// No record is for this service.
  void record(const tpp::fw::Record&) override {}
  /// The link opened, was lost, or has room again.
  void link_event(const tpp::link::Event&) override { soon_ = true; }
  /// One turn: a step of the core, then what the service owes.
  void round(std::uint64_t now) override;
  /// When the next turn is due.
  std::uint64_t next() const override;
  /// The runner restarts the device: nothing to do, the journal holds everything.
  void stopping() override {}

 private:
  /// Most bytes that the core needs with the numbers above (checked by start).
  static constexpr std::size_t kMemory = 3072;
  alignas(TPP_UPDATES_ALIGN) std::uint8_t memory_[kMemory]{};  ///< The core.
  tpp_updates_hooks hooks_{};                                  ///< What the core asks.
  tpp_updates_config config_{};                                ///< What the core was made with.
  tpp_updates* core_ = nullptr;                                ///< The core, or null when it did not start.
  Service service_;                                            ///< The service.
  tpp::fw::Runner* runner_ = nullptr;                          ///< The runner, to feed its watchdog.
  Works works_ = nullptr;                                      ///< The question to the application.
  void* user_ = nullptr;                                       ///< What it is asked with.
  std::uint64_t next_ = 0;                                     ///< When the core wants its next step.
  mutable bool soon_ = true;                                   ///< Something happened: a turn is due now.
};

}  // namespace ota

#endif  // OTA_UPDATE_DEVICE_HPP_
