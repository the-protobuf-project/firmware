/**
 * @file host_config.h
 * What a computer builds of Mbed TLS 4 (tf-psa-crypto): only what ota_crypto.c and the signing command ask for. The board uses ESP-IDF's own configuration.
 */
#ifndef OTA_CRYPTO_HOST_CONFIG_H_
#define OTA_CRYPTO_HOST_CONFIG_H_

/** The hash. */
#define PSA_WANT_ALG_SHA_256 1
/** The signature. */
#define PSA_WANT_ALG_ECDSA 1
/** The curve P-256. */
#define PSA_WANT_ECC_SECP_R1_256 1
/** Public keys. */
#define PSA_WANT_KEY_TYPE_ECC_PUBLIC_KEY 1
/** Private keys. */
#define PSA_WANT_KEY_TYPE_ECC_KEY_PAIR_BASIC 1
/** A new key pair. */
#define PSA_WANT_KEY_TYPE_ECC_KEY_PAIR_GENERATE 1
/** A private key that comes from the file. */
#define PSA_WANT_KEY_TYPE_ECC_KEY_PAIR_IMPORT 1
/** A private key that goes into the file. */
#define PSA_WANT_KEY_TYPE_ECC_KEY_PAIR_EXPORT 1
/** The PSA API itself. */
#define MBEDTLS_PSA_CRYPTO_C
/** random_host.c gives the random numbers. */
#define MBEDTLS_PSA_CRYPTO_EXTERNAL_RNG

#endif /* OTA_CRYPTO_HOST_CONFIG_H_ */
