// app.hpp: ALL the code the owner writes for the build light. It names no framework and no pin: the base class and the parts come from the generated files.
#include <algorithm>
#include <cstring>

#include "buildlight.app.hpp"

/// The owner's application: it shows the last report on the RGB LED, and stops showing it when the computer is gone.
struct App : buildlight::v1::BuildlightApp<App> {
  using Light = buildlight::v1::Light;  ///< The message Light.
  using Color = decltype(Light::color);  ///< Its colour: hue, saturation, brightness.
  using Colour = tpp::fw::Colour;       ///< How much red, green and blue light, 0 to 255.
  static constexpr Colour kBreathLow{0, 0, 20}, kBreathHigh{0, 0, 90};  ///< Running: blue looks dimmer than the others, so it gets more.
  static constexpr Colour kGreen{0, 28, 0}, kRed{44, 0, 0};             ///< Passed and failed.
  static constexpr std::uint8_t kFull = 60;                             ///< Of 255, what a chosen colour at 100 percent gives its strongest channel: clear in a lit room, and no glare on a desk.
  static constexpr Colour kAlone{6, 6, 6};                              ///< No computer: a faint white that does not move. It is no result, and it is not off.

  Light light = buildlight_v1_Light_init_zero;  ///< What was reported last.
  tpp::fw::Glow glow{parts.led};                ///< Smooth changes of the LED.
  tpp::fw::Store store;                         ///< The flash.
  tpp::fw::Kept<Color> chosen{store, tpp::fw::kFirstAppKey};  ///< The colour that a person chose last: it comes back after a power cut.
  std::uint64_t chosen_at = 0;                  ///< When a person last changed the colour, on the runner's clock.

  /// The device has started: nobody is there yet. It asks for the computer all the time, to notice when it is gone without a word.
  void started() { runner().check_peer(true); link_lost(); }
  /// The computer is there and has said nothing: dark, or the colour that a person chose.
  void link_up() { if (!light.has_color) glow.to(runner(), tpp::fw::kDark, 1000); }
  /// Forgets the report and the chosen colour.
  void forget() {
    light = buildlight_v1_Light_init_zero;
    light.phase = buildlight_v1_Light_Phase_CLEARED;
  }
  /// The computer is gone: what it said of a build may be wrong by now, so the light forgets it. A colour that a person chose is still their choice.
  void link_lost() {
    forget();
    light.has_color = chosen.load(light.color) && Good(light.color);
    glow.to(runner(), light.has_color ? Shown(light.color) : kAlone, 1000);
  }
  /// True when the numbers of a colour are in their ranges.
  static bool Good(const Color& c) {
    const auto within = [](std::int32_t number, std::int32_t most) { return number >= 0 && number <= most; };
    return within(c.hue_degrees, 359) && within(c.saturation_percent, 100) && within(c.brightness_percent, 100);
  }
  /// What the LED shows for a good colour.
  static Colour Shown(const Color& c) {
    return tpp::fw::FromHsv(static_cast<std::uint32_t>(c.hue_degrees), static_cast<std::uint32_t>(c.saturation_percent), static_cast<std::uint32_t>(c.brightness_percent), kFull);
  }

  /// Answers GetLight.
  tpp::link::Rpc GetLight(const buildlight::v1::GetLightRequest&, Light& out) {
    out.phase = light.phase;
    std::memcpy(out.build, light.build, sizeof out.build);
    out.has_color = light.has_color;
    out.color = light.color;
    return tpp::link::Rpc::Ok;
  }

  /// Answers ReportBuild: shows the phase, then says what the light shows.
  tpp::link::Rpc ReportBuild(const buildlight::v1::ReportBuildRequest& report, Light& out) {
    const int phase = tpp::fw::NumberOf(report.phase);
    if (phase != light.phase || light.has_color) {  // the same phase again does not start the breath again
      switch (phase) {
        case buildlight_v1_Light_Phase_RUNNING: glow.breathe(runner(), kBreathLow, kBreathHigh, 4000, 600); break;
        case buildlight_v1_Light_Phase_PASSED: glow.to(runner(), kGreen, 600); break;
        case buildlight_v1_Light_Phase_FAILED: glow.to(runner(), kRed, 600); break;
        case buildlight_v1_Light_Phase_CLEARED: glow.to(runner(), tpp::fw::kDark, 1000); break;
        default: return tpp::link::Rpc::InvalidArgument;
      }
    }
    if (phase == buildlight_v1_Light_Phase_CLEARED) chosen.forget(runner());  // a report covers the colour for a while; "clear" ends it
    light.phase = report.phase;
    light.has_color = false;
    std::memcpy(light.build, report.build, sizeof light.build);
    GetLight({}, out);
    return parts.led.status() == 0 ? tpp::link::Rpc::Ok : tpp::link::Rpc::Internal;  // an LED that refuses is not a light
  }

  /// Answers ShowColor: goes to the colour that a person chose, and forgets the last report.
  tpp::link::Rpc ShowColor(const buildlight::v1::ShowColorRequest& request, Light& out) {
    const auto& c = request.color;
    if (!request.has_color || !Good(c)) return tpp::link::Rpc::InvalidArgument;
    const Light before = light;
    forget();
    light.has_color = true;
    light.color = c;
    chosen.keep(runner(), c);
    if (!before.has_color || std::memcmp(&before.color, &c, sizeof c) != 0) {
      const std::uint64_t now = runner().now();
      const std::uint64_t gap = before.has_color ? now - chosen_at : UINT64_MAX;
      // A finger on a slider changes it many times a second: follow it closely, from the colour of this moment. Twice the gap: slower would lag, faster would move in steps.
      const std::uint32_t ms = gap < 400 ? std::clamp<std::uint32_t>(static_cast<std::uint32_t>(2 * gap), 50, 150) : 600;
      glow.to(runner(), Shown(c), ms);
      chosen_at = now;
    }
    GetLight({}, out);
    return parts.led.status() == 0 ? tpp::link::Rpc::Ok : tpp::link::Rpc::Internal;
  }
};
