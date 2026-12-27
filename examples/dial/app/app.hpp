// app.hpp: ALL the code the owner writes for the dial: the lamp shines as the settings say.
#ifndef DIAL_APP_APP_HPP_
#define DIAL_APP_APP_HPP_

#include <algorithm>

#include "dial.app.hpp"

/// The owner's application.
class App : public dial::v1::DialApp<App> {
 public:
  /// The device runs: the lamp takes the values that are kept.
  void started() { shine(); }
  /// A host changed a setting, and it is in the store.
  void settings_changed() { shine(); }

  /// A host wants these settings: no when the brightness and its correction give more than the lamp has, or less than nothing. The range of one setting cannot say that.
  bool settings_allowed(const dial::Settings& next) const {
    const std::int32_t ratio = next.brightness + next.trim;
    return ratio >= 0 && ratio <= 1000;
  }

  /// Answers GetLamp.
  tpp::link::Rpc GetLamp(const dial::v1::GetLampRequest&, dial::v1::Lamp& lamp) {
    lamp.ratio_permille = static_cast<std::int32_t>(parts.lamp.value());
    return tpp::link::Rpc::Ok;
  }

 private:
  /// Sets the lamp from the settings.
  void shine() {
    namespace setting = dial::setting;
    std::int64_t ratio = settings.number(setting::brightness) + settings.number(setting::trim);
    if (settings.number(setting::night) != 0) ratio /= 10;
    if (settings.number(setting::mode) != dial_v1_Settings_Mode_MODE_STEADY) ratio = 0;
    (void)parts.lamp.set(static_cast<std::uint32_t>(std::clamp<std::int64_t>(ratio, 0, 1000)));
  }
};

#endif  // DIAL_APP_APP_HPP_
