// parts.hpp: the parts the owner can wire to a chip. A part is the code for one thing on a pin: an LED, a sensor. It talks to the chip only through tpp/hw.h.
#ifndef TPP_FW_PARTS_HPP_
#define TPP_FW_PARTS_HPP_

#include <cstdint>

#include "tpp/hw.h"

namespace tpp::fw {

/// What every part has: the runner calls start() once, before the first message, so that a part is in its safe state from then on.
class Part {
 public:
  /// Puts the part in its safe state; 0 or a negative Link error code. Called by the runner.
  virtual int32_t start() = 0;
  /// Parts are not deleted through this type.
  virtual ~Part() = default;
};

/// An output pin that drives a part with two states, such as an LED. High is on.
class Output final : public Part {
 public:
  /// A part on pin; safe_on says which level the runner gives it at start (false: off).
  constexpr explicit Output(std::uint32_t pin, bool safe_on = false) : pin_(pin), safe_on_(safe_on) {}
  /// Makes the pin an output at the safe level, in one action (see tpp_hw_pin_setup); on_ then follows the pin.
  int32_t start() override {
    last_ = tpp_hw_pin_setup(pin_, TPP_HW_PIN_OUTPUT, safe_on_ ? 1 : 0);
    if (last_ == 0) on_ = safe_on_;
    return last_;
  }
  /// Switches the part on or off. A refusal of the hw leaves is_on() as it was and shows in status().
  void set(bool on) {
    last_ = tpp_hw_pin_write(pin_, on ? 1 : 0);
    if (last_ == 0) on_ = on;
  }
  /// True when the part is on, as far as the last accepted action left it.
  bool is_on() const { return on_; }
  /// The result of the last hw call of this part: 0 or a negative Link error code.
  int32_t status() const { return last_; }
  /// The pin, for the wiring table and for tests.
  std::uint32_t pin() const { return pin_; }

 private:
  std::uint32_t pin_;   ///< The pin.
  bool safe_on_;        ///< The level at start: true is high.
  bool on_ = false;     ///< What the pin was last given.
  int32_t last_ = 0;    ///< The last hw result.
};

/// One line of the wiring: a part's name and the pin it is on.
struct Wired {
  const char* part;    ///< The name of the part, as firmware.yaml gives it.
  std::uint32_t pin;   ///< The pin.
};

}  // namespace tpp::fw

#endif  // TPP_FW_PARTS_HPP_
