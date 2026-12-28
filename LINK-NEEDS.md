# What firmware needs from Link

For the Link session. One entry each: what, why, and what firmware does meanwhile.
Started in step 1 (Ground), updated in step 2 (Shape), rewritten in step 3 (Depth), 27 December 2026. Entries 1 to 11 are in the order of their weight; entries 12 and 13 were added after the deep-sleep sketch (`design/parking`) and keep the numbers of the others.
Read from snapshots: link `60d1346` and runtime-cpp `ae96e81` (step 2 read link `403cb23` and runtime-cpp `18bf2f6`). Nothing here has run on a board. Where an entry says "met", it is met in code and tests on a computer, never on a radio or a board.
Part numbers and file names are those of `docs/design/` in the firmware repository (`shape.md` parts 1 to 6, `power.md` part 10, and so on).

## 1. A wake from outside, which a battery product rests on

- **What.** A call that ends a waiting `Connection::wait` from outside, and nothing else. Exactly:
  1. `Connection::wake()` in C++ and a matching C function (for example `tpp_conn_wake`), on the one shared connection type, so it is the same on UDP, serial, Bluetooth **and memory**.
  2. It may be called from an interrupt handler and from any task. It allocates nothing and takes no lock beyond the OS port's critical section.
  3. A wake that comes when nobody waits is **kept**: the next `wait` returns at once. One wake ends one wait. No wake is lost between "I looked, nothing to do" and "I wait".
  4. `wait` returns early as if the time had run out. A flag "woken" in the return is welcome and not required.
  5. The memory transport gets a `wait`. Today it has no hook and `wait` answers Unsupported there.
  The other form from step 2 is also fine: `Connect` and `Use` take the application's `tpp_os_signal`, and Link wakes that one signal for every transport.
- **Why.** A battery device has one place where it sleeps. A sensor interrupt, a button or one of our alarms must end that sleep. At link `60d1346` there is only `Connection::wait(until)` [checked: runtime-cpp link/drivers/conn/conn.hpp:181; C: conn.h:124]. UDP and serial wait on their file or UART; Bluetooth waits on a signal that lives inside the binding and only `tpp_bt_post` sets [checked: drivers/bluetooth/hooks.c:28-37, post.c:33-35]. The OS signal exists (platforms/os/os.h:43-47) and the application cannot reach it. **Not met.** The owner's ruling: the 50 ms bounded wait is for development only; a battery product needs this.
- **Meanwhile.** The runner waits with `Connection::wait` and, when the application watches a pin or posts from outside, bounds the wait (50 ms as a first value, a build option). On a device that rests in deep sleep that costs almost nothing, because it applies only inside the short wake. On a device that rests in light sleep it is 20 wake-ups a second, about 0.3 mA [estimate: power.md, "With the wake, and with the 50 ms wait"]. So the bound is fine for development and not for a product that rests in light sleep. With no pin watch the wait is not bounded.

## 2. A clock that stays right through sleep, and on the Pico during a flash write

- **What.**
  - `tpp_os_now_ms` stays monotonic and correct across FreeRTOS tickless idle and ESP-IDF light sleep, with a test that shows it. The ESP-IDF flavour reads `esp_timer_get_time()/1000` and "compiles only"; the only FreeRTOS test config turns tickless idle off [checked: platforms/os/freertos/flavour.h:23; link docs/api.md:1949; platforms/os/freertos/qemu/FreeRTOSConfig.h:39-40]. Nothing in the docs says what happens in light or deep sleep.
  - Say what a device does after deep sleep, where RAM is lost and the clock starts again: a restart is a new session [checked: link docs/spec.md:581]. Firmware treats it so; the spec and api.md should say it.
  - On the Pico, the plain FreeRTOS flavour reads the kernel's count, and a flash erase or write (up to about 0.5 s with interrupts off) masks the clock interrupt, so the count falls behind [assumed: that a masked SysTick loses counts; pico-store.md]. Take `time_us_64` on the Pico, a hardware counter [assumed: that `time_us_64` keeps counting during a flash run; the SDK has the function].
- **Why.** Every Link timer and every alarm of ours uses this clock. A Pico that writes its settings would make Link's retries and deadlines late by the stall, at every erase.
- **Meanwhile.** Every wake from deep sleep is a restart with a new session; the clock offset across the sleep is kept by firmware in the retained block (power.md). The cost of the handshake is an estimate, not measured. On the Pico the lateness is accepted: alarms are late by the stall, and a hold time under 1 s is never a safety bound (safety-and-faults.md, part 9).

