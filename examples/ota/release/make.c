/* Makes a release file; see make.h. */
#include "make.h"

#include <pb_encode.h>
#include <string.h>

#include "otalocal/v1/release.pb.h"

static void put_version(protobuf_rfc9124_manifest_v1_Version *out, const tpp_updates_version *v) {
    out->segments_count = 4u;
    out->segments[0] = v->major, out->segments[1] = v->minor, out->segments[2] = v->revision, out->segments[3] = v->build;
}

int ota_manifest_fill(ota_manifest *m, const ota_facts *f) {
    static const tpp_updates_version kAny = {0u, 0u, 0u, 0u};
    protobuf_rfc9124_manifest_v1_Payload *p = &m->components[0].payloads[0];
    memset(m, 0, sizeof *m);
    m->structure_version = 1, m->sequence_number = f->sequence;
    m->has_expire_time = f->expires != 0, m->expire_time.seconds = f->expires;
    m->device_classes_count = 1u, m->device_classes[0].vendor_id.size = m->device_classes[0].class_id.size = 16u;
    memcpy(m->device_classes[0].vendor_id.bytes, f->vendor, 16);
    memcpy(m->device_classes[0].class_id.bytes, f->product, 16);
    m->components_count = 1u, m->components[0].payloads_count = 1u;
    memcpy(p->format, OTA_FORMAT, sizeof OTA_FORMAT);
    p->digests_count = 1u, p->digests[0].algorithm = OTA_COSE_SHA256, p->digests[0].value.size = 32u;
    p->size_bytes = (int64_t)f->size, p->has_storage_location = true;
    p->storage_location.which_value = protobuf_rfc9124_manifest_v1_StorageLocation_storage_id_tag;
    memcpy(p->storage_location.value.storage_id, OTA_STORAGE, sizeof OTA_STORAGE);
    p->has_version = true;
    put_version(&p->version, &f->version);
    if (tpp_updates_version_compare(&f->min_version, &kAny) != 0) {
        p->required_versions_count = 1u, p->required_versions[0].has_min_version = true;
        put_version(&p->required_versions[0].min_version, &f->min_version);
    }
    return ota_digest(f->image, f->size, p->digests[0].value.bytes);
}

const char *ota_release_make(const ota_manifest *m, const ota_facts *f, const uint8_t device_key[OTA_PRIVATE_KEY_BYTES], const uint8_t release_key[OTA_PRIVATE_KEY_BYTES], uint8_t *out,
                             size_t *size) {
    static otalocal_v1_LocalRelease r; /* large; one release at a time */
    pb_ostream_t file = pb_ostream_from_buffer(out, OTA_RELEASE_MAX), text;
    const char *why;
    memset(&r, 0, sizeof r);
    r.has_envelope = r.has_device = true;
    why = ota_device_body(m, f->security_version, f->hw_mask, r.device.body.bytes);
    if (why != NULL) return why;
    r.device.body.size = TPP_UPDATES_MANIFEST_BODY_BYTES, r.device.key_id = f->key_id, r.device.signature.size = OTA_SIGNATURE_BYTES;
    text = pb_ostream_from_buffer(r.envelope.manifest.bytes, sizeof r.envelope.manifest.bytes);
    if (!pb_encode(&text, protobuf_rfc9124_manifest_v1_Manifest_fields, m)) return "the manifest is too large";
    r.envelope.manifest.size = (pb_size_t)text.bytes_written;
    r.envelope.signatures_count = 1u, r.envelope.signatures[0].algorithm = OTA_COSE_ESP256, r.envelope.signatures[0].value.size = OTA_SIGNATURE_BYTES;
    if (ota_sign(device_key, r.device.body.bytes, TPP_UPDATES_MANIFEST_BODY_BYTES, r.device.signature.bytes) != 0 ||
        ota_sign(release_key, r.envelope.manifest.bytes, r.envelope.manifest.size, r.envelope.signatures[0].value.bytes) != 0) return "the library did not sign";
    if (!pb_encode(&file, otalocal_v1_LocalRelease_fields, &r)) return "the release is too large";
    *size = file.bytes_written;
    return NULL;
}
