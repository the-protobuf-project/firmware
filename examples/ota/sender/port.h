/**
 * @file port.h
 * The sender's end of the cable: Link over a serial port with the update service of a device behind it. The port may go away and come back, because a board that restarts takes its
 * USB port with it. Knows nothing of an application.
 */
#ifndef OTA_SENDER_PORT_H_
#define OTA_SENDER_PORT_H_

#include <stdint.h>

#include "link/drivers/conn/conn.h"
#include "tpp/link_hub.h"
#include "tpp/updates/host.h"

/** The serial port, the link on it and the host of the updates library. Large: keep it static. */
typedef struct ota_port {
    const char *path;                    /**< the serial port */
    int open;                            /**< it is open */
    int lost;                            /**< it failed, or nobody answered for long: open it again */
    uint64_t quiet_since;                /**< since when no session is open, 0 while one is */
    tpp_link_hub hub;                    /**< the services on the link */
    tpp_link_conn conn;                  /**< the link */
    tpp_updates_host *host;              /**< the calls of the update service, valid while open */
    _Alignas(8) uint8_t link_mem[16384]; /**< the memory of the link */
    _Alignas(8) uint8_t host_mem[16384]; /**< the memory of the host */
} ota_port;

/** Opens path, or waits up to wait_ms for it to be there. 0, or -1 when it cannot be opened. */
int ota_port_open(ota_port *p, const char *path, uint32_t wait_ms);
/** Closes the port. Harmless when it is closed. */
void ota_port_close(ota_port *p);
/** Closes and opens it again, and waits up to wait_ms for it. 0 or -1. */
int ota_port_again(ota_port *p, uint32_t wait_ms);
/** Reads the status of the device, and opens the port again when it went away, for at most wait_ms. 0, or -1 when no device answered. */
int ota_port_status(ota_port *p, uint32_t wait_ms, tpp_updates_status *out);

/** Runs the link for a moment. TPP_UPDATES_OK, or an error when the port is lost. */
int32_t ota_port_step(ota_port *p);

#endif /* OTA_SENDER_PORT_H_ */