## 3. One table per link: a tool cannot see the peer's row count, and SchemasDiffer fires every time

- **What.** The prefix rule works: a tool whose table is a prefix of a product's table talks to it, over the memory wire (`design/prefix`; nothing ran on a board). Three things are missing:
  1. `peer_info` shows the agreed count and `schemas_equal` and nothing about the peer's row count or digests [checked: link cpp/base.hpp:62-63, types.h:120-131]. Ask: expose the peer's row count `n`, its names digest and its schema digest.
  2. The schema digest covers every message of the whole run, so a tool built from the standard protos alone differs from every product, and `SchemasDiffer` fires on every open [checked: link plugin/src/model/schema.rs:17-55]. Ask: a digest over the messages of the agreed rows only, or a way to say "this peer knows only the first k rows".
  3. No digest sees a change of direction, channel, deadline, delivery or size bound of a row [checked: link plugin/src/digest.rs:13-16]. For the standard rows firmware freezes them by decision. Ask: put them in the entry hash, or at least in a second digest the application can compare.
  The generator side already works for this: a product run that starts from the standard `link.lock` keeps the two standard rows first (measured in part 7).
- **Why.** Every device has the same general commands. A tool that knows only the standard service must work with every product, and the application of that tool cannot tell a harmless `SchemasDiffer` from a real one.
- **Meanwhile.** The general commands are one method with a `oneof`, plus one topic: two rows, the first two of every `link.lock`, never growing in the table. A product's own service has one method for each command. The tool and the device ignore `SchemasDiffer` for the standard service; only `NamesDiffer` or an agreed count of 0 is a failure.

## 4. Advertising data beside the Link service, and a second advertising set, never run

- **What.** Confirm, and run on a radio, that with `bluetooth::Use` the application may set its own advertising data (a beacon) or a second advertising set while Link serves its GATT service on the same stack. If it cannot, give `Connect` an option for application bytes: `Connect` today fills the advertising data with Flags and the 128-bit service UUID (21 of 31 bytes) and puts only the name in the scan response [checked: link docs/api.md:1786-1792; port.h:110-111]. `Use` leaves advertising to the application, but there is no call for it and no example or test beside an application beacon [checked: drivers/bluetooth/bluetooth.hpp:80-83; test only with a fake stack]. The NimBLE port assumes legacy advertising, and BTstack's `Use` needs the application's own compiled GATT table with Link's service [checked: nimble/port.c:18-19; btstack/port.c:19].
- **Why.** The parking sensor advertises a beacon with the bay state, and the health byte of safety-and-faults.md goes there too. Whether the beacon goes on every wake or only on a change and at the heartbeat is the owner's decision (power.md shows both numbers); either way the bytes need room.
- **Also for Fast Pair (added 28 December 2026).** Android finds a Fast Pair device by service data of the 16-bit service 0xFE2C in the advertising data, beside a GATT service of its own. `Connect` has no option for either, so `transports: [bluetooth]` refuses `find: fast_pair:` and says why.
- **Meanwhile.** The design uses `Use`: the firmware starts the stack and owns the advertising. The health byte and the beacon are designs, not code.

## 5. Names for statuses 5, 7, 11 and 16, and a detail in the C++ fail

- **What.** Names in the C header and the C++ `Rpc` enum for NOT_FOUND (5), PERMISSION_DENIED (7), OUT_OF_RANGE (11) and UNAUTHENTICATED (16). Today `Rpc` names only the statuses Link produces [checked: link cpp/status.hpp:85-96; codes.h:103-120]. And a way for the C++ `Reply::fail` to carry a detail (bytes or a short text): the C function `tpp_link_reply` can, `fail(Rpc)` has "no detail" [checked: functions.h:84; call.hpp:100-104]. Small: a name for "store full" (the store has none: TOO_LARGE is used).
- **Why.** The device refuses a pin that is not allowed with 7 or 11, a missing setting with 5, a command over a radio with 7, and 16 is the one for a later credential. The reason for a refusal has no place in the reply, so it goes to the log ring.
- **Meanwhile.** The device sends the numbers with `static_cast<Rpc>(7)` and the like, and keeps the reason in the log ring and in the pin list (parts 7, 9, 13). The cast was not compiled here.

## 6. Bluetooth pairing options: passkey, bond

