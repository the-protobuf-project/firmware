// sim.hpp: the simulated chip behind tpp/hw.h: pin levels in an array, a log of every write, and refusal of a pin that is not in the wiring.
#ifndef TPP_FW_SIM_SIM_HPP_
#define TPP_FW_SIM_SIM_HPP_

#include <cstddef>
#include <cstdint>

namespace tpp::fw::sim {

inline constexpr std::uint32_t kPins = 16;       ///< Pins the simulated chip has: 0..15.
inline constexpr std::size_t kLogSize = 64;      ///< Writes the log holds; later ones are counted but not kept.

/// One action on a pin: a pin set up in a mode (setup) or a level written.
struct Write {
  std::uint32_t pin = 0;   ///< The pin.
  std::int32_t level = 0;  ///< The level it was given.
  bool setup = false;      ///< True for the action that set the pin up.
};

/// Forgets everything: no pin is in the wiring, no pin is set up, the log is empty.
void reset();
/// Puts pin in the wiring (the part the owner declared on it); false when the chip has no such pin.
bool wire(std::uint32_t pin);
/// True when pin is in the wiring and was made an output.
bool is_output(std::uint32_t pin);
/// The level of pin (0 for a pin that is not in the wiring).
std::int32_t level(std::uint32_t pin);
/// How many actions were logged since reset (also those past kLogSize).
std::size_t write_count();
/// The i-th logged action; a zero Write when i is past the log.
Write write_at(std::size_t i);
/// How many hw functions were refused since reset (a pin not in the wiring, a bad level, a write before setup as an output, a mode the chip lacks).
std::size_t refusals();

}  // namespace tpp::fw::sim

#endif  // TPP_FW_SIM_SIM_HPP_
