/* The sender's end of the cable; see port.h. */
#include "port.h"

#include <string.h>
#include <time.h>

#include "link.table.h"
#include "link/drivers/serial/connect.h"
#include "link/platforms/os/os.h"

#define UNIT 244u
#define QUIET_MS 8000u /* no session for so long: the port is opened again, in case the board took it away and nobody said so */

/* One step of the link, for the host while it waits. An error ends the wait. */
static int32_t step(void *user, uint64_t *now_ms) {
    ota_port *p = (ota_port *)user;
    uint64_t next = 0u, now = tpp_os_now_ms();
    int32_t rc = p->lost ? TPP_LINK_E_IO : tpp_link_conn_step(&p->conn, now, &next);
    while (rc == TPP_LINK_OK && tpp_link_hub_poll(&p->hub, now) != 0) rc = tpp_link_conn_step(&p->conn, now, &next);
    if (tpp_link_get_state(tpp_link_conn_link(&p->conn)) == TPP_LINK_STATE_OPEN) p->quiet_since = 0u;
    else if (p->quiet_since == 0u) p->quiet_since = now;
    else if (now - p->quiet_since > QUIET_MS) p->lost = 1;
    if (rc != TPP_LINK_OK) p->lost = 1;
    *now_ms = tpp_os_now_ms();
    if (p->lost) return TPP_UPDATES_E_IO;
    (void)tpp_link_conn_wait(&p->conn, next < now + 5u ? next : now + 5u);
    *now_ms = tpp_os_now_ms();
    return TPP_UPDATES_OK;
}

int32_t ota_port_step(ota_port *p) {
    uint64_t now = 0u;
    return step(p, &now);
}

static int try_open(ota_port *p) {
    const tpp_updates_host_io io = {(uint32_t)sizeof io, TPP_UPDATES_ABI_VERSION, p, step};
    const tpp_link_serial_options line = {TPP_LINK_HEAD(tpp_link_serial_options), .mtu = UNIT};
    tpp_link_config cfg = {TPP_LINK_HEAD(tpp_link_config), .max_packet = UNIT, .mtu = UNIT, .channels = LINK_TABLE_CHANNELS_NEEDED, .max_message = LINK_TABLE_MAX_MESSAGE,
                           .rx_slots = 4u, .tx_slots = 4u, .max_calls = 4u, .stream_window = 2u};
    memset(&p->hub, 0, sizeof p->hub);
    p->lost = 0, p->quiet_since = 0u;
    if (tpp_updates_host_attach(&p->hub, p->host_mem, (uint32_t)sizeof p->host_mem, &p->host) != TPP_UPDATES_OK || tpp_link_hub_fill(&p->hub, &cfg) != TPP_LINK_OK) return -1;
    if (tpp_link_serial_connect(&p->conn, p->path, &line, &cfg, p->link_mem, (uint32_t)sizeof p->link_mem) != TPP_LINK_OK) return -1;
    p->open = 1;
    if (tpp_updates_host_use(p->host, tpp_link_conn_link(&p->conn), &io) == TPP_UPDATES_OK) return 0;
    ota_port_close(p);
    return -1;
}

int ota_port_open(ota_port *p, const char *path, uint32_t wait_ms) {
    const uint64_t end = tpp_os_now_ms() + wait_ms;
    p->path = path;
    while (try_open(p) != 0) {
        if (tpp_os_now_ms() >= end) return -1;
        (void)nanosleep(&(struct timespec){0, 200000000L}, NULL);
    }
    return 0;
}

void ota_port_close(ota_port *p) {
    if (p->open) tpp_link_conn_close(&p->conn);
    p->open = 0;
}

int ota_port_again(ota_port *p, uint32_t wait_ms) {
    ota_port_close(p);
    return ota_port_open(p, p->path, wait_ms);
}

int ota_port_status(ota_port *p, uint32_t wait_ms, tpp_updates_status *out) {
    const uint64_t end = tpp_os_now_ms() + wait_ms;
    while (tpp_os_now_ms() < end) {
        uint64_t now = 0u;
        const uint64_t left = end - tpp_os_now_ms();
        if ((p->lost || !p->open) && ota_port_again(p, (uint32_t)left) != 0) return -1;
        if (tpp_link_get_state(tpp_link_conn_link(&p->conn)) != TPP_LINK_STATE_OPEN) {
            (void)step(p, &now);
            continue;
        }
        if (tpp_updates_host_inspect(p->host, 0u, out) == 0) return 0;
        (void)step(p, &now); /* a refusal can come at once: the link must run before the next try */
    }
    return -1;
}
