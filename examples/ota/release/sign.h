/**
 * @file sign.h
 * The key pair of a sample and the signature with it, over PSA Crypto: ECDSA P-256 with SHA-256. For a sample: the private key is a plain file, and whoever has the file can
 * update the devices that trust it. A product keeps such a key in a device made for keys, and asks that device to sign.
 */
#ifndef OTA_SIGN_H_
#define OTA_SIGN_H_

#include <stddef.h>
#include <stdint.h>

#include "ota_crypto.h"

#ifdef __cplusplus
extern "C" {
#endif

/** Makes a key pair. The private half goes to private_path, a new file that only its owner can read; the public half goes to public_path: as C source for the
 * image, under the number key_id, when the name ends in ".c", else as a line of hexadecimal for the sender. Neither is printed. A file that is there is never written over. 0, or -1 with a line on stderr. */
int ota_key_make(const char *private_path, const char *public_path, uint32_t key_id);
/** Reads a private key. Refuses a file that others can read. 0, or -1 with a line on stderr. The caller calls ota_forget when it is done. */
int ota_key_read(const char *private_path, uint8_t key[OTA_PRIVATE_KEY_BYTES]);
/** Reads a public key from a line of hexadecimal. 0, or -1 with a line on stderr. */
int ota_public_read(const char *path, uint8_t key[OTA_PUBLIC_KEY_BYTES]);
/** Signs message with key. 0, or -1. */
int ota_sign(const uint8_t key[OTA_PRIVATE_KEY_BYTES], const uint8_t *message, size_t size, uint8_t signature[OTA_SIGNATURE_BYTES]);
/** Overwrites secret bytes, in a way that the compiler keeps. */
void ota_forget(void *secret, size_t size);

#ifdef __cplusplus
}
#endif

#endif /* OTA_SIGN_H_ */
