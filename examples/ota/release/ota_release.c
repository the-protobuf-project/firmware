/* ota_release: makes the key pairs of a sample, makes a signed release of an image, and shows one.
     ota_release key PRIVATE PUBLIC [KEY_ID]          PUBLIC is C source for the image when it ends in .c, else a line for the sender
     ota_release sign --image FILE --out FILE --device-key PRIVATE --release-key PRIVATE --vendor HEX32 --product TEXT16 --sequence N --security-version N --hw-mask N
                      --expires YYYY-MM-DD|never [--version A.B.C] [--min-version A.B.C] [--key-id N]
     ota_release show FILE RELEASE-PUBLIC              checks it as the sender does
     ota_release phone FILE RELEASE-PUBLIC OUT         the device's part alone, as the debugger on a phone takes it
   The version comes from an ESP-IDF image itself; --version is for an image that carries none. Exit code: 0, 1 when it failed, 2 for a wrong call. */
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "make.h"

#define IMAGE_MAX (16u * 1024u * 1024u)

static int usage(void) {
    (void)fputs("usage: ota_release key PRIVATE PUBLIC [KEY_ID]\n"
                "       ota_release sign --image FILE --out FILE --device-key PRIVATE --release-key PRIVATE --vendor HEX32 --product TEXT16 --sequence N\n"
                "                        --security-version N --hw-mask N --expires YYYY-MM-DD|never [--version A.B.C] [--min-version A.B.C] [--key-id N]\n"
                "       ota_release show FILE RELEASE-PUBLIC\n       ota_release phone FILE RELEASE-PUBLIC OUT\n", stderr);
    return 2;
}

static int number(const char *text, int64_t max, int64_t *out) {
    char *end = NULL;
    const unsigned long long v = strtoull(text, &end, 0);
    return *text >= '0' && *text <= '9' && *end == '\0' && v <= (unsigned long long)max ? (*out = (int64_t)v, 0) : -1;
}

/* The start of a day in UTC, as seconds since 1970 (0 for "never"). -1 when text is no date from 1970 on. */
static int date(const char *text, int64_t *out) {
    static const int kBefore[12] = {0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334};
    int y = 0, m = 0, d = 0, n = 0;
    int64_t days;
    if (strcmp(text, "never") == 0) return *out = 0, 0;
    if (strlen(text) != 10u || sscanf(text, "%4d-%2d-%2d%n", &y, &m, &d, &n) != 3 || n != 10 || y < 1971 || m < 1 || m > 12 || d < 1 || d > 31) return -1;
    days = (int64_t)(y - 1970) * 365 + (y - 1969) / 4 - (y - 1901) / 100 + (y - 1601) / 400 + kBefore[m - 1] + d - 1;
    if (m > 2 && ((y % 4 == 0 && y % 100 != 0) || y % 400 == 0)) days++;
    return *out = days * 86400, 0;
}

static int hex16(const char *text, uint8_t out[16]) {
    unsigned v = 0u;
    if (strlen(text) != 32u || strspn(text, "0123456789abcdef") != 32u) return -1;
    for (int i = 0; i < 16; i++) out[i] = sscanf(text + 2 * i, "%2x", &v) == 1 ? (uint8_t)v : 0u;
    return 0;
}

static void show(const ota_release *r) {
    printf("version %u.%u.%u.%" PRIu32 " for product %.16s, revisions 0x%" PRIx32 "\n", r->says.version.major, r->says.version.minor, r->says.version.revision, r->says.version.build,
           (const char *)r->says.product_id, r->says.hw_mask);
    printf("release number %" PRId64 ", security version %" PRIu32 ", %s", r->sequence, r->says.security_version, r->expires == 0 ? "never expires" : "expires ");
    if (r->expires != 0) printf("%" PRId64 " s after 1970", r->expires);
    printf("\nimage of %" PRIu32 " bytes, SHA-256 ", r->says.image_size);
    for (int i = 0; i < 32; i++) printf("%02x", r->says.image_digest[i]);
    printf("\nthe device's signature is by its key %" PRIu32 "; only the device can check it\n", r->key_id);
}

/* The version of the release: the image's own, or the one that was given; both must agree. */
static int version_of(const ota_facts *f, const char *given, tpp_updates_version *out) {
    tpp_updates_version own, asked;
    const int has = ota_image_version(f->image, f->size, &own) == 0;
    if (given != NULL && ota_version_parse(given, &asked) != 0) return fprintf(stderr, "ota: %s is no version (such as 1.2.3)\n", given), -1;
    if (!has && given == NULL) return fprintf(stderr, "ota: the image carries no version: give --version\n"), -1;
    if (has && given != NULL && tpp_updates_version_compare(&own, &asked) != 0) return fprintf(stderr, "ota: the image says that it is another version than %s\n", given), -1;
    *out = has ? own : asked;
    return 0;
}

