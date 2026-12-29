/**
 * @file make.h
 * Makes a release file: the manifest is written once, the device's 108 bytes are derived from it, and each of the two byte strings is signed with a key of its own.
 */
#ifndef OTA_MAKE_H_
#define OTA_MAKE_H_

#include "device_part.h"
#include "release.h"
#include "sign.h"

#ifdef __cplusplus
extern "C" {
#endif

/** What a release says. */
typedef struct ota_facts {
    const uint8_t *image;             /**< the bytes of the image */
    size_t size;                      /**< how many */
    tpp_updates_version version;      /**< the version of the image */
    tpp_updates_version min_version;  /**< the lowest version that may take it; all zero for any */
    uint8_t vendor[16];               /**< who made the device */
    uint8_t product[16];              /**< which product it is for */
    int64_t sequence;                 /**< the number of the manifest: higher than that of every release before */
    int64_t expires;                  /**< seconds since 1970 when the release ends; 0 for never */
    uint32_t security_version;        /**< the device refuses a release below the highest that it has kept */
    uint32_t hw_mask;                 /**< bit n: for revision n of the board */
    uint32_t key_id;                  /**< the number of the device's key */
} ota_facts;

/** Fills m from the facts. 0, or -1 when the library made no digest. */
int ota_manifest_fill(ota_manifest *m, const ota_facts *facts);
/** Makes the file for m into out (OTA_RELEASE_MAX bytes) and its size into size. NULL, or what is wrong. */
const char *ota_release_make(const ota_manifest *m, const ota_facts *facts, const uint8_t device_key[OTA_PRIVATE_KEY_BYTES], const uint8_t release_key[OTA_PRIVATE_KEY_BYTES], uint8_t *out,
                             size_t *size);

#ifdef __cplusplus
}
#endif

#endif /* OTA_MAKE_H_ */
