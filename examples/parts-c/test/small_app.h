/** @file small_app.h What small_app.c saw. */
#ifndef GADGET_C_TEST_SMALL_APP_H_
#define GADGET_C_TEST_SMALL_APP_H_

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** What the owner's functions noted. */
typedef struct small_seen {
  uint32_t presses; /**< Calls of button_pressed. */
  bool down;        /**< tpp_fw_button_is_pressed inside button_pressed. */
  int32_t set;      /**< What tpp_fw_dimmer_set gave there. */
} small_seen;

/** The one of the program. */
extern small_seen small;

#ifdef __cplusplus
}
#endif

#endif /* GADGET_C_TEST_SMALL_APP_H_ */
