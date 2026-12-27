# Blink sketch (throwaway)

Proves that an application API for small devices can be written as designed, on the real Link C++ headers (runtime-cpp 18bf2f6, link 403cb23):
a C++ device and a C++ host on Link's memory wire, a simulated board, a command that switches a simulated LED, and proof that nothing runs while nothing happens.
No drivers for a real chip, no board code, no generator. It was built and run on a Mac only: **compiled and run on this computer, never on a board.**

## Commands from a clean folder
```sh
D=<this folder>                       # embedded/firmware/design/blink
RT=<runtime-cpp>                      # the real sibling is ../../../runtime-cpp from here; the sketch used the snapshot at 18bf2f6
W=<scratch folder>                    # plugin build, nanopb wrapper, build output: nothing is written into $RT
# 1. gen/ (needs cargo, protoc, a Python that has the protobuf module; installs nothing). TPP_LINK_SRC is the link repository (default ../../../link).
TPP_LINK_SRC=<link repository> $D/generate.sh $W/work
# 2. configure, build, run (C++20, -Wall -Wextra -Wpedantic -Werror; the nanopb runtime comes from its checkout)
cmake -S $D -B $W/build -DTPP_RUNTIME_CPP=$RT -DTPP_NANOPB_DIR=<embedded>/.toolchains/nanopb
cmake --build $W/build -j8
ctest --test-dir $W/build --output-on-failure        # or $W/build/blink_test: 7 tests
# 3. the layer check: no build needed, POSIX sh, installs nothing; exit 0 when every layer includes only what it may
sh $D/tools/check_layers.sh
```
Step 1 was not run again for this change: nothing in gen/ depends on what changed.
The tests use googletest if CMake finds it, else the minigtest of the runtime, else plain asserts (`-DTPP_FW_PLAIN=ON`). The second application (test/parking_outline.cpp) is built, not run.

## What is real tool output, what is by hand
| Real output (never edited) | By hand |
| --- | --- |
| gen/device, gen/host: protoc-gen-link (api=service, target=cpp, role=device and role=host) | would-generate/blink.app.hpp, blink.codec.hpp: what a later generator would write |
| gen/nanopb: nanopb 0.4.9.3 for blink.proto | blink.options (sizes of the strings), link.yaml, link.host.yaml; link.lock was first written by the plugin, then kept and checked (lock_mode=check) |
| | app/, hw/, fw/, sim/, test/, tools/, CMakeLists.txt, generate.sh |

## Files
| Folder | What it holds |
| --- | --- |
| app/ | The owner's code: app.hpp is **14 lines** without blank lines and comments (20 with them); blank.hpp is an application with no method. It includes only the base that would-generate gives it. |
| hw/tpp/hw.h | The hardware functions (`tpp_hw_pin_setup`, `tpp_hw_pin_write`, `tpp_hw_pin_read`, `tpp_hw_pin_mode`). From Link it takes only the error codes (`tpp/link/codes.h`). |
| fw/ | 8 files. parts.hpp (parts: knows only `tpp/hw.h`), distance.hpp (the distance part, whose answer is a Link Result), runner.hpp (the runner: parts, alarms, posted records, the Connection to pump; it knows the parts), app.hpp (what every application base shares), hook.hpp (the small callable and the posted record), alarms.hpp (the alarm table, with order numbers for a deep sleep), retained.hpp (the retained block a deep sleep keeps and its check value), linkwant.hpp (the wish for a session: wait and quiet time). The last three and the deep-sleep and link-on-demand functions of runner.hpp (`keep`, `keep_settings`, `save_retained`, `start_from`, `link_on_demand`, `want_link`) were added for `design/parking`; **Blink calls none of them and its 7 tests are unchanged**: without `link_on_demand` the transport always runs and `want_link` does nothing |
| sim/ | The simulated chip behind `tpp/hw.h`: output and the three input modes; open drain is answered UNSUPPORTED. It includes only `tpp/hw.h` and its own header. |
| would-generate/ | blink.app.hpp (LinkConfig, kLimits with `parked` equal to `max_calls`, the binding of each method), blink.codec.hpp |
| test/ | blink_test.cpp (7 tests), rig.hpp (chooses the memory wire), host.hpp, check.hpp, parking_outline.cpp (built, not run) |
| tools/ | check_layers.sh: fails when a layer includes what it must not (see its first lines) |
| gen/, blink.options, link*.yaml, link.lock, generate.sh, CMakeLists.txt | As in the table above |

## What this sketch does not show
- Any real chip, framework (esp-idf, Arduino) or serial transport. The memory wire has no wait hook, so run() sleeps on an OS signal; on a real serial link it would wait in Link's wait, which a post cannot wake (Link has no Connection::wake).
- The generator itself, firmware.yaml being read by anything, the real hand-over queue (post uses a one-producer ring), interrupts, threads other than the one test, power use, sizes in bytes, timing on a board.
- A non-idempotent method: the method has already run when a reply is refused, so the binding asks Link to keep the reply (Limits::parked, as many places as max_calls); only when every kept place is full does it return Busy, and then the host sends the request again and the method runs twice (fine for SwitchLed, which is IDEMPOTENT in the proto).
- Streaming, topics (parking_outline publishes one but nothing runs it), Link's security (not in Link yet).
