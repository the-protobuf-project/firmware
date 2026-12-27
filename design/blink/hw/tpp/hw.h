/* hw.h: the hardware functions a framework gives, only what Blink needs. A framework (esp-idf, arduino, ...) or the simulator in sim/ defines them.
 * The error codes are the one thing hw takes from Link (tpp/link/codes.h): each function returns 0 (TPP_LINK_OK) or one of Link's negative codes (TPP_LINK_E_*).
 * Nothing else of Link is included here. Time is not here: it is a parameter, as in Link. */
#ifndef TPP_HW_H_
#define TPP_HW_H_

#include <stdint.h>

#include "tpp/link/codes.h"

#ifdef __cplusplus
extern "C" {
#endif

/** How a pin is set up. */
typedef enum tpp_hw_pin_mode {
  TPP_HW_PIN_INPUT,             /**< An input with nothing pulling it. */
  TPP_HW_PIN_INPUT_PULL_UP,     /**< An input pulled to high when nothing drives it. */
  TPP_HW_PIN_INPUT_PULL_DOWN,   /**< An input pulled to low when nothing drives it. */
  TPP_HW_PIN_OUTPUT,            /**< An output that drives high and low. */
  TPP_HW_PIN_OUTPUT_OPEN_DRAIN  /**< An output that pulls low and lets go for high. */
} tpp_hw_pin_mode;

/**
 * Sets pin up in mode in one action. For an output, start_level (0 low, 1 high) is the level from this action on, so the pin never shows another level;
 * an input ignores start_level. INVALID_ARGUMENT when the wiring has no such pin, the mode is not one of tpp_hw_pin_mode, or an output gets a level that is
 * neither 0 nor 1. UNSUPPORTED when the hardware cannot do the mode.
 */
int32_t tpp_hw_pin_setup(uint32_t pin, tpp_hw_pin_mode mode, int32_t start_level);

/** Drives an output pin to level (0 low, 1 high). INVALID_ARGUMENT for a pin not in the wiring or a level that is neither; BAD_STATE when it is not an output yet. */
int32_t tpp_hw_pin_write(uint32_t pin, int32_t level);

/** Reads the level of pin into *level (0 or 1; an output reads back what it drives). INVALID_ARGUMENT for a pin not in the wiring or a NULL level. */
int32_t tpp_hw_pin_read(uint32_t pin, int32_t* level);

#ifdef __cplusplus
}
#endif

#endif /* TPP_HW_H_ */
