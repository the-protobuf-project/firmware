// sim.cpp: the simulated chip: defines the functions of tpp/hw.h over arrays of levels, and the inspection functions of sim.hpp.
// It supports an output and the three inputs; open drain is answered UNSUPPORTED.
#include "sim/sim.hpp"

#include "tpp/hw.h"

namespace tpp::fw::sim {
namespace {
constexpr std::int32_t kUnset = -1;  // the mode of a pin that was not set up
bool g_wired[kPins];                 // pins the owner's wiring names
std::int32_t g_mode[kPins];          // kUnset, or the tpp_hw_pin_mode the pin was set up in
std::int32_t g_level[kPins];         // their levels
Write g_log[kLogSize];               // the first kLogSize actions
std::size_t g_count = 0;             // all actions
std::size_t g_refused = 0;           // refused functions

/// Logs an action.
void note(std::uint32_t pin, std::int32_t level, bool setup) {
  if (g_count < kLogSize) g_log[g_count] = Write{pin, level, setup};
  ++g_count;
}
/// Counts a refusal and gives its code.
std::int32_t refuse(std::int32_t code) {
  ++g_refused;
  return code;
}
}  // namespace

void reset() {
  for (std::uint32_t i = 0; i < kPins; ++i) {
    g_wired[i] = false;
    g_mode[i] = kUnset;
    g_level[i] = 0;
  }
  g_count = g_refused = 0;
}
bool wire(std::uint32_t pin) { return pin < kPins && (g_wired[pin] = true); }
bool is_output(std::uint32_t pin) { return pin < kPins && g_wired[pin] && g_mode[pin] == TPP_HW_PIN_OUTPUT; }
std::int32_t level(std::uint32_t pin) { return pin < kPins && g_wired[pin] ? g_level[pin] : 0; }
std::size_t write_count() { return g_count; }
Write write_at(std::size_t i) { return i < g_count && i < kLogSize ? g_log[i] : Write{}; }
std::size_t refusals() { return g_refused; }

}  // namespace tpp::fw::sim

using namespace tpp::fw::sim;

extern "C" int32_t tpp_hw_pin_setup(uint32_t pin, tpp_hw_pin_mode mode, int32_t start_level) {
  if (pin >= kPins || !g_wired[pin]) return refuse(TPP_LINK_E_INVALID_ARGUMENT);
  std::int32_t level = 0;  // an input rests low, or high when pulled up
  switch (mode) {
    case TPP_HW_PIN_INPUT:
    case TPP_HW_PIN_INPUT_PULL_DOWN: break;
    case TPP_HW_PIN_INPUT_PULL_UP: level = 1; break;
    case TPP_HW_PIN_OUTPUT:
      if (start_level != 0 && start_level != 1) return refuse(TPP_LINK_E_INVALID_ARGUMENT);
      level = start_level;
      break;
    case TPP_HW_PIN_OUTPUT_OPEN_DRAIN: return refuse(TPP_LINK_E_UNSUPPORTED);
    default: return refuse(TPP_LINK_E_INVALID_ARGUMENT);
  }
  g_mode[pin] = mode;
  g_level[pin] = level;
  note(pin, level, true);
  return TPP_LINK_OK;
}

extern "C" int32_t tpp_hw_pin_write(uint32_t pin, int32_t level) {
  if (pin >= kPins || !g_wired[pin] || (level != 0 && level != 1)) return refuse(TPP_LINK_E_INVALID_ARGUMENT);
  if (g_mode[pin] != TPP_HW_PIN_OUTPUT) return refuse(TPP_LINK_E_BAD_STATE);
  g_level[pin] = level;
  note(pin, level, false);
  return TPP_LINK_OK;
}

extern "C" int32_t tpp_hw_pin_read(uint32_t pin, int32_t* level) {
  if (pin >= kPins || !g_wired[pin] || level == nullptr) return refuse(TPP_LINK_E_INVALID_ARGUMENT);
  *level = g_level[pin];
  return TPP_LINK_OK;
}
