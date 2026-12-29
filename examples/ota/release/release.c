/* The checks of a release file; see release.h. */
#include "release.h"

#include <pb_decode.h>
#include <pb_encode.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "device_part.h"
#include "otalocal/v1/release.pb.h"
#include "sign.h"

/* Reads a message, and refuses what this program does not know: a protobuf reader skips a field that it does not know, so the message is measured again with only the known ones. */
static int read_all(const pb_msgdesc_t *type, void *out, const uint8_t *bytes, size_t size) {
    pb_istream_t in = pb_istream_from_buffer(bytes, size);
    size_t again = 0u;
    return pb_decode(&in, type, out) && pb_get_encoded_size(&again, type, out) && again == size;
}

/* The signature of the envelope. The algorithm is the one of the key that is trusted; what the file claims must agree with it. */
static int signed_by(const ota_envelope *e, const uint8_t trust[OTA_PUBLIC_KEY_BYTES]) {
    const tpp_updates_key_entry row = TPP_UPDATES_KEY(1, TPP_UPDATES_SIG_ECDSA_P256, trust, OTA_PUBLIC_KEY_BYTES);
    const ota_keys keys = {&row, 1u};
    tpp_updates_crypto_ops ops;
    if (e->signatures_count != 1u || e->signatures[0].algorithm != OTA_COSE_ESP256 || ota_crypto_open(&ops, &keys) != TPP_UPDATES_OK) return 0;
    return ops.verify(ops.user, TPP_UPDATES_SIG_ECDSA_P256, 1u, e->manifest.bytes, e->manifest.size, e->signatures[0].value.bytes, e->signatures[0].value.size) == TPP_UPDATES_OK;
}

const char *ota_release_check(const uint8_t *file, size_t size, const uint8_t trust[OTA_PUBLIC_KEY_BYTES], int64_t now, ota_release *out) {
    static otalocal_v1_LocalRelease f; /* large; one release at a time */
    static ota_manifest m;
    uint8_t body[TPP_UPDATES_MANIFEST_BODY_BYTES];
    const char *why;
    memset(out, 0, sizeof *out);
    if (!read_all(otalocal_v1_LocalRelease_fields, &f, file, size) || !f.has_envelope || !f.has_device) return "this is no release file";
    if (f.envelope.delegation_chains_count != 0u || f.envelope.integrated_payloads_count != 0u) return "the envelope carries keys or payloads, which this sample does not take";
    if (!signed_by(&f.envelope, trust)) return "the signature of the envelope is wrong, or it is by another key";
    if (!read_all(protobuf_rfc9124_manifest_v1_Manifest_fields, &m, f.envelope.manifest.bytes, f.envelope.manifest.size)) return "the manifest cannot be read, or it has something that this sample does not know";
    if (m.has_expire_time && now >= m.expire_time.seconds) return "the release has expired";
    if (f.device.body.size != sizeof body || f.device.signature.size != sizeof out->signature || f.device.key_id < 1 || f.device.key_id > UINT32_MAX) return "the device's part is damaged";
    out->says.struct_size = (uint32_t)sizeof out->says, out->says.abi_version = TPP_UPDATES_ABI_VERSION;
    if (tpp_updates_manifest_read(f.device.body.bytes, f.device.body.size, &out->says) != TPP_UPDATES_OK) return "the device's part is damaged";
    /* The 108 bytes are made again from the manifest. Only the two values that the manifest has no field for are taken from the device's part. */
    why = ota_device_body(&m, out->says.security_version, out->says.hw_mask, body);
    if (why != NULL) return why;
    if (memcmp(body, f.device.body.bytes, sizeof body) != 0) return "the device's part does not say what the manifest says";
    out->key_id = (uint32_t)f.device.key_id, out->sequence = m.sequence_number, out->expires = m.has_expire_time ? m.expire_time.seconds : 0;
    memcpy(out->body, body, sizeof body);
    memcpy(out->signature, f.device.signature.bytes, sizeof out->signature);
    return NULL;
}

int ota_release_read(const char *path, const char *trust_path, ota_release *out) {
    uint8_t trust[OTA_PUBLIC_KEY_BYTES];
    size_t n = 0u;
    uint8_t *file;
    const char *why;
    if (ota_public_read(trust_path, trust) != 0) return -1;
    file = ota_file_read(path, OTA_RELEASE_MAX, &n);
    if (file == NULL) return -1;
    why = ota_release_check(file, n, trust, (int64_t)time(NULL), out);
    free(file);
    return why == NULL ? 0 : (fprintf(stderr, "ota: %s: %s\n", path, why), -1);
}
