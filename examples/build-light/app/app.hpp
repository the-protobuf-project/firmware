// app.hpp: ALL the code the owner writes for the build light. It names no framework and no pin: the base class and the parts come from the generated files.
#include <cstring>

#include "buildlight.app.hpp"

/// The owner's application: it shows the last report on the RGB LED, and stops showing it when the computer is gone.
struct App : buildlight::v1::BuildlightApp<App> {
  using Light = buildlight::v1::Light;  ///< The message Light.
  using Colour = tpp::fw::Colour;       ///< How much red, green and blue light, 0 to 255.
  static constexpr Colour kBreathLow{0, 0, 20}, kBreathHigh{0, 0, 90};  ///< Running: blue looks dimmer than the others, so it gets more.
  static constexpr Colour kGreen{0, 28, 0}, kRed{44, 0, 0};             ///< Passed and failed.
  static constexpr Colour kAlone{6, 6, 6};                              ///< No computer: a faint white that does not move. It is no result, and it is not off.

  Light light = buildlight_v1_Light_init_zero;  ///< What was reported last.
  tpp::fw::Glow glow{parts.led};                ///< Smooth changes of the LED.

  /// The device has started: nobody is there yet. It asks for the computer all the time, to notice when it is gone without a word.
  void started() { runner().check_peer(true); link_lost(); }
  /// The computer is there and has said nothing: dark.
  void link_up() { glow.to(runner(), tpp::fw::kDark, 1000); }
  /// The computer is gone: what it said may be wrong by now, so the light forgets it.
  void link_lost() {
    light = buildlight_v1_Light_init_zero;
    light.phase = buildlight_v1_Light_Phase_CLEARED;
    glow.to(runner(), kAlone, 1000);
  }

  /// Answers GetLight.
  tpp::link::Rpc GetLight(const buildlight::v1::GetLightRequest&, Light& out) {
    out.phase = light.phase;
    std::memcpy(out.build, light.build, sizeof out.build);
    return tpp::link::Rpc::Ok;
  }

  /// Answers ReportBuild: shows the phase, then says what the light shows.
  tpp::link::Rpc ReportBuild(const buildlight::v1::ReportBuildRequest& report, Light& out) {
    const int phase = tpp::fw::NumberOf(report.phase);
    if (phase != light.phase) {  // the same phase again does not start the breath again
      switch (phase) {
        case buildlight_v1_Light_Phase_RUNNING: glow.breathe(runner(), kBreathLow, kBreathHigh, 4000, 600); break;
        case buildlight_v1_Light_Phase_PASSED: glow.to(runner(), kGreen, 600); break;
        case buildlight_v1_Light_Phase_FAILED: glow.to(runner(), kRed, 600); break;
        case buildlight_v1_Light_Phase_CLEARED: glow.to(runner(), tpp::fw::kDark, 1000); break;
        default: return tpp::link::Rpc::InvalidArgument;
      }
    }
    light.phase = report.phase;
    std::memcpy(light.build, report.build, sizeof light.build);
    GetLight({}, out);
    return parts.led.status() == 0 ? tpp::link::Rpc::Ok : tpp::link::Rpc::Internal;  // an LED that refuses is not a light
  }
};
