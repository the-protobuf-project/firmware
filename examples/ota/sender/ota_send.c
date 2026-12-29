/* ota_send: the sender for a computer, over a serial port. It takes any device that serves tpp.updates.v1.Updates.
     ota_send PORT status                                what runs, and the latest update
     ota_send PORT history                               the updates that the device remembers, newest first
     ota_send PORT send IMAGE RELEASE --trust PUBLIC [--keep]   checks a release and sends it; a second call goes on where the first was cut
     ota_send PORT keep | back | cancel                  keeps the program that is on trial | goes back to the one before | gives up before the restart
     ota_send PORT watch                                 waits until the latest update has ended
   Tests only: --stop-at PERCENT cuts the sending, --unchecked leaves the check of the image to the device. --wait-s N: the longest time without a device (60).
   Exit code: 0 done (send: kept); 20 rolled back; 21 failed; 22 cancelled; 23 stalled; 24 no device; 25 refused; 26 unknown to the device; 27 another update is active; 29 on trial;
   30 stopped on purpose; 2 a wrong call; 1 anything else. */
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "link/platforms/os/os.h"
#include "send.h"
#include "words.h"

static ota_port g_port;

static int usage(void) {
    (void)fputs("usage: ota_send PORT status|history|keep|back|cancel|watch [--wait-s N]\n"
                "       ota_send PORT send IMAGE RELEASE --trust PUBLIC [--keep] [--stop-at PERCENT] [--unchecked] [--wait-s N]\n", stderr);
    return 2;
}

/* The exit code and the last line for a state in which an update has ended. */
static int ended(uint32_t state, uint32_t reason) {
    if (state == TPP_UPDATES_STATE_CONFIRMED) return printf("kept: the new program stays\n"), 0;
    if (state == TPP_UPDATES_STATE_ROLLED_BACK) return printf("rolled back: %s. The old program runs again.\n", ota_reason_word(reason)), 20;
    if (state == TPP_UPDATES_STATE_FAILED && reason == TPP_UPDATES_REASON_CANCELLED) return printf("cancelled. The running program stays.\n"), 22;
    return printf("failed: %s. The running program stays.\n", ota_reason_word(reason)), 21;
}

static int send(int argc, char **argv, ota_send_options *o) {
    tpp_updates_attempt r;
    for (int i = 5; i < argc; i++) {
        if (strcmp(argv[i], "--keep") == 0) o->keep = 1;
        else if (strcmp(argv[i], "--unchecked") == 0) o->unchecked = 1;
        else if (strcmp(argv[i], "--trust") == 0 && i + 1 < argc) o->trust = argv[++i];
        else if (strcmp(argv[i], "--stop-at") == 0 && i + 1 < argc) o->stop_at = (uint32_t)strtoul(argv[++i], NULL, 10);
        else if (strcmp(argv[i], "--wait-s") == 0) i++;
        else return usage();
    }
    if (o->trust == NULL) return usage();
    if (ota_send(&g_port, argv[3], argv[4], o, &r) != 0) return 1;
    switch (r.outcome) {
        case TPP_UPDATES_OUTCOME_CONFIRMED: return ended(TPP_UPDATES_STATE_CONFIRMED, 0u);
        case TPP_UPDATES_OUTCOME_ROLLED_BACK: return ended(TPP_UPDATES_STATE_ROLLED_BACK, r.outcome_reason);
        case TPP_UPDATES_OUTCOME_FAILED:
        case TPP_UPDATES_OUTCOME_CANCELLED: return ended(TPP_UPDATES_STATE_FAILED, r.outcome_reason);
        case TPP_UPDATES_OUTCOME_REFUSED: return printf("refused: %s. The running program stays.\n", ota_reason_word(r.outcome_reason)), 25;
        case TPP_UPDATES_OUTCOME_TRIAL: return printf("on trial: the new program runs. Say \"keep\", or the device goes back by itself.\n"), 29;
        case TPP_UPDATES_OUTCOME_STALLED: return printf("stalled: the device stored nothing more\n"), 23;
        case TPP_UPDATES_OUTCOME_FOREIGN: return printf("another update is active: cancel it first\n"), 27;
        case TPP_UPDATES_OUTCOME_UNKNOWN: return printf("the device does not remember this update\n"), 26;
        default: return o->stop_at != 0u ? 30 : (printf("no device answers\n"), 24);
    }
}

