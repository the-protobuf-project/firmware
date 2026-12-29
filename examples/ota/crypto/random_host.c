/* The random bytes of a computer for Mbed TLS: the operating system's generator. The board does not build this file. */
#include <sys/random.h>
#include <unistd.h>

#include "psa/crypto.h"

/** What Mbed TLS asks for random bytes (MBEDTLS_PSA_CRYPTO_EXTERNAL_RNG in host_config.h). */
psa_status_t mbedtls_psa_external_get_random(mbedtls_psa_external_random_context_t *context, uint8_t *output, size_t output_size, size_t *output_length);

psa_status_t mbedtls_psa_external_get_random(mbedtls_psa_external_random_context_t *context, uint8_t *output, size_t output_size, size_t *output_length) {
    size_t done = 0u;
    (void)context;
    *output_length = 0u;
    while (done < output_size) {
        const size_t part = output_size - done < 256u ? output_size - done : 256u; /* the most that getentropy gives at once */
        if (getentropy(output + done, part) != 0) return PSA_ERROR_INSUFFICIENT_ENTROPY;
        done += part;
    }
    *output_length = output_size;
    return PSA_SUCCESS;
}
