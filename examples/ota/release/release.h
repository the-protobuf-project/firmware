/**
 * @file release.h
 * A release on a computer: the signed description of one image. The file is a message that is LOCAL to this sample (proto/otalocal/v1/release.proto): the manifest after RFC 9124 in
 * its envelope, as protobuf, and beside it the 108 bytes that the device checks, with a signature each. Everything that reads a release goes through ota_release_read, so another
 * file format needs a change in one place. Knows nothing of an application.
 */
#ifndef OTA_RELEASE_H_
#define OTA_RELEASE_H_

#include <stddef.h>
#include <stdint.h>

#include "ota_crypto.h"
#include "tpp/updates/manifest.h"

#ifdef __cplusplus
extern "C" {
#endif

/** The most bytes of a release file. */
#define OTA_RELEASE_MAX 4096u

/** A release that was checked: what the sender offers to a device, and what a person wants to know. */
typedef struct ota_release {
    uint32_t key_id;                                   /**< which public key of the device proves the signature */
    uint8_t body[TPP_UPDATES_MANIFEST_BODY_BYTES];     /**< the bytes that the device checks */
    uint8_t signature[TPP_UPDATES_MANIFEST_SIG_BYTES]; /**< the signature over them */
    tpp_updates_manifest says;                         /**< the body, read by its fields */
    int64_t sequence;                                  /**< the number of the manifest; only the envelope has it */
    int64_t expires;                                   /**< seconds since 1970 when the release ends, 0 for never; only the envelope has it */
} ota_release;

/**
 * Checks a release file in memory: the signature of the envelope by the key trust; that the manifest uses nothing that the device cannot carry; that it has not expired at now
 * (seconds since 1970); and that the device's 108 bytes say what the manifest says. NULL when all holds and out is filled, else what is wrong. The signature over the 108 bytes is
 * not checked: only the device's answer counts. security_version and the revisions of the board are in the 108 bytes alone: the manifest has no field for them.
 */
const char *ota_release_check(const uint8_t *file, size_t size, const uint8_t trust[OTA_PUBLIC_KEY_BYTES], int64_t now, ota_release *out);
/** Reads the file at path and checks it as above, with the public key in the file trust_path and the clock of this computer. 0, or -1 with a line on stderr. */
int ota_release_read(const char *path, const char *trust_path, ota_release *out);

/** Reads a file of at most max bytes into memory that the caller frees. NULL with a line on stderr when it cannot. */
uint8_t *ota_file_read(const char *path, size_t max, size_t *size);
/** The SHA-256 of bytes. 0, or -1. */
int ota_digest(const uint8_t *bytes, size_t size, uint8_t out[32]);
/** Reads "1.2.3" or "1.2.3.4". 0, or -1 when text is no version. */
int ota_version_parse(const char *text, tpp_updates_version *out);
/** The version that an ESP-IDF image carries (PROJECT_VER). 0, or -1 when image is no such image or its version is not one. */
int ota_image_version(const uint8_t *image, size_t size, tpp_updates_version *out);

#ifdef __cplusplus
}
#endif

#endif /* OTA_RELEASE_H_ */
