// settings.hpp: the shared half of the settings glue. A product's Settings message is a struct of int32 fields; its table says the number, range and default of each.
// This file reads and writes one setting by field number, checks the range, and asks the application whether the new set is allowed. It knows no proto, no Link and
// no codec: the generated halves (would-generate/settings.hpp: the table; would-generate/commands.hpp: the messages) turn the answer into the standard service. Future home: the firmware capability of runtime-cpp.
#ifndef TPP_FW_SETTINGS_HPP_
#define TPP_FW_SETTINGS_HPP_

#include <cstddef>
#include <cstdint>
#include <span>

namespace tpp::fw {

/// One setting: the field number in the product's Settings message, where it lives, its range and its default.
template <class S>
struct SettingRow {
  std::uint32_t number;        ///< The field number.
  std::int32_t S::*field;      ///< The member of the Settings struct.
  std::int32_t min, max, def;  ///< The range (both included) and the default.
};

/// How a read or a write of one setting ended.
enum class SettingStatus : std::uint8_t {
  Ok,          ///< Done.
  NotFound,    ///< The product has no setting with this number.
  OutOfRange,  ///< The value is outside the range of the setting.
  Refused,     ///< The application refused the new set (for example two settings that must keep an order).
};

/// The table of a product's settings. It holds no values: the values are in the application's Settings struct.
template <class S>
class SettingRows {
 public:
  /// A table over rows, which must outlive it (a constexpr array).
  constexpr explicit SettingRows(std::span<const SettingRow<S>> rows) : rows_(rows) {}

  /// Sets every field to its default.
  void reset(S& s) const {
    for (const SettingRow<S>& r : rows_) s.*r.field = r.def;
  }
  /// Reads the setting number into value.
  SettingStatus read(const S& s, std::uint32_t number, std::int32_t& value) const {
    const SettingRow<S>* r = find(number);
    if (r == nullptr) return SettingStatus::NotFound;
    value = s.*r->field;
    return SettingStatus::Ok;
  }
  /// Writes the setting number: checks the range, builds the new set, asks allowed(const S&), and stores it only when everything agrees.
  template <class Allowed>
  SettingStatus write(S& s, std::uint32_t number, std::int64_t value, const Allowed& allowed) const {
    const SettingRow<S>* r = find(number);
    if (r == nullptr) return SettingStatus::NotFound;
    if (value < r->min || value > r->max) return SettingStatus::OutOfRange;
    S next = s;
    next.*r->field = static_cast<std::int32_t>(value);
    if (!allowed(next)) return SettingStatus::Refused;
    s = next;
    return SettingStatus::Ok;
  }

 private:
  /// The row with this number, or null.
  const SettingRow<S>* find(std::uint32_t number) const {
    for (const SettingRow<S>& r : rows_) {
      if (r.number == number) return &r;
    }
    return nullptr;
  }
  std::span<const SettingRow<S>> rows_;  ///< The rows.
};

}  // namespace tpp::fw

#endif  // TPP_FW_SETTINGS_HPP_
