/* The key pair and the signature; see sign.h. */
#include "sign.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "psa/crypto.h"

#define TEXT (2u * OTA_PRIVATE_KEY_BYTES + 1u) /* the file: the key in hexadecimal and a new line */

void ota_forget(void *secret, size_t size) {
    volatile uint8_t *p = (volatile uint8_t *)secret;
    while (size-- != 0u) *p++ = 0u;
}

static psa_key_attributes_t kind(psa_key_usage_t usage) {
    psa_key_attributes_t how = PSA_KEY_ATTRIBUTES_INIT;
    psa_set_key_type(&how, PSA_KEY_TYPE_ECC_KEY_PAIR(PSA_ECC_FAMILY_SECP_R1));
    psa_set_key_bits(&how, 256u);
    psa_set_key_usage_flags(&how, usage);
    psa_set_key_algorithm(&how, PSA_ALG_ECDSA(PSA_ALG_SHA_256));
    return how;
}

/* Writes size bytes to a new file with this mode; a file that is there is left alone. */
static int write_new(const char *path, mode_t mode, const char *text, size_t size) {
    const int fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, mode);
    int ok;
    if (fd < 0) return fprintf(stderr, "ota: cannot make %s: %s\n", path, strerror(errno)), -1;
    ok = fchmod(fd, mode) == 0 && write(fd, text, size) == (ssize_t)size;
    if (close(fd) != 0) ok = 0;
    if (!ok) (void)unlink(path), fprintf(stderr, "ota: cannot write %s\n", path);
    return ok ? 0 : -1;
}

static void put_hex(char *text, const uint8_t *bytes, uint32_t size) {
    for (uint32_t i = 0u; i < size; i++) (void)snprintf(text + 2u * i, 3u, "%02x", bytes[i]);
    text[2u * size] = '\n';
}

static int write_public(const char *path, uint32_t key_id, const uint8_t key[OTA_PUBLIC_KEY_BYTES]) {
    char text[1536];
    const size_t end = strlen(path);
    int n;
    if (end < 2u || strcmp(path + end - 2u, ".c") != 0) return put_hex(text, key, OTA_PUBLIC_KEY_BYTES), write_new(path, 0644, text, 2u * OTA_PUBLIC_KEY_BYTES + 1u);
    n = snprintf(text, sizeof text, "/* The public key that this device trusts, written by \"ota_release key\". It is not a secret. */\n#include \"ota_crypto.h\"\n\n"
                                        "static const uint8_t g_key[OTA_PUBLIC_KEY_BYTES] = {");
    for (uint32_t i = 0u; i < OTA_PUBLIC_KEY_BYTES; i++) n += snprintf(text + n, sizeof text - (size_t)n, "%s0x%02X,", i % 16u == 0u ? "\n    " : " ", key[i]);
    n += snprintf(text + n, sizeof text - (size_t)n, "\n};\nstatic const tpp_updates_key_entry g_rows[] = {\n    TPP_UPDATES_KEY(%u, TPP_UPDATES_SIG_ECDSA_P256, g_key, sizeof g_key),\n};\n"
                                                     "const ota_keys ota_trusted_keys = {g_rows, 1u};\n", (unsigned)key_id);
    return write_new(path, 0644, text, (size_t)n);
}

