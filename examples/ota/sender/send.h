/**
 * @file send.h
 * Sends one release to a device and goes on after a cut: the update procedure of the updates library (tpp/updates/run.h), started again on a new link as often as the port goes away.
 */
#ifndef OTA_SENDER_SEND_H_
#define OTA_SENDER_SEND_H_

#include "port.h"
#include "tpp/updates/run.h"

/** How to send. */
typedef struct ota_send_options {
    const char *trust; /**< the file with the public key that signs releases */
    int keep;          /**< keep the new program as soon as it says that it works; otherwise leave it on trial */
    int unchecked;     /**< send also when the image is not the one of the release: a test of the device's own check */
    uint32_t stop_at;  /**< 0, or stop when so many percent are stored: a test of a cut */
    uint32_t wait_ms;  /**< the longest time without a device */
} ota_send_options;

/** Sends the image at image_path with the release at release_path. Fills rec with the attempt. 0 when the procedure ended with an outcome, -1 with a line on stderr when it could not start. */
int ota_send(ota_port *port, const char *image_path, const char *release_path, const ota_send_options *options, tpp_updates_attempt *rec);

#endif /* OTA_SENDER_SEND_H_ */
