/**
 * @file words.h
 * The states, the reasons and the outcomes of an update as words for a person.
 */
#ifndef OTA_SENDER_WORDS_H_
#define OTA_SENDER_WORDS_H_

#include <stdint.h>

#include "tpp/updates/core.h"

/** The name of a tpp_updates_state. */
const char *ota_state_word(uint32_t state);
/** What a tpp_updates_reason means. */
const char *ota_reason_word(uint32_t reason);
/** Writes v as "1.2.3" into text, and "1.2.3.4" when it has a build number. Returns text. */
const char *ota_version_text(const tpp_updates_version *v, char text[24]);
/** Prints what the device says about itself and its latest attempt, one fact on a line. */
void ota_status_print(const tpp_updates_status *st);

#endif /* OTA_SENDER_WORDS_H_ */
