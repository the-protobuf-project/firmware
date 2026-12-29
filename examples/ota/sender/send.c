/* One release to a device; see send.h. */
#include "send.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/random.h>
#include <unistd.h>

#include "link/platforms/os/os.h"
#include "release.h"
#include "words.h"

#define IMAGE_MAX (16u * 1024u * 1024u)

/** The image in memory, and what was printed last. */
typedef struct job {
    const uint8_t *image; /**< its bytes */
    uint32_t size;        /**< how many */
    ota_port *port;       /**< the port, to cut it on purpose */
    uint32_t stop_at;     /**< percent, or 0 */
    uint32_t state, tenth; /**< of the last line */
    int stopped;          /**< cut on purpose */
} job;

/* Gives the next bytes to the library. The device takes them at the pace of its flash, so this is also the progress: a line for each tenth. */
static int32_t read_image(void *user, uint32_t offset, uint8_t *buf, uint32_t len) {
    job *j = (job *)user;
    const uint32_t percent = (uint32_t)((uint64_t)offset * 100u / j->size);
    if (percent / 10u != j->tenth) printf("sending: %" PRIu32 " of %" PRIu32 " bytes (%" PRIu32 "%%)\n", offset, j->size, percent);
    j->tenth = percent / 10u;
    if (j->stop_at != 0u && percent >= j->stop_at) j->stopped = 1, j->port->lost = 1;
    memcpy(buf, j->image + offset, len);
    return TPP_UPDATES_OK;
}

/* A line for each change of the state. */
static void show(void *user, const tpp_updates_attempt *r) {
    job *j = (job *)user;
    if (r->state != j->state && r->state > TPP_UPDATES_STATE_IDLE) printf("%s: %" PRIu32 " of %" PRIu32 " bytes stored\n", ota_state_word(r->state), r->offset, r->size);
    j->state = r->state;
}

static int active(uint32_t state) { return state >= TPP_UPDATES_STATE_OFFERED && state <= TPP_UPDATES_STATE_TRIAL; }

/* The attempt to go on with: the device's own when it is about this image, else a new number. 0 when there is no random number. */
static uint32_t attempt_of(const tpp_updates_status *st, const ota_release *release) {
    uint32_t id = 0u;
    if (active(st->state) && memcmp(st->image_digest, release->says.image_digest, 32) == 0) return printf("going on with update %" PRIu32 " at byte %" PRIu32 "\n", st->attempt_id, st->offset), st->attempt_id;
    while (id == 0u && getentropy(&id, sizeof id) == 0) id &= 0x3FFFFFFFu;
    return id;
}

/* The image must be the one that was signed: a sender that knows better tells it here, and not after a minute of sending. */
static int check(const uint8_t *image, size_t size, const ota_release *release) {
    uint8_t digest[32];
    if (size == release->says.image_size && ota_digest(image, size, digest) == 0 && memcmp(digest, release->says.image_digest, 32) == 0) return 0;
    return fprintf(stderr, "ota: the image is not the one of this release\n"), -1;
}

static int go(ota_port *port, const uint8_t *image, uint32_t size, const ota_release *release, const ota_send_options *o, tpp_updates_attempt *rec) {
    job j = {.image = image, .size = size, .port = port, .stop_at = o->stop_at, .tenth = UINT32_MAX};
    tpp_updates_status st;
    tpp_updates_run run;
    memset(&run, 0, sizeof run);
    if (ota_port_status(port, o->wait_ms, &st) != 0) return fprintf(stderr, "ota: no device answers on %s\n", port->path), -1;
    run.struct_size = (uint32_t)sizeof run, run.abi_version = TPP_UPDATES_ABI_VERSION, run.attempt_id = attempt_of(&st, release);
    run.body = release->body, run.signature = release->signature, run.key_id = release->key_id;
    run.image = (tpp_updates_image){size, &j, read_image}, run.apply = 1u, run.in_trial = o->keep ? TPP_UPDATES_IN_TRIAL_CONFIRM : TPP_UPDATES_IN_TRIAL_WAIT;
    run.poll_ms = 250u, run.sink = show, run.sink_user = &j;
    if (run.attempt_id == 0u) return fprintf(stderr, "ota: no random number\n"), -1;
    for (;;) {
        if (tpp_updates_host_run(port->host, &run, rec) != TPP_UPDATES_OK) return fprintf(stderr, "ota: the update could not start\n"), -1;
        if (j.stopped) return printf("stopped on purpose\n"), 0;
        if (rec->outcome != TPP_UPDATES_OUTCOME_UNREACHABLE) return 0;
        printf("the link is gone: waiting for the device\n");
        port->lost = 1;
        if (ota_port_status(port, o->wait_ms, &st) != 0) return 0; /* the outcome stays: unreachable */
    }
}

int ota_send(ota_port *port, const char *image_path, const char *release_path, const ota_send_options *options, tpp_updates_attempt *rec) {
    ota_release release;
    size_t size = 0u;
    uint8_t *image;
    int rc = -1;
    memset(rec, 0, sizeof *rec);
    if (ota_release_read(release_path, options->trust, &release) != 0) return -1;
    image = ota_file_read(image_path, IMAGE_MAX, &size);
    if (image == NULL) return -1;
    if (options->unchecked || check(image, size, &release) == 0) {
        /* the library reads the image up to the size of the release: a shorter file cannot be sent even as a test */
        if (size < release.says.image_size) fprintf(stderr, "ota: the image is shorter than the release says\n");
        else rc = go(port, image, release.says.image_size, &release, options, rec);
    }
    free(image);
    return rc;
}