/* One of the three calls about the latest update. The new program may need a moment to say that it works: "keep" asks again for ten seconds. */
static int decide(const char *what, tpp_updates_status *st, uint32_t wait_ms) {
    const uint64_t end = tpp_os_now_ms() + 10000u;
    uint32_t state = 0u;
    int32_t rc;
    do {
        rc = strcmp(what, "keep") == 0 ? tpp_updates_host_confirm(g_port.host, st->attempt_id, &state)
             : strcmp(what, "back") == 0 ? tpp_updates_host_revert(g_port.host, st->attempt_id, &state) : tpp_updates_host_cancel(g_port.host, st->attempt_id, &state);
        if (rc != 0 && ota_port_status(&g_port, wait_ms, st) != 0) return printf("no device answers\n"), 24;
    } while (rc != 0 && st->state == TPP_UPDATES_STATE_TRIAL && tpp_os_now_ms() < end);
    if (rc != 0 && st->state < TPP_UPDATES_STATE_CONFIRMED) return printf("not done: the update is %s%s\n", ota_state_word(st->state), st->state == TPP_UPDATES_STATE_TRIAL ? ", and the program does not say that it works" : ""), 1;
    if (rc == 0) { /* the device took the wish; it may write to its flash, or restart, before the update has ended */
        const uint64_t last = tpp_os_now_ms() + wait_ms;
        do {
            if (ota_port_status(&g_port, wait_ms, st) != 0) return printf("no device answers\n"), 24;
            if (st->state < TPP_UPDATES_STATE_CONFIRMED) (void)ota_port_step(&g_port);
        } while (st->state < TPP_UPDATES_STATE_CONFIRMED && tpp_os_now_ms() < last);
    }
    return st->state >= TPP_UPDATES_STATE_CONFIRMED ? ended(st->state, st->reason) : (printf("the update is still %s\n", ota_state_word(st->state)), 1);
}

static int watch(tpp_updates_status *st, uint32_t wait_ms) {
    uint32_t seen = UINT32_MAX;
    while (ota_port_status(&g_port, wait_ms, st) == 0) {
        const uint64_t next = tpp_os_now_ms() + 500u;
        if (st->attempt_id == 0u) return printf("no update yet\n"), 0;
        if (st->state != seen) printf("%s\n", ota_state_word(st->state));
        seen = st->state;
        if (st->state >= TPP_UPDATES_STATE_CONFIRMED) return ended(st->state, st->reason);
        while (tpp_os_now_ms() < next) (void)ota_port_step(&g_port);
    }
    return printf("no device answers\n"), 24;
}

static int history(void) {
    tpp_updates_record r[8];
    uint32_t n = 0u;
    char a[24], b[24];
    if (tpp_updates_host_history(g_port.host, 8u, r, 8u, &n) != 0) return printf("the device did not tell its history\n"), 1;
    for (uint32_t i = 0u; i < n; i++)
        printf("update %" PRIu32 ": %s to %s, %s, %s\n", r[i].attempt_id, ota_version_text(&r[i].from_version, a), ota_version_text(&r[i].to_version, b), ota_state_word(r[i].state),
               ota_reason_word(r[i].reason));
    return 0;
}

int main(int argc, char **argv) {
    ota_send_options o = {.wait_ms = 60000u};
    tpp_updates_status st;
    int rc = 2;
    (void)setvbuf(stdout, NULL, _IOLBF, 0);
    if (argc < 3 || (strcmp(argv[2], "send") == 0 && argc < 5)) return usage();
    for (int i = 3; i + 1 < argc; i++)
        if (strcmp(argv[i], "--wait-s") == 0) o.wait_ms = (uint32_t)strtoul(argv[i + 1], NULL, 10) * 1000u;
    if (ota_port_open(&g_port, argv[1], o.wait_ms) != 0) return fprintf(stderr, "ota: cannot open the port %s\n", argv[1]), 24;
    if (strcmp(argv[2], "send") == 0) rc = send(argc, argv, &o);
    else if (ota_port_status(&g_port, o.wait_ms, &st) != 0) rc = (printf("no device answers\n"), 24);
    else if (strcmp(argv[2], "status") == 0) rc = (ota_status_print(&st), 0);
    else if (strcmp(argv[2], "history") == 0) rc = history();
    else if (strcmp(argv[2], "watch") == 0) rc = watch(&st, o.wait_ms);
    else if (strcmp(argv[2], "keep") == 0 || strcmp(argv[2], "back") == 0 || strcmp(argv[2], "cancel") == 0) rc = decide(argv[2], &st, o.wait_ms);
    else (void)usage();
    ota_port_close(&g_port);
    return rc;
}
