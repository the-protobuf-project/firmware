// WRITTEN BY HAND for protoc-gen-firmware, which will write this file (it does not yet): the wiring table of Blink, from firmware.test-pin.yaml (pin 2 is a TEST PIN, no board's LED).
// The row type is the device library's own: tpp::fw::Wire (tpp/firmware/wiring.hpp).

#ifndef BLINK_WIRING_HPP_
#define BLINK_WIRING_HPP_

#include <cstddef>
#include <tpp/firmware/wiring.hpp>

namespace blink {

/// The wired pins of the project, from the wiring file.
inline constexpr tpp::fw::Wire kWiring[] = {
    {.part = "led", .pin = 2, .role = tpp::fw::Role::Output, .safe = 0, .needs_link = false},
};
/// How many pins are wired.
inline constexpr std::size_t kWiringCount = 1;

}  // namespace blink

#endif  // BLINK_WIRING_HPP_
