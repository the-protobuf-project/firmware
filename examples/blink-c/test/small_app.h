/** @file small_app.h What small_app.c did, and what it is to answer. */
#ifndef BLINK_C_TEST_SMALL_APP_H_
#define BLINK_C_TEST_SMALL_APP_H_

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** The counts of the owner's functions, and the next answer of GetLed. */
typedef struct small_seen {
  int32_t answer;  /**< What get_led returns. */
  uint32_t alarms; /**< Alarms that ran. */
  int started;     /**< Calls of started. */
  int up;          /**< Calls of link_up. */
  int lost;        /**< Calls of link_lost. */
} small_seen;

/** The one of the program. */
extern small_seen small;

#ifdef __cplusplus
}
#endif

#endif /* BLINK_C_TEST_SMALL_APP_H_ */
