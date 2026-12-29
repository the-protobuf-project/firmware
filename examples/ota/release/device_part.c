/* From the manifest to the 108 bytes; see device_part.h. */
#include "device_part.h"

#include <string.h>

typedef protobuf_rfc9124_manifest_v1_Payload payload;

/* Four numbers in their ranges. */
static int version_of(const protobuf_rfc9124_manifest_v1_Version *v, tpp_updates_version *out) {
    static const int64_t kMax[4] = {255, 255, 65535, 4294967295};
    if (v->segments_count != 4u) return 0;
    for (int i = 0; i < 4; i++)
        if (v->segments[i] < 0 || v->segments[i] > kMax[i]) return 0;
    out->major = (uint8_t)v->segments[0], out->minor = (uint8_t)v->segments[1], out->revision = (uint16_t)v->segments[2], out->build = (uint32_t)v->segments[3];
    return 1;
}

/* What the payload asks for and the device cannot do. */
static const char *cannot(const payload *p) {
    if (p->has_encryption_wrapper) return "the image is encrypted, which the device cannot undo";
    if (p->processing_steps_count != 0u) return "the image is compressed or needs another step, which the device cannot do";
    if (p->has_precursor_digest) return "the image is a difference to another one, which the device cannot apply";
    if (p->uris_count != 0u) return "the image is to be fetched from an address, which this sample does not do";
    if (p->has_xip_address || p->has_load_metadata || p->has_runtime_metadata) return "the manifest says how to load or start the image, which the device cannot follow";
    if (strcmp(p->format, OTA_FORMAT) != 0) return "the format of the image is not " OTA_FORMAT;
    if (!p->has_storage_location || p->storage_location.which_value != protobuf_rfc9124_manifest_v1_StorageLocation_storage_id_tag ||
        strcmp(p->storage_location.value.storage_id, OTA_STORAGE) != 0) return "the place of the image is not " OTA_STORAGE;
    return NULL;
}

/* The lowest version that may take the image: one range without an upper end, or none. */
static const char *lowest(const payload *p, tpp_updates_version *out) {
    if (p->required_versions_count == 0u) return NULL;
    if (p->required_versions_count > 1u || p->required_versions[0].has_max_version || !p->required_versions[0].has_min_version) return "the device can check one lowest version, and no other range";
    return version_of(&p->required_versions[0].min_version, out) ? NULL : "the lowest version is not four numbers";
}

const char *ota_device_body(const ota_manifest *m, uint32_t security_version, uint32_t hw_mask, uint8_t body[TPP_UPDATES_MANIFEST_BODY_BYTES]) {
    const protobuf_rfc9124_manifest_v1_Component *c = &m->components[0];
    const payload *p = &c->payloads[0];
    const protobuf_rfc9124_manifest_v1_Digest *digest = NULL;
    tpp_updates_manifest d;
    const char *why;
    memset(&d, 0, sizeof d);
    d.struct_size = (uint32_t)sizeof d, d.abi_version = TPP_UPDATES_ABI_VERSION;
    if (m->structure_version != 1) return "the manifest has another structure than 1";
    if (m->sequence_number < 1) return "the manifest has no sequence number";
    if (m->dependencies_count != 0u || m->aliases_count != 0u) return "the manifest depends on another one, which the device cannot check";
    if (m->instructions_count != 0u) return "the manifest has instructions, which the device cannot follow";
    if (m->descriptions_count != 0u) return "the manifest has text for people, which this sample does not show";
    if (m->components_count != 1u || c->payloads_count != 1u || c->device_classes_count != 0u || c->component_id[0] != '\0') return "the device takes one image, for its one part";
    if ((why = cannot(p)) != NULL || (why = lowest(p, &d.min_current_version)) != NULL) return why;
    for (pb_size_t i = 0; i < p->digests_count; i++)
        if (p->digests[i].algorithm == OTA_COSE_SHA256 && p->digests[i].value.size == 32u) digest = &p->digests[i];
    if (digest == NULL) return "the manifest has no SHA-256 of the image";
    if (p->size_bytes < 1 || p->size_bytes > UINT32_MAX) return "the size of the image is out of range";
    if (!p->has_version || !version_of(&p->version, &d.version)) return "the version of the image is not four numbers";
    if (m->device_classes_count != 1u || m->device_classes[0].vendor_id.size != 16u || m->device_classes[0].class_id.size != 16u) return "the manifest must name one vendor and one product";
    if (m->device_ids_count > 1u || (m->device_ids_count == 1u && m->device_ids[0].size != 16u)) return "the device can check one group of devices, of 16 bytes";
    if (hw_mask == 0u) return "no revision of the board is named";
    d.layout = 1u, d.digest_alg = TPP_UPDATES_DIGEST_SHA256, d.sig_alg = TPP_UPDATES_SIG_ECDSA_P256;
    d.image_size = (uint32_t)p->size_bytes, d.security_version = security_version, d.hw_mask = hw_mask;
    memcpy(d.image_digest, digest->value.bytes, 32);
    memcpy(d.product_id, m->device_classes[0].class_id.bytes, 16);
    if (m->device_ids_count == 1u) memcpy(d.audience, m->device_ids[0].bytes, 16);
    return tpp_updates_manifest_write(&d, body) == TPP_UPDATES_OK ? NULL : "the 108 bytes could not be written";
}
