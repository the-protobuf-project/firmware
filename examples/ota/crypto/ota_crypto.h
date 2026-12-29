/**
 * @file ota_crypto.h
 * The cryptography of an update, over PSA Crypto: SHA-256 of the image and ECDSA P-256 with SHA-256 for the signature (algorithm 2 of the updates library). The same file runs on
 * the ESP32-S3, over ESP-IDF's Mbed TLS, and on a computer. Nothing is invented here: every step is one call of the library.
 */
#ifndef OTA_CRYPTO_H_
#define OTA_CRYPTO_H_

#include <stdint.h>

#include "tpp/updates/crypto.h"
#include "tpp/updates/keys.h"

#ifdef __cplusplus
extern "C" {
#endif

/** Bytes of a public key: 4, then x and y (the uncompressed point of SEC 1). */
#define OTA_PUBLIC_KEY_BYTES 65u
/** Bytes of a private key. */
#define OTA_PRIVATE_KEY_BYTES 32u
/** Bytes of a signature: r, then s. */
#define OTA_SIGNATURE_BYTES 64u

/** The public keys that a device trusts. */
typedef struct ota_keys {
    const tpp_updates_key_entry *rows; /**< the rows */
    uint32_t count;                    /**< how many */
} ota_keys;

/** The keys of this build: the file that "ota_release key" wrote. */
extern const ota_keys ota_trusted_keys;

/** Starts the library and fills out; keys must outlive it. TPP_UPDATES_OK, or IO when the library does not start. */
int32_t ota_crypto_open(tpp_updates_crypto_ops *out, const ota_keys *keys);

#ifdef __cplusplus
}
#endif

#endif /* OTA_CRYPTO_H_ */
