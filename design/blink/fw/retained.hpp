// retained.hpp: the retained block that a deep sleep keeps (R20): the alarm table of the runner, the bytes of the application's "kept" struct, a copy of its settings (R20 h), and a check value.
// A plain struct, no heap, no pointers: the hw implementation puts it in memory that survives a restart (RTC memory on an ESP). It knows no clock and no Link.
#ifndef TPP_FW_RETAINED_HPP_
#define TPP_FW_RETAINED_HPP_

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <type_traits>

namespace tpp::fw {

inline constexpr std::size_t kKeptMax = 128;      ///< The most bytes the application's "kept" struct may have (R20 a).
inline constexpr std::size_t kSettingsMax = 32;   ///< The most bytes of the copy of the decoded settings (R20 h); the parking sensor's are 20.
inline constexpr std::size_t kRetainedMax = 512;  ///< The most bytes of the whole retained block, with what the hw and the crash record add (R20 f, replaced).
inline constexpr std::size_t kRows = 4;           ///< Alarm rows: one for each alarm the runner can hold (AlarmTable::kMax).

/// What survives a deep sleep. All fields are fixed size and there is no padding, so the check value covers every byte.
struct RetainedBlock {
  std::uint32_t magic = 0;       ///< kMagic when the block was written by save_retained; 0 for a block that was never written (power on).
  std::uint32_t used = 0;        ///< Bit i is set when row i holds a live alarm.
  std::uint32_t check = 0;       ///< Check value of every other byte.
  std::uint16_t kept_size = 0;   ///< How many bytes of kept[] are the application's.
  std::uint16_t settings_size = 0;  ///< How many bytes of settings[] are the application's.
  std::uint64_t when[kRows]{};   ///< Row i: the next due time of the alarm armed i-th in started(), in the runner's milliseconds.
  std::uint64_t period[kRows]{}; ///< Row i: its period in milliseconds, 0 for an alarm that runs once.
  unsigned char kept[kKeptMax]{};  ///< The application's "kept" struct, byte for byte.
  unsigned char settings[kSettingsMax]{};  ///< The copy of the decoded settings, byte for byte (R20 h): a wake reads no flash.
};
static_assert(std::is_trivially_copyable_v<RetainedBlock> && std::has_unique_object_representations_v<RetainedBlock>, "plain bytes, no padding");
static_assert(sizeof(RetainedBlock) <= kRetainedMax, "the block must fit what R20 f gives it");

inline constexpr std::uint32_t kMagic = 0x54505202u;  ///< "TPR" and the layout number 2 (1 had no copy of the settings): a change of the struct changes it.

/// The check value of a block: FNV-1a over every byte, with the check field counted as zero.
inline std::uint32_t retained_check(const RetainedBlock& b) {
  RetainedBlock c;
  std::memcpy(&c, &b, sizeof c);
  c.check = 0;
  std::uint32_t h = 2166136261u;
  const auto* p = reinterpret_cast<const unsigned char*>(&c);
  for (std::size_t i = 0; i < sizeof c; ++i) h = (h ^ p[i]) * 16777619u;
  return h;
}

/// A place in the application that a deep sleep keeps: where it is and how many bytes.
struct Keep {
  void* where = nullptr;  ///< The first byte; null when the application keeps nothing there.
  std::size_t size = 0;   ///< How many bytes.
};

/// True when the block was written by save_retained and no byte has changed since.
inline bool retained_valid(const RetainedBlock& b) { return b.magic == kMagic && b.kept_size <= kKeptMax && b.settings_size <= kSettingsMax && b.check == retained_check(b); }

}  // namespace tpp::fw

#endif  // TPP_FW_RETAINED_HPP_