static int save(const char *path, const uint8_t *bytes, size_t size) {
    FILE *f = fopen(path, "wb");
    int ok = f != NULL && fwrite(bytes, 1, size, f) == size;
    if (f != NULL && fclose(f) != 0) ok = 0;
    return ok ? 0 : (fprintf(stderr, "ota: cannot write %s\n", path), 1);
}

static int sign(int argc, char **argv) {
    enum { IMAGE, OUT, DEVICE_KEY, RELEASE_KEY, VENDOR, PRODUCT, SEQUENCE, SECURITY, HW_MASK, EXPIRES, VERSION, MIN_VERSION, KEY_ID, OPTIONS };
    static const char *const kNames[OPTIONS] = {"--image", "--out", "--device-key", "--release-key", "--vendor", "--product", "--sequence", "--security-version", "--hw-mask", "--expires",
                                                "--version", "--min-version", "--key-id"};
    static ota_manifest m;
    const char *v[OPTIONS] = {NULL}, *why = "the library made no digest";
    uint8_t device[OTA_PRIVATE_KEY_BYTES] = {0}, release[OTA_PRIVATE_KEY_BYTES] = {0}, file[OTA_RELEASE_MAX], *image;
    int64_t security = 0, mask = 0, id = 1;
    size_t n = 0u;
    ota_facts f;
    memset(&f, 0, sizeof f);
    for (int i = 2; i < argc; i += 2) {
        int k = 0;
        while (k < OPTIONS && strcmp(argv[i], kNames[k]) != 0) k++;
        if (k == OPTIONS || i + 1 == argc) return usage();
        v[k] = argv[i + 1];
    }
    for (int k = 0; k < VERSION; k++)
        if (v[k] == NULL) return fprintf(stderr, "ota: %s is missing\n", kNames[k]), usage();
    if (strlen(v[PRODUCT]) != 16u || hex16(v[VENDOR], f.vendor) != 0 || number(v[SEQUENCE], INT64_MAX, &f.sequence) != 0 || number(v[SECURITY], UINT32_MAX, &security) != 0 ||
        number(v[HW_MASK], UINT32_MAX, &mask) != 0 || date(v[EXPIRES], &f.expires) != 0 || (v[KEY_ID] != NULL && number(v[KEY_ID], UINT32_MAX, &id) != 0) ||
        (v[MIN_VERSION] != NULL && ota_version_parse(v[MIN_VERSION], &f.min_version) != 0)) return usage();
    memcpy(f.product, v[PRODUCT], 16);
    f.security_version = (uint32_t)security, f.hw_mask = (uint32_t)mask, f.key_id = (uint32_t)id;
    f.image = image = ota_file_read(v[IMAGE], IMAGE_MAX, &f.size);
    if (image == NULL) return 1;
    if (version_of(&f, v[VERSION], &f.version) != 0) return free(image), 1;
    if (ota_key_read(v[DEVICE_KEY], device) == 0 && ota_key_read(v[RELEASE_KEY], release) == 0) {
        if (memcmp(device, release, sizeof device) == 0) why = "the two keys are the same: use a key for each";
        else if (ota_manifest_fill(&m, &f) == 0) why = ota_release_make(&m, &f, device, release, file, &n);
    } else why = "a private key could not be read";
    ota_forget(device, sizeof device);
    ota_forget(release, sizeof release);
    free(image);
    if (why != NULL) return fprintf(stderr, "ota: %s\n", why), 1;
    return save(v[OUT], file, n);
}

int main(int argc, char **argv) {
    ota_release r;
    int64_t id = 1;
    if (argc >= 4 && argc <= 5 && strcmp(argv[1], "key") == 0) {
        if (argc == 5 && number(argv[4], UINT32_MAX, &id) != 0) return usage();
        if (ota_key_make(argv[2], argv[3], (uint32_t)id) != 0) return 1;
        return printf("The private key is in %s: keep it, and give it to nobody. The public key is in %s.\n", argv[2], argv[3]), 0;
    }
    if (argc >= 3 && strcmp(argv[1], "sign") == 0) return sign(argc, argv);
    if (argc == 4 && strcmp(argv[1], "show") == 0) return ota_release_read(argv[2], argv[3], &r) != 0 ? 1 : (show(&r), 0);
    if (argc == 5 && strcmp(argv[1], "phone") == 0) {
        uint8_t part[4u + sizeof r.body + sizeof r.signature];
        if (ota_release_read(argv[2], argv[3], &r) != 0) return 1;
        for (int i = 0; i < 4; i++) part[i] = (uint8_t)(r.key_id >> (8 * i));
        memcpy(part + 4, r.body, sizeof r.body);
        memcpy(part + 4 + sizeof r.body, r.signature, sizeof r.signature);
        return save(argv[4], part, sizeof part);
    }
    return usage();
}
