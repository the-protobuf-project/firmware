// blank.hpp: an application with no method at all. It builds and runs: the device answers the handshake and sleeps; a request for either method is answered Unimplemented (the device finds no handler, and Link gives the host that status).
#include "blink.app.hpp"

struct BlankApp : blink::v1::BlinkApp<BlankApp> {};
