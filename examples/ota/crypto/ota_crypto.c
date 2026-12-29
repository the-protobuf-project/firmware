/* The digest and the signature check over PSA Crypto; see ota_crypto.h. */
#include "ota_crypto.h"

#include <string.h>

#include "mbedtls/constant_time.h"
#include "psa/crypto.h"

_Static_assert(sizeof(psa_hash_operation_t) <= TPP_UPDATES_SHA256_CTX_MAX, "the core keeps the state of the hash");

static uint32_t hash_size(void *user) { return (void)user, (uint32_t)sizeof(psa_hash_operation_t); }

static int32_t result(psa_status_t st) { return st == PSA_SUCCESS ? TPP_UPDATES_OK : TPP_UPDATES_E_IO; }

static int32_t hash_start(void *user, void *ctx) {
    psa_hash_operation_t *op = (psa_hash_operation_t *)ctx;
    (void)user;
    *op = psa_hash_operation_init();
    return result(psa_hash_setup(op, PSA_ALG_SHA_256));
}

static int32_t hash_update(void *user, void *ctx, const uint8_t *data, uint32_t len) { return (void)user, result(psa_hash_update((psa_hash_operation_t *)ctx, data, len)); }

static int32_t hash_finish(void *user, void *ctx, uint8_t out[32]) {
    size_t n = 0u;
    (void)user;
    return result(psa_hash_finish((psa_hash_operation_t *)ctx, out, 32u, &n));
}

static int32_t verify(void *user, uint32_t alg, uint32_t key_id, const uint8_t *msg, uint32_t msg_len, const uint8_t *sig, uint32_t sig_len) {
    const ota_keys *keys = (const ota_keys *)user;
    const tpp_updates_key_entry *row = NULL;
    psa_key_attributes_t how = PSA_KEY_ATTRIBUTES_INIT;
    psa_key_id_t key = 0;
    psa_status_t st;
    if (alg != TPP_UPDATES_SIG_ECDSA_P256) return TPP_UPDATES_E_UNSUPPORTED;
    for (uint32_t i = 0u; i < keys->count; i++)
        if (keys->rows[i].key_id == key_id && keys->rows[i].alg == alg) row = &keys->rows[i];
    if (row == NULL) return TPP_UPDATES_E_UNKNOWN_KEY;
    if (sig_len != OTA_SIGNATURE_BYTES) return TPP_UPDATES_E_BAD_SIGNATURE;
    psa_set_key_type(&how, PSA_KEY_TYPE_ECC_PUBLIC_KEY(PSA_ECC_FAMILY_SECP_R1));
    psa_set_key_bits(&how, 256u);
    psa_set_key_usage_flags(&how, PSA_KEY_USAGE_VERIFY_MESSAGE);
    psa_set_key_algorithm(&how, PSA_ALG_ECDSA(PSA_ALG_SHA_256));
    if (psa_import_key(&how, row->key, row->key_len, &key) != PSA_SUCCESS) return TPP_UPDATES_E_UNKNOWN_KEY; /* the row holds no point of the curve */
    st = psa_verify_message(key, PSA_ALG_ECDSA(PSA_ALG_SHA_256), msg, msg_len, sig, sig_len);
    (void)psa_destroy_key(key);
    return st == PSA_SUCCESS ? TPP_UPDATES_OK : TPP_UPDATES_E_BAD_SIGNATURE; /* also when the library fails: what is not proved is refused */
}

static int32_t equal(void *user, const uint8_t *a, const uint8_t *b, uint32_t len) { return (void)user, mbedtls_ct_memcmp(a, b, len) == 0 ? 1 : 0; }

int32_t ota_crypto_open(tpp_updates_crypto_ops *out, const ota_keys *keys) {
    memset(out, 0, sizeof *out);
    out->struct_size = (uint32_t)sizeof *out, out->abi_version = TPP_UPDATES_ABI_VERSION, out->user = (void *)(uintptr_t)keys;
    out->sig_algs = 1u << TPP_UPDATES_SIG_ECDSA_P256;
    out->sha256_ctx_size = hash_size, out->sha256_start = hash_start, out->sha256_update = hash_update, out->sha256_finish = hash_finish;
    out->verify = verify, out->equal = equal;
    return result(psa_crypto_init());
}
