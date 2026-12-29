/* Words for a person; see words.h. */
#include "words.h"

#include <inttypes.h>
#include <stdio.h>

const char *ota_state_word(uint32_t state) {
    static const char *const kWords[] = {"none", "idle", "offered", "downloading", "verifying", "ready", "switching", "trial", "confirmed", "rolled back", "failed"};
    return state < sizeof kWords / sizeof kWords[0] ? kWords[state] : "unknown";
}

const char *ota_reason_word(uint32_t reason) {
    static const char *const kWords[] = {
        [TPP_UPDATES_REASON_NONE] = "no reason",
        [TPP_UPDATES_REASON_BUSY] = "the device is busy",
        [TPP_UPDATES_REASON_BATTERY_LOW] = "the battery is low",
        [TPP_UPDATES_REASON_ATTEMPT_ACTIVE] = "another update has not ended",
        [TPP_UPDATES_REASON_TRIAL_PENDING] = "the running program is still on trial",
        [TPP_UPDATES_REASON_TOO_MANY_FAILURES] = "five updates failed since the last restart: restart the device",
        [TPP_UPDATES_REASON_BAD_MANIFEST] = "the release is damaged",
        [TPP_UPDATES_REASON_BAD_SIGNATURE] = "the signature is wrong",
        [TPP_UPDATES_REASON_UNKNOWN_KEY] = "the device does not know the key",
        [TPP_UPDATES_REASON_WRONG_PRODUCT] = "the release is for another product",
        [TPP_UPDATES_REASON_WRONG_HARDWARE] = "the release is for another revision of the board",
        [TPP_UPDATES_REASON_WRONG_AUDIENCE] = "the release is for other devices",
        [TPP_UPDATES_REASON_UNSUPPORTED_TARGET] = "the release is for another part",
        [TPP_UPDATES_REASON_TOO_LARGE] = "the image is larger than the slot",
        [TPP_UPDATES_REASON_DOWNGRADE] = "the version is older than the running one",
        [TPP_UPDATES_REASON_SECURITY_VERSION_LOW] = "the security version is too old",
        [TPP_UPDATES_REASON_MIN_VERSION] = "the running version is too old for this release",
        [TPP_UPDATES_REASON_UNSUPPORTED_ALG] = "the device cannot check this kind of signature",
        [TPP_UPDATES_REASON_UNSUPPORTED_PLATFORM] = "the device cannot start a program on trial",
        [TPP_UPDATES_REASON_SAME_IMAGE] = "the device runs this image already",
        [TPP_UPDATES_REASON_CANCELLED] = "cancelled",
        [TPP_UPDATES_REASON_DIGEST_MISMATCH] = "the image is not the one of the release",
        [TPP_UPDATES_REASON_SIGNATURE_RECHECK] = "the signature failed at the second check",
        [TPP_UPDATES_REASON_SLOT_ERROR] = "the flash could not be written or read",
        [TPP_UPDATES_REASON_PLATFORM_REJECTED] = "the image is damaged or no program for this chip",
        [TPP_UPDATES_REASON_STORE_ERROR] = "the journal could not be written or read",
        [TPP_UPDATES_REASON_BOOT_ERROR] = "the bootloader refused the slot",
        [TPP_UPDATES_REASON_TRIAL_RESET] = "the device restarted before anybody kept the program",
        [TPP_UPDATES_REASON_HEALTH_FAILED] = "the program said that it does not work",
        [TPP_UPDATES_REASON_CONFIRM_TIMEOUT] = "nobody kept the program in time",
        [TPP_UPDATES_REASON_HOST_ROLLBACK] = "somebody asked for the old program",
        [TPP_UPDATES_REASON_NOT_SWITCHED] = "the new program never started",
        [TPP_UPDATES_REASON_VERSION_MISMATCH] = "another program started than the one offered",
    };
    return reason < sizeof kWords / sizeof kWords[0] && kWords[reason] != NULL ? kWords[reason] : "a reason that this sender does not know";
}

const char *ota_version_text(const tpp_updates_version *v, char text[24]) {
    const int n = snprintf(text, 24, "%u.%u.%u", v->major, v->minor, v->revision);
    if (v->build != 0u) (void)snprintf(text + n, 24u - (size_t)n, ".%" PRIu32, v->build);
    return text;
}

void ota_status_print(const tpp_updates_status *st) {
    char a[24], b[24];
    printf("running %s (%s)\n", ota_version_text(&st->running, a), st->running_confirmed != 0u ? "kept" : "on trial");
    printf("product %.16s, board revision %" PRIu32 ", slot of %" PRIu32 " bytes\n", (const char *)st->product_id, st->hw_rev, st->slot_capacity);
    if (st->attempt_id == 0u) printf("no update yet\n");
    else printf("update %" PRIu32 ": %s to %s, %s, %" PRIu32 " of %" PRIu32 " bytes, %s\n", st->attempt_id, ota_version_text(&st->from_version, a), ota_version_text(&st->to_version, b),
                ota_state_word(st->state), st->offset, st->size, ota_reason_word(st->reason));
}
