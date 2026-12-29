/**
 * @file device_part.h
 * From the manifest after RFC 9124 to the 108 bytes that the device checks. A manifest can say much that the device cannot do; everything of that kind is refused here and nothing is
 * dropped, because the device would install the image and silently leave out what the author asked for.
 */
#ifndef OTA_DEVICE_PART_H_
#define OTA_DEVICE_PART_H_

#include <stdint.h>

#include "protobuf/rfc9124/manifest/v1/envelope.pb.h"
#include "protobuf/rfc9124/manifest/v1/manifest.pb.h"
#include "tpp/updates/manifest.h"

#ifdef __cplusplus
extern "C" {
#endif

/** The manifest, by a short name. */
typedef protobuf_rfc9124_manifest_v1_Manifest ota_manifest;
/** The envelope, by a short name. */
typedef protobuf_rfc9124_manifest_v1_ManifestEnvelope ota_envelope;
/** SHA-256 in the registry of COSE algorithms, whose numbers the manifest uses. */
#define OTA_COSE_SHA256 (-16)
/** ECDSA on P-256 with SHA-256 in that registry. */
#define OTA_COSE_ESP256 (-9)
/** The only format of an image that this sample takes: bytes that go to the flash as they are. */
#define OTA_FORMAT "application/octet-stream"
/** The only place that this sample takes: the slot that does not run. The device picks it. */
#define OTA_STORAGE "other-slot"

/**
 * Writes the 108 bytes for m. security_version and hw_mask (bit n: revision n of the board) are the caller's: the manifest has no field for them. NULL when body is written, else what the
 * device cannot carry or what is missing.
 */
const char *ota_device_body(const ota_manifest *m, uint32_t security_version, uint32_t hw_mask, uint8_t body[TPP_UPDATES_MANIFEST_BODY_BYTES]);

#ifdef __cplusplus
}
#endif

#endif /* OTA_DEVICE_PART_H_ */
