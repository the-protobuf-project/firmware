// app.hpp: ALL the code the owner writes for the light. Nothing here is about updates, but for works().
#ifndef OTALIGHT_OWNER_APP_HPP_
#define OTALIGHT_OWNER_APP_HPP_

#include <cstring>

#include "program.hpp"

/// The owner's application: a light that breathes in the colour of its version.
struct App : otalight::v1::OtalightApp<App> {
  const Program* program = &kPrograms[OTA_PROGRAM - 1];  ///< The version of this build.
  tpp::fw::Glow glow{parts.led};                         ///< Smooth changes of the LED.

  /// The device has started: the light breathes, with or without a computer.
  void started() { glow.breathe(runner(), program->low, program->high, 4000, 600); }

  /// Says whether this program works. While it is new and on trial, only a true answer lets a person keep it. A real product looks at what matters to it: its sensors,
  /// its network. This one asks for a link that is open and an LED that answers.
  bool works() { return program->works && runner().serving() && parts.led.status() == 0; }

  /// Answers GetLight.
  tpp::link::Rpc GetLight(const otalight::v1::GetLightRequest&, otalight::v1::Light& out) {
    std::memcpy(out.firmware_version, program->version, sizeof program->version);
    out.color = program->color;
    return tpp::link::Rpc::Ok;
  }
};

#endif  // OTALIGHT_OWNER_APP_HPP_
