/* Files, digests and versions; see release.h. */
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "psa/crypto.h"
#include "release.h"

uint8_t *ota_file_read(const char *path, size_t max, size_t *size) {
    FILE *f = fopen(path, "rb");
    uint8_t *bytes = NULL;
    long end = -1;
    if (f == NULL) return fprintf(stderr, "ota: cannot open %s: %s\n", path, strerror(errno)), NULL;
    if (fseek(f, 0, SEEK_END) == 0) end = ftell(f);
    if (end > 0 && (size_t)end <= max && fseek(f, 0, SEEK_SET) == 0) bytes = (uint8_t *)malloc((size_t)end);
    if (bytes != NULL && fread(bytes, 1, (size_t)end, f) != (size_t)end) free(bytes), bytes = NULL;
    (void)fclose(f);
    if (bytes == NULL) return fprintf(stderr, "ota: %s is empty, larger than %zu bytes, or cannot be read\n", path, max), NULL;
    *size = (size_t)end;
    return bytes;
}

int ota_digest(const uint8_t *bytes, size_t size, uint8_t out[32]) {
    size_t n = 0u;
    return psa_crypto_init() == PSA_SUCCESS && psa_hash_compute(PSA_ALG_SHA_256, bytes, size, out, 32u, &n) == PSA_SUCCESS && n == 32u ? 0 : -1;
}

int ota_version_parse(const char *text, tpp_updates_version *out) {
    static const unsigned long kMax[4] = {255u, 255u, 65535u, 4294967295u};
    unsigned long v[4] = {0u, 0u, 0u, 0u};
    unsigned n = 0u;
    const char *p = text;
    for (;;) {
        char *end = NULL;
        if (n == 4u || *p < '0' || *p > '9') return -1;
        errno = 0;
        v[n] = strtoul(p, &end, 10);
        if (errno != 0 || v[n] > kMax[n]) return -1;
        n++, p = end;
        if (*p != '.') break;
        p++;
    }
    if (*p != '\0' || n < 3u) return -1;
    out->major = (uint8_t)v[0], out->minor = (uint8_t)v[1], out->revision = (uint16_t)v[2], out->build = (uint32_t)v[3];
    return 0;
}

/* An ESP-IDF image: a header of 24 bytes, the header of the first segment (8), then the description of the application (esp_app_desc_t): a magic word, 12 bytes, and the version. */
int ota_image_version(const uint8_t *image, size_t size, tpp_updates_version *out) {
    static const uint8_t kMagic[4] = {0x32, 0x54, 0xCD, 0xAB};
    char text[33] = {0};
    if (size < 32u + 48u || image[0] != 0xE9u || memcmp(image + 32, kMagic, 4) != 0) return -1;
    memcpy(text, image + 48, 32);
    return ota_version_parse(text, out);
}