int ota_key_make(const char *private_path, const char *public_path, uint32_t key_id) {
    const psa_key_attributes_t how = kind(PSA_KEY_USAGE_EXPORT | PSA_KEY_USAGE_SIGN_MESSAGE);
    uint8_t secret[OTA_PRIVATE_KEY_BYTES] = {0}, open_key[OTA_PUBLIC_KEY_BYTES];
    char text[TEXT + 1u];
    size_t n = 0u, m = 0u;
    psa_key_id_t key = 0;
    int rc = -1;
    if (key_id == 0u || tpp_updates_key_id_is_test(key_id)) return fprintf(stderr, "ota: the number of a key is 1 to 4294967279\n"), -1;
    if (access(public_path, F_OK) == 0) return fprintf(stderr, "ota: %s is there already; nothing was changed\n", public_path), -1;
    if (psa_crypto_init() != PSA_SUCCESS || psa_generate_key(&how, &key) != PSA_SUCCESS) return fprintf(stderr, "ota: the library made no key\n"), -1;
    if (psa_export_key(key, secret, sizeof secret, &n) == PSA_SUCCESS && n == sizeof secret && psa_export_public_key(key, open_key, sizeof open_key, &m) == PSA_SUCCESS && m == sizeof open_key) {
        put_hex(text, secret, sizeof secret);
        rc = write_new(private_path, 0600, text, TEXT);
        if (rc == 0) rc = write_public(public_path, key_id, open_key);
    }
    ota_forget(secret, sizeof secret);
    ota_forget(text, sizeof text);
    (void)psa_destroy_key(key);
    return rc;
}

static int digit(char c) { return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : -1; }

static int from_hex(const char *text, uint8_t *out, uint32_t size) {
    for (uint32_t i = 0u; i < size; i++) {
        const int hi = digit(text[2u * i]), lo = digit(text[2u * i + 1u]);
        if (hi < 0 || lo < 0) return -1;
        out[i] = (uint8_t)(hi * 16 + lo);
    }
    return 0;
}

int ota_public_read(const char *path, uint8_t key[OTA_PUBLIC_KEY_BYTES]) {
    char text[2u * OTA_PUBLIC_KEY_BYTES + 2u] = {0};
    const int fd = open(path, O_RDONLY);
    const ssize_t n = fd < 0 ? -1 : read(fd, text, sizeof text);
    if (fd >= 0) (void)close(fd);
    if (n == (ssize_t)(2u * OTA_PUBLIC_KEY_BYTES + 1u) && from_hex(text, key, OTA_PUBLIC_KEY_BYTES) == 0 && key[0] == 4u) return 0;
    return fprintf(stderr, "ota: %s holds no public key\n", path), -1;
}

int ota_key_read(const char *private_path, uint8_t key[OTA_PRIVATE_KEY_BYTES]) {
    char text[TEXT + 1u] = {0};
    struct stat st;
    const int fd = open(private_path, O_RDONLY);
    int bad = fd < 0 || fstat(fd, &st) != 0;
    if (bad) fprintf(stderr, "ota: cannot open the private key %s: %s\n", private_path, strerror(errno));
    else if ((st.st_mode & (S_IRWXG | S_IRWXO)) != 0) bad = 1, fprintf(stderr, "ota: others can read %s: run chmod 600 on it, and make a new key if somebody may have read it\n", private_path);
    else if (read(fd, text, sizeof text) != (ssize_t)TEXT) bad = 1, fprintf(stderr, "ota: %s holds no private key\n", private_path);
    if (fd >= 0) (void)close(fd);
    if (!bad && from_hex(text, key, OTA_PRIVATE_KEY_BYTES) != 0) bad = 1, fprintf(stderr, "ota: %s holds no private key\n", private_path);
    ota_forget(text, sizeof text);
    return bad ? -1 : 0;
}

int ota_sign(const uint8_t key[OTA_PRIVATE_KEY_BYTES], const uint8_t *message, size_t size, uint8_t signature[OTA_SIGNATURE_BYTES]) {
    const psa_key_attributes_t how = kind(PSA_KEY_USAGE_SIGN_MESSAGE);
    psa_key_id_t id = 0;
    size_t n = 0u;
    int ok = psa_crypto_init() == PSA_SUCCESS && psa_import_key(&how, key, OTA_PRIVATE_KEY_BYTES, &id) == PSA_SUCCESS;
    ok = ok && psa_sign_message(id, PSA_ALG_ECDSA(PSA_ALG_SHA_256), message, size, signature, OTA_SIGNATURE_BYTES, &n) == PSA_SUCCESS && n == OTA_SIGNATURE_BYTES;
    (void)psa_destroy_key(id);
    return ok ? 0 : -1;
}