- **What.** In `bluetooth::Options`, next to `encrypted`: the IO capability and a passkey (display or entry), "LE Secure Connections only", bonding on or off with storage that survives a restart, and an answer for a lost bond (a re-pair), on NimBLE, BTstack and Zephyr [checked: link docs/api.md:1799-1802 says these stay "the application's stack configuration"]. Today only the BTstack `Connect` path sets Just Works with bonding [checked: btstack/start.c:30-32]; NimBLE does not handle a re-pairing with a bond this side lost [checked: nimble/port.c:13-15]; the nRF52840 DK build answers UNSUPPORTED for `encrypted` (no SMP).
- **Why.** Just Works encrypts the link and checks nobody: any phone in range can pair (updates-and-security.md, 13.4). A passkey or a button on the board is the cheapest way to make the first pairing mean something before Link has its own encryption.
- **Meanwhile.** `encrypted` is on where the stack can pair, and the radio rule of part 13 holds anyway: over a radio the device serves reading only, unless the development switch `dev_open_radio` is on. Nothing ran with a phone.

## 7. Boards and frameworks

- **What.** (a) An ESP32-C6 board folder. (b) The ESP32 boards built with Arduino: **done for the ESP32-S3** (compiles and links; nothing ran on a board). The others are not built. (c) A Zephyr module that is not tied to one board: its Kconfig gate names the nRF52840 DK [checked: platforms/zephyr/Kconfig:12, 20, 41]; power.md also names the nRF54L15, which has no Link board. (d) An os port for an Arduino core with no RTOS (AVR, the plain RP2040 core): a flag, wait-for-interrupt, and `millis` widened to 64 bits. Link has OS ports `critical`, `freertos`, `posix` and `zephyr` only.
- **Why.** Link has the boards `host`, `esp32s3`, `pico2w` and `nrf52840dk`. A firmware board needs a Link board of the same name (folders-build-flash.md, A.2). The owner wants Arduino as a full framework, the C6 as a second board, and Zephyr possible as a fourth framework.
- **Meanwhile.** The design names only what exists and says "needs a Link board or port" for the rest. `framework: arduino` on another board than the ESP32-S3 stops with a plain message. First light is the ESP32-S3 on ESP-IDF, which Link has.

## 8. A runtime for the other end, in Rust or Go

- **What.** A Link runtime for a computer, and the matching target in `protoc-gen-link`. Host tools of this project are Rust, so Rust first (`runtime-rs`, with the serial and UDP transports, then Bluetooth), then Go if the Link session wants it. Today the plugin has the targets c, cpp, kotlin, contract and nanopb only [checked: link plugin/src/opts.rs:111-114]. `runtime-go` (94487e8) and `runtime-rs` (e284666) have no Link code on main; the branches `feat/link` are empty (no commit ahead of main) [checked by the scout of step 3]. Kotlin has a Link runtime.
- **Why.** The control tool, the test host and a backend need it. The only C++ host is in the tests (`link/tests/service/host_program.hpp`). A tool in Go would have no Link runtime to use.
- **Meanwhile.** Tests on a computer use the C++ runtime on both ends over the memory transport, with the plugin's `role=host` output. A typed Kotlin client of the standard service is possible and is a design only. No second runtime is written here.

## 9. What the nanopb path still leaves by hand, and what stops another codec

Firmware's default payload code is protobuf through nanopb (the owner decided). The adapter `link/adapters/nanopb` and `target=nanopb` exist now. What is left:

- **What.**
  1. **The alias namespace.** nanopb writes `acme_thermo_v1_X`; the generated header names `::acme::thermo::v1::X` [checked: adapter README.md:31-40]. Ask: the plugin writes the aliases (or the generated header uses nanopb's names).
  2. **`anonymous_oneof`.** The plugin does not write it; nanopb's `-s anonymous_oneof:true` has to come through `--nanopb_opt`, for every form (design/commands/README.md). Ask: say so in the plugin README, or write it into the `.options` file.
  3. **Nothing reads `kMaxSize`.** The generated C++ `Use` does not read it; the macro `TPP_LINK_NANOPB_CODEC_FOR(MSG, CTYPE, kXxxMaxSize)` needs one line per payload type with the size constant by hand, and the generated `kMaxMessage` is the protobuf bound, not the size of nanopb's struct [checked: adapter README.md:64-90]. Ask: generate the macro lines.
  4. **Running nanopb with Link's `.options`** (`--nanopb_opt=-IOUT`) has no rule in CMake or Bazel; it is the application's.
  5. **Another codec** (FlatBuffers by codec id). `link.yaml` refuses a codec other than protobuf, the generated `kId = Codec::Protobuf` is written in the generator, sizes are computed for protobuf only, the schema digest "for other codecs" is not defined, and nothing in runtime-cpp reads `kId` [checked: link plugin/src/config/mod.rs:103-106; emit/cpp_service.rs:107; docs/generator.md:335]. The runtime is ready (any `CodecFor`). Needed before FlatBuffers can be a second codec; not needed for the default.
- **Why.** Firmware's goal is that a new sensor costs one hand-written function, not a codec and two glue files.
- **Meanwhile.** `protoc-gen-firmware` (part 14, in the first build) writes the aliases and the macro lines, naming Link's size constant and never its number. The nanopb files of the standard protos are committed in `runtime-cpp/firmware/gen`. Link's `.options` come from the plugin; nanopb is run by `fw build`.

## 10. A format number in the contract JSON, and a version that ties link and runtime-cpp

- **What.** (a) A format number in the contract JSON written by `target=contract` (top-level keys today: `channels_needed`, `digests`, `entries`, `facts`, `max_message`, `schema_digest`, `services`, `stream_window_needed`). (b) A version, or a protocol constant, that ties link and runtime-cpp: both modules are 0.0.0 and no constant was found in `link/include` or `link/src` [checked: runtime-cpp MODULE.bazel:5]. Today the match is the shared `.linkvec` vectors passing and a pin.
- **Why.** protoc-gen-firmware reads the contract JSON and writes code for one runtime. A renamed key is caught only because the plugin names the missing key.
- **Meanwhile.** The firmware pair file `compat.yaml` carries the link commit and the API number `TPP_FW_API` ties generated code and library (part 14).

## 11. What a capability folder `firmware` in runtime-cpp needs from the repository

Design only: nobody writes in runtime-cpp now.

- **What.**
  1. **Members.** One line in `tools/members.txt`; `tools/check_members.sh` fails a root folder with a build file that is not listed; the root CMake adds members in file order (`link` first). New: a `NEEDS` and `OWN_INCLUDES` line in each `checks.conf`, and two scripts, `tools/check_needs.sh` and `tools/check_layers.sh` (part 14).
  2. **The clang-tidy filter.** `HeaderFilterRegex` names `include|src|tests|drivers|fuzz|benches` [checked: runtime-cpp .clang-tidy:19]. Add `hw` and `boards`; Link's `platforms` is not covered either.
  3. **"Installs on its own".** The README sentence (line 7) is false for a capability that needs `link`: even `link` reads `../tools/bazel/language.bzl`, and its ESP-IDF component pulls sources from the repository root. Ask: "each one installs with the members it names and the tools of the repository".
  4. **Committed generated code.** `firmware/gen/` holds nanopb files (about 2,200 lines for the 18 standard files [measured: part 14]). The 200-line check scans `.c` and `.h` files and the doc-comment check scans public headers [assumed: from the scout's reading of runtime-cpp tools/check_line_limit.sh and check_doc_comments.sh]. Ask: an exemption for `firmware/gen/`, as Link's plugin check exempts golden files; clang-tidy and the header-compile check skip it too. CI compares the files byte for byte with a regeneration (CI of the firmware repository).
  5. **CI.** A `checks.conf` for the member (without it no generic check runs); `TPP_NANOPB_DIR` set, so no firmware test is skipped; a job that deletes `firmware/` and builds `link`.
- **Why.** The rule of runtime-cpp is "a new capability is a new folder at the root and one line in tools/members.txt". Firmware needs more, and the repository's root is outside the member's folder.
- **Meanwhile.** Everything here is a proposal in parts 14 and 15. None of it is written.

## 12. A report that is known to have arrived

- **What.** A device that sleeps deep sends a report on a topic, and the session can close before the report leaves: a best-effort message arrives zero or one time, and the sender hears nothing (protos-and-settings.md 7.6). Firmware wants to clear what it owes only when the report is known to have arrived. What the snapshots show [checked: link `60d1346`, runtime-cpp `ae96e81`], so a line "Link has no acknowledged topic" would be wrong:
  1. **A topic can be acknowledged.** `delivery: acknowledged` for a topic in `link.yaml` [checked: link docs/generator.md:94, 111]. The generated C++ constant gets `.acknowledged = true`, and `TopicPublisher::Send(v, now, done)` runs `done(Rpc)` once with the final status [checked: runtime-cpp link/include/tpp/link/cpp/ports_topic.hpp:33-37]. The status that the host's handler returns becomes the ACK status [checked: link docs/api.md:572]. A local close or a lost session ends an acknowledged publish with UNAVAILABLE at once, and nothing is kept for the next session [checked: link docs/api.md:720, 1259].
  2. **A call from the device to the host exists.** `direction: device_to_host` is a key of a call in `link.yaml` [checked: link docs/generator.md:90, one table row; no test of it was read].
  What is left, and is the ask: (a) run an acknowledged report on a radio, with the device asleep between reports: the sketch's `ReportBay` is best effort, and an acknowledged one "changes the proto and the host" and was not tried [checked: design/parking/README.md, Open]. (b) Say in the docs how a device gives up: an unanswered acknowledged message is sent again after 400, 800, 1600, 3200, 3200 and 3200 ms, 12,400 ms in all, before the session is lost [checked: link docs/spec.md:461]. A device that waits for the ACK would stay awake that long when the host is gone. The device can close the session at its own limit, and the publish then ends UNAVAILABLE (api.md:720): that is the way, and it is not written as a use. (c) Say what `Send` returning Ok means: today "queued", not "taken" and not "arrived" [checked: design/parking/README.md, Open].
- **Why.** After a deep sleep there is often no session when a report is made, and a session that opens late can close before the report leaves. A battery device cannot send again at every wake (power.md: 5 s of radio for each ask with no gateway), so it must know which report arrived.
- **Meanwhile.** Best effort, as in the sketch. Every report carries both levels in full, so the next report repairs a lost one at the latest one heartbeat (900 s) later, and the host sees the gap in the report numbers (the number of a lost report is used). The report an application owes is kept in "kept" and goes out in `link_up()`. A product that needs acknowledged delivery for its own topic can say so in its `link.yaml` today (protos-and-settings.md 7.6); the standard `PublishEvent` stays best effort. Not tried.

## 13. Starting and stopping a transport on demand, cheaply

- **What.** The runner starts the transport only when the application asks (`want_link()`, part 10) and stops it after the session, so that no radio is on at a plain wake. What the snapshots show [checked: runtime-cpp `ae96e81`, link/drivers/bluetooth]:
  1. **Connectable advertising started late, and stopped.** `Connect` starts the stack and advertises at once, advertises again whenever a connection ends, and stops advertising only when it stops the stack, which is when the conn is closed [checked: port.h:110-116; bluetooth.hpp:69-71]. `Use` leaves the advertising to the application and never stops it, and no call and no example exist for that (entry 4). No option for the advertising interval was found: the words "interval" and "adv" occur in `bluetooth.hpp`, `connect.h`, `port.h`, `binding.h`, `hooks.h` and `layout.h` only for the data bytes and the start and stop [checked: rg in those six files]. Ask: "advertise now" and "stop advertising" on a stack that stays started (or the figures that show a `Connect` and a release for each wake are cheap enough), and an advertising interval in the options.
  2. **A second session in one wake.** With a fake stack, a stack that `Use` let go can be bound again, and `Connect` can start it again [checked: drivers/bluetooth/test/close_test.cc:51-60]. With `Connect`, the end of a session makes the port advertise again [checked: port.h:111], so the radio would stay on after the device closed its session unless the conn is closed too. With `Use`, a lost queue gives DOWN and then UP again, so Link starts a new session with a new nonce [checked: connect.h:10-11]. Nothing of this ran on a radio.
  3. **The cost of one session, measured.** Nothing in Link or in this design is measured on a radio. power.md has 580 ms and 4.74 mA*s as estimates (advertising, connect, handshake, publish, call, close); the sketch's 800 ms is the rig's clock, not a radio. Ask: one test on a board that logs the time from the start of advertising to the event Open, and from Open to CLOSE, with the number of units, so that `link_adv_ms`, `link_connect_ms` and `link_handshake_ms` of power.md can be replaced.
- **Why.** One session is about 1.3 uAh [estimate: power.md]. A wait of 5 s with advertising and no gateway is about 54.5 mA*s at the load, more than ten times the 4.74 mA*s of a whole session [estimate: power.md]. Whether the stack is started and stopped for every session, or kept started with its advertising switched, decides how much of the radio start (50 ms [estimate]) is paid each time.
- **Meanwhile.** The sketch does it on the memory wire only (a simulated chip; no radio). The design of entry 4 uses `Use`: the firmware starts the stack and owns the advertising, so on demand it starts the stack and the advertising at the ask and stops both after the session with calls of its own port code; Link then needs nothing but a second `Use` after a release (the fake-stack test above). `Connect` with a release of the conn at the end of the session is the shorter way, if starting and stopping the stack for each ask is cheap enough (the ask above). Neither ran on a radio. The start of the stack is paid for each ask either way (`radio_init_ms`, 50 ms [estimate]), which the estimate already counts.

## Met since step 2 (one short list)

- The `.options` file from the proto bounds: `target=nanopb` writes it (running nanopb with it is still the application's; entry 9).
- The nanopb adapter exists, with the size check `TYPE_size >= MAX_SIZE` inside the macro [checked: adapter nanopb.h:102-103]. The reason for 245 against 381 is closed (design/commands/README.md, "Sizes"): nanopb counts numbers at full width, so its size is never below Link's.
- A method must not run twice: met in C++ with a condition. `Limits::parked` is cut to `max_calls`, a refused reply is kept, and with parked equal to max_calls no entry is missing for unary replies; the default is 1, and the C service has a shared pool and answers WOULD_BLOCK, which is not the same guarantee [checked: link cpp/limits.hpp:30-41; park_test.cc]. The application base sets `parked` to `max_calls`.
- The prefix rule (entry 3) works over the memory wire.

## Seen while reading (not needs)

- link `docs/generator.md` lines 12, 13 and 2449-2454 still say the `.options` file is out of scope ("Buffers will own it") and the nanopb adapter is "not approved to be added yet". Both exist in code. Buffers' proposal 0029 (line 19) says there is no nanopb output anywhere in the organisation, which is no longer true of link and runtime-cpp.
- link `docs/generator.md` section 8 describes a parameter `nanopb_assert=1`, and `plugin/src` has no such parameter. The macro that exists is `TPP_LINK_NANOPB_CODEC_FOR`, and the size assertion is inside it. The name `TPP_LINK_NANOPB_DEFINE` is nowhere in runtime-cpp.
- link `docs/generator.md` section 1 (lines 18 and 51) says the kiln-abi crate is not used, while lines 696, 699, 751, 758 and 770 describe a design with it. `plugin/Cargo.toml` line 17 has an empty `[dependencies]`.
- The pin of link in runtime-cpp lags. runtime-cpp's `MODULE.bazel` pins link at `403cb23` as a dev dependency (test vectors only), 5 commits behind link `60d1346` [measured by the scout of step 3: `git rev-list --count 403cb23..60d1346` in the live link repository]. Nothing in runtime-cpp's CI fails on the gap. Link's CI checks out runtime-cpp with no ref, its default branch.
- The size goal for the core: runtime-cpp `README.md` (line 413) says the core misses a goal of 8,192 bytes, `link/checks.conf` line 29 still says 8192, and link's spec section 13 and the link `60d1346` commit message say 24,576 bytes on a Cortex-M4. Do not quote sizes from the README without its date. Part 6 of the design uses 21,447 bytes from the repository's own number.
- runtime-cpp `README.md` lines 302-303 called the header of `link/tests/service` hand-written, while `link/tests/service/BUILD.bazel` lines 9-10 say the files are copies of generator golden files (step 2 reading, not read again at `ae96e81`).
- link `README.md` line 81 says the generated C service with kept replies "is being implemented", while `plugin/README.md` lines 116-118 describe kept replies in the C service as built (step 2 reading).
- The generated `Codecs::kId` is read by nothing in runtime-cpp `link` (step 2 grep; entry 9).
- link `docs/api.md` line 1918 said the platforms README "How to add a board" is not written. runtime-cpp `link/platforms/README.md` exists, titled "Add a board", with status draft.
- The Pico SDK file `pico_btstack/LICENSE.RP` grants customers the use of BTstack in products made with the Pico W, Pico 2 W and RM2. runtime-cpp `README.md` says only that BTstack's own licence forbids commercial use without an agreement (step 2 reading).
- power.md and shape.md cite entries of this file by their step 2 numbers ("LN 5", "LN item 7", "LN item 3d"). The new numbers: boards 7, one table 3, another codec 9, advertising 4 (unchanged), wake 1 and clock 2 (unchanged).
