# Firmware: design

**Status:** draft after step 3 of 4. This file is the index. The parts are in [docs/design/](design/): parts 1 to 6, the payload code and Blink in [shape.md](design/shape.md); parts 7 to 15, the parking sensor and the Pico store in the files named in the table below. Step 4 is the last.

**What was read.** Link as read-only snapshots, in two steps. Step 2: runtime-cpp `18bf2f6` and link `403cb23`. Step 3: runtime-cpp `ae96e81` and link `60d1346`. A mark about Link written in step 2 and not read again in step 3 was read at the step 2 snapshots. Also the notes of step 2 (`docs/notes/`), the sketches `design/blink`, `design/commands`, `design/editions`, `design/prefix`, `design/parking` and `design/power`, the examples `examples/blink` and `examples/parking`, `proto/`, and some vendor files on this computer. Yesterday's notes are not kept: a fact that rests only on them is marked [assumed: from yesterday's notes]. Link moves fast, so every claim about Link is checked in the snapshots.

**Nothing in this design has run on a board.** "Compiled" is not "tested". "Ran on this computer" is not "ran on a board". Link says the same about itself: nothing of Link has run on hardware [checked: rt:link/platforms/README.md:236].

## Goals

1. First command in under an hour for someone who knows C++.
2. The same application source on every board and framework.
3. About 80% of device code comes from the proto, the plugins and the shared library. Test: a new sensor = a proto change + a wiring change + one function.
4. The application is testable on a computer.
5. A battery device sleeps. No loop is always running.

## Names

The table is fixed. Use these words and no others for these things.

| word | meaning here | why this word |
|---|---|---|
| application | The owner's code in `app/`. Link uses the word the same way. | Same word as Link. |
| service | A proto service, as in Link. The one standard service every device has is `tpp.firmware.v1.Device`, with two rows (part 7). | Same word as Link. |
| part | The code for one thing wired to the chip: an LED, a button, a distance sensor. | The brief and the owner say "driver". In Link a driver is a transport (`link/drivers/udp` ...), so "driver" is not used here. |
| wiring | Which part is on which pin or bus. It is written in `firmware.yaml`. Link's "board" keeps Link's meaning: the folder `link/platforms/boards/NAME`. `firmware.yaml` names that board and adds the wiring. | "Board" is taken by Link. |
| hw | The hardware functions a framework must give. Header `tpp/hw.h`, prefix `tpp_hw_`. | The brief says "port". In Link a port is an OS port or a stack port. |
| hw implementation | The one folder per framework that implements hw: `hw/esp-idf`, `hw/arduino`, `hw/pico`, `hw/sim`, later `hw/zephyr`. | Not "backend" (a server program). Not "platform" (Link's word). |
| framework | ESP-IDF, Arduino, Pico SDK with FreeRTOS, Zephyr. | Same meaning as in Link's api.md [checked: lk:docs/api.md:1850-1858, 2032]. |
| build | One board with one framework. | Not "target": that is an output language of Link's plugin. |
| runner | The piece of the firmware library that owns the one wait and calls the application. Namespace `tpp::fw`. | Not "core" (Link's C core). Not "loop". |
| alarm | A time at which the application asked to be called, once or every period. | Not "timer", "tick" or "deadline": all Link's. |
| post | Hand a small record from an interrupt or another task to the runner task. | Same meaning as Link's `tpp_bt_post` [checked: rt:link/platforms/README.md:219]. |
| handler | A function that is called when something arrives. | Same meaning as in Link. |
| settings | Values stored on the device that can be changed over Link (part 8). | Not "config": that is `tpp_link_config`, `Config` and `link.yaml`. |
| keep awake | A hold that stops deep sleep while something must finish (parts 10 and 12). | Not "lock": that is `link.lock`. |
| life state names | Boot, Check, Unclaimed, LinkWait, Running, LinkLost, Updating, Safe. | Not "setup" (Link's SETUP). Not Open, Closed or Hello (Link's session states). |
| application API | What the owner writes against. | The brief says "application contract". In Link the contract is the generated table and the contract JSON. |
| hold time | How long an output may stay away from its safe value without a new write. | Never shortened to "hold". |
| pad hold | The ESP32 chip feature that latches a pad's level (`gpio_hold_en`). | Never shortened to "hold". |
| fault counters | Our counters of restarts, link losses, dropped posts and so on (part 11). | Link has its own event counters: another thing. |
| retained block | The small block that survives deep sleep (`tpp_hw_retained`). | Not "storage": Link's Storage is a memory type. |
| identity | Values set once per device: device id, keys, calibration. Read-only to the firmware (part 8). | Not "settings". |
| the store | The named values in flash, with the functions `tpp_hw_store_*`. | Not Link's Storage. |
| crash record | The small struct that says what was running when the device crashed (part 11). | |
| health byte | One byte in the beacon: life state and four fault bits (part 11). | |
| development switch | A key of `firmware.yaml` for development builds only: `dev_open_radio`, `dev_identity`, and `pins: open`. A release build refuses them. | |
| pair file | `compat.yaml` in the firmware repository: which runtime-cpp, link, nanopb and kiln go with one release. | |
| API number | `TPP_FW_API`: the one number that ties generated code and library. | Not a version. |
| decider | The piece of the library that turns two distances and a count of equal readings into a level. | |
| fw | The command-line tool: `fw new`, `build`, `flash`, `watch`, `check`. The build check is `fw check`. The key `fw:` of `firmware.yaml` pins its release. | |
| Words of Link | tick, event (Ev), driver, port, board, platform, config, role, target, codec, channel, topic, call, contract, lock, item, step, core, frame, transport, Connection, Storage, pump, wait, Serve, Reply, Rpc. | Used with Link's meaning and never another. So: an ADC has an "input", not a channel. PWM has an "output". A list has a "row", not an "entry". |

## How to read the marks

Every fact has a mark in brackets.

- **[checked: file:line]** or **[checked: URL]**: someone opened that place and read it.
- **[measured: command]**: a command was run on this computer.
- **[published: URL]**: a number from a vendor.
- **[assumed]**, **[estimate]**: not read, not run.
- A decision or a rule of this design has no mark. It is a choice, not a fact.
- "Open:" under a decision means a source does not agree with it, or the evidence is missing. An "Open:" that a later step closed is replaced by a line that says where it closed.

**The snapshots.** Step 2: runtime-cpp `18bf2f6`, link `403cb23`. Step 3: runtime-cpp `ae96e81`, link `60d1346`. All are read-only.

| short | place |
|---|---|
| rt: | the repository runtime-cpp (step 2 `18bf2f6`, step 3 `ae96e81`). Paths start at `link/`. |
| lk: | the repository link (step 2 `403cb23`, step 3 `60d1346`). |
| QH | `docs/notes/Q-hardware.md`. Its pages were read through a summarising fetch tool, so a quote is the tool's reading of the page. |
| LD | `docs/notes/L-link-delta.md`. |
| PP | `docs/notes/P-payload.md`. It keeps its own marks (CHECKED, MEASURED, PUBLISHED, ASSUMED, ESTIMATE). |
| SK | the sketch `design/blink` (paths from `embedded/firmware/`). |
| CM, ED | `design/commands` and `design/editions`. CM [M1] to [M9] are the commands listed at the end of its README. |
| EX | `examples/blink` (the proto and `firmware.yaml`). |
| LN | `LINK-NEEDS.md`. |
| SDK, FRK | `embedded/.toolchains/pico/pico-sdk/src/rp2_common` (Pico SDK 2.3.1) and `embedded/.toolchains/pico/FreeRTOS-Kernel/portable/ThirdParty` (V11.3.3). |
| ZI, ZS | `embedded/.toolchains/zephyr/zephyr/include/zephyr` and `embedded/.toolchains/zephyr/zephyr` (Zephyr 4.5.1). |
| IDF | https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32s3/api-reference/ (S3 pages). |
| ARD, AGH | https://docs.espressif.com/projects/arduino-esp32/en/latest/ and https://github.com/espressif/arduino-esp32/blob/ (tag 4.0.0, master). |
| APICO, API, AVR | https://arduino-pico.readthedocs.io/en/latest/ , https://github.com/arduino/ArduinoCore-API/blob/master/api/Common.h , https://github.com/arduino/ArduinoCore-avr/blob/master/ |

Each part file has its own short names and its own list of runs; it says so at its top. The marks of part 2's tables are explained in [shape.md](design/shape.md).

## The parts

Each part has a **Decision.**, the details, **Rejected.** (one alternative) and **Why.** in its file. This table shows the decision and the rejected alternative.

| part | file | decision | rejected |
|---|---|---|---|
| 1 Layers | [shape.md](design/shape.md) | Five layers, calls go down only. Shared code lives in runtime-cpp `firmware`, the firmware repository has none. The layer rules are one file, `layers.txt`, read by CI and by `fw check`. | C++ abstract classes chosen at run time (a virtual Pin, a virtual Bus). |
| 2 hw | [shape.md](design/shape.md) | About twenty `tpp_hw_*` C functions that return 0 or a Link code, plus identity and the update group named by later parts. Time and the wait are Link's os layer. | Our own wrappers of time and wait. |
| 3 Running | [shape.md](design/shape.md) | An event model with one runner task and one blocking wait. No tick function. A 50 ms bounded wait is for development only. | A task for each part or service. A tick model. |
| 4 Life of a device | [shape.md](design/shape.md) | One state machine in the runner with eight states. PING and the hold time keep outputs safe. A crash loop ends in Safe. | No machine: each service keeps its own flags. |
| 5 What the application writes | [shape.md](design/shape.md) | The owner writes a proto, `firmware.yaml` and one struct with a member function for each method. | The four functions `start`, `tick`, `on_command`, `on_event`. Lambdas on Link's service. |
| 6 Commands | [shape.md](design/shape.md) | The general commands are one method with a `oneof`. A product's service has one method for each command. The standard service is two rows for ever. | Form A (an enum with the body as bytes). Form C for everything. |
| Payload code | [shape.md](design/shape.md) | nanopb is the default (settled by the owner). FlatBuffers later, Cap'n Proto out. | Cap'n Proto: it cannot be built for a microcontroller as is. |
| Blink | [shape.md](design/shape.md) | The walk-through from power on to the first message: 14 code lines of C++ for the owner. The LED pin is not known. | |
| 7 Protos | [protos-and-settings.md](design/protos-and-settings.md) | One standard service, two rows (`ExecuteCommand`, `PublishEvent`). It grows only by members of oneofs. Every field has a bound. Largest message 240 bytes. | One service for each area (settings, pins, update). |
| 8 Configuration | [protos-and-settings.md](design/protos-and-settings.md) | Three kinds in three places: fixed at build, identity (once per device, read-only), settings (one flat message, changed over Link). | One key-value store for all three. |
| 9 Pins and safety | [safety-and-faults.md](design/safety-and-faults.md) | Three lists (board table, wiring, commands reach wired pins). Every output has a safe value. A hold time bounds an output. A refusal is an error. | Every pin reachable by command by default. |
| 10 Power | [power.md](design/power.md) | The runner alone decides the sleep depth. Deep sleep ends in Boot; a retained block carries what must survive. No standing session. | A standing Bluetooth connection (61 to 69 days [estimate]). |
| 11 When things go wrong | [safety-and-faults.md](design/safety-and-faults.md) | The watchdog guards handlers, not sleep. A crash record, fault counters, one report after a restart, a log ring, a health byte. Safe stays reachable. | A full core dump over Link. |
| 12 Updates | [updates-and-security.md](design/updates-and-security.md) | Two slots, one trial boot, a confirm, a rollback. The framework checks the signature. The chunks are general commands 20 to 23. | One slot with a recovery loader that speaks Link. |
| 13 Security | [updates-and-security.md](design/updates-and-security.md) | Link has no authentication today. Over a radio only reading is served; writes get PERMISSION_DENIED unless `dev_open_radio`. | Our own shared-key check on commands. |
| 14 Generated | [generated.md](design/generated.md) | All runtime code lives in runtime-cpp. A pair file and an API number tie the repositories. `protoc-gen-firmware` (Rust) reads `firmware.yaml` and Link's contract JSON. | The runtime inside the firmware repository. A generator after the first build. |
| 15 Folders, build, flash | [folders-build-flash.md](design/folders-build-flash.md) | Three layouts. One tool `fw` that calls each framework's own build and one careful flash command. | A build system of our own in place of each framework's. |
| Parking sensor | [parking.md](design/parking.md) | The second application, on the real protos: 89 code lines, 13 tests that ran on this computer. The interval is a setting; there is no `SetInterval`. | A `SetInterval` method. |
| Pico store | [pico-store.md](design/pico-store.md) | A log of 256-byte records in four sectors below BTstack's bank, at most 8 keys of at most 240 bytes. We write it (about 250 lines [estimate]). | A file system (LittleFS). |

## Decisions for the owner

Each decision is made as in the middle column. The owner may change it. The last column says what a change costs later, in plain words. All costs are [estimate]. The first nine rows are those of step 2, updated. The rest are new in step 3.

| decision | recommended, or where it stands | cost to change later |
|---|---|---|
| **payload default** | Settled by the owner: protobuf through nanopb. FlatBuffers second, later, with its Verifier always on. Cap'n Proto out. | The application does not change if it sees plain structs. The tooling does: Link's plugin must accept another codec (LN item 3d). No device in the field is touched until it is re-flashed. |
| **command forms** | B (one method with a `oneof`) for the general commands. C (a method for each command) for a product's service. Since step 3 the standard service has two rows and every standard area is a member of a oneof. | From B to C for the general commands is **hard once products are in the field**: the table of every older product would diverge from a new tool. From C to B for a product service is moderate. |
| **events, not tick** | The application is called when something happened or an alarm is due. | Low. A tick is one alarm with `every(period)`. The reverse cannot be built. |
| **hw as C functions, time from Link's os layer** | About twenty `tpp_hw_` functions, plus `tpp_hw_ident_get` and the update group. Time and the wait are Link's `tpp_os_*`. | Moderate. Wrapping time later means two clocks and a second os port for each framework. Arduino cores with no RTOS need a new os port either way (LN item 5). |
| **Arduino libraries make a project Arduino only** | `libraries:` in `firmware.yaml`. Such a project gives up goal 2. | One project and one library at a time: the part that uses the library is rewritten on `tpp_hw_` functions. |
| **proto3 for our own protos, editions accepted** | Our protos stay proto3, so kiln passes with no rule off. An edition file works when its presence features match proto3. | Low for one proto. Moving to an edition means `core::0191::proto-version` on every file until kiln changes. |
| **first board** | Settled by the owner: ESP32-S3 on ESP-IDF. The exact board is not known, so its LED pin is "not known" and `fw check` refuses `pin: unknown`. | Low: one row of the wiring. A board whose LED is addressable RGB needs a part for it, or an LED on a free pin [assumed]. |
| **the 50 ms latency until Link has a wake** | For development only. A battery product needs the wake from Link (LN item 1). | The bound is one number. A battery product cannot be built without LN item 1. |
| **PING only while an output needs the link, and the hold time** | PING every `safe_after` / 2 while an output is away from safe. The hold time stops the load when a program hangs with the link open. | Low in code. The battery cost is a wake-up every `safe_after` / 2 for a device with such an output. Not measured. |
| **beacon on every wake, or only on a change and at the heartbeat** | Not settled; both shown in [power.md](design/power.md). On the S3 with ESP-IDF and a real wake: 299 days with a beacon on every wake, 445 days (1.22 years) on a change and at the heartbeat [estimate]. The second keeps a year only while the boot takes under about 130 ms (100 ms is a guess). It gives up a proof of life every 30 s. The nRF54L15 reaches a year with room but has no Link board. | Low in code (a build value and a rule of the application). It changes what the gateway sees: silence between heartbeats. A gateway that needs a proof of life every wake needs the first. |
| **the interval over Bluetooth: `dev_open_radio`, the cable, or Link's encryption** | Not settled. The interval is a setting. Over Bluetooth a write is refused until Link has encryption, unless `dev_open_radio` is on (then anyone in range can change it). So a sealed sensor keeps the interval it left the bench with. | The switch is a development switch and a release build refuses it. Waiting for Link's encryption costs nothing in code and means no change in the field until then. |
| **signed updates on the Pico 2** | Not settled. A Pico 2 build has **no** signed update, and says so in the device information. Two ways out: download the mbedtls release that the SDK names into the SDK (a download to approve), or burn OTP on that board (cannot be undone). | The download is cheap and the code is the framework's. Burning OTP cannot be undone on that board. |
| **the heartbeat value of a battery product** | 900 s as the default. | One setting. With 60 s the S3 gets 237 days instead of 299 (every wake) and 284 instead of 445 (on change) [estimate]. |
| **where goal 3 stands** | For Blink about 80% of what a project adds is generated (about 75% if half of the estimates are too high), so the goal is met at its edge. The count for the parking sensor is in [parking.md](design/parking.md). The plugin that would write the rest is not written. | Whether this count is the right test of goal 3 is the owner's. The cost is the plugin (about 3,000 lines of Rust [estimate]). |
| **the claim, and wake-ups, over a radio** | Not settled (13.7, 13.8). The first peer that reaches an unclaimed device claims it. Nothing limits how often a stranger can wake the device, only how long one stranger holds the connection (`idle_close_s`). | A stronger claim needs Link's keys. A rule that stops advertising after many refusals is small; its cost is a device that is quiet when it should answer. |
| **`max_message` of the standard service** | 244 bytes now. A reply of 240 does not fit one Bluetooth packet in every case (7, Open 2). | Lowering it means smaller batches. The proto grows only by oneof members, so a later change is harder in the field. |

## Not checked

This list keeps what concerns the whole. Each part has its own list. Read them with this one:

- [shape.md](design/shape.md): "Not checked" at its end (parts 1 to 6, payload code, Blink).
- [protos-and-settings.md](design/protos-and-settings.md): "8.6 What is not designed" and "Open" of parts 7 and 8.
- [safety-and-faults.md](design/safety-and-faults.md): the "Open" lines of parts 9 and 11.
- [power.md](design/power.md): "Open" and "Not checked".
- [updates-and-security.md](design/updates-and-security.md): the "Open" lines of parts 12 and 13.
- [generated.md](design/generated.md): "Open, in one place" and "Not checked".
- [folders-build-flash.md](design/folders-build-flash.md): "Open" and "Not checked".
- [pico-store.md](design/pico-store.md): "Open".
- [parking.md](design/parking.md): what it says is not shown.

The whole:

- **Nothing ran on a board.** Five sketches ran on this Mac only (`design/blink`, `design/commands`, `design/prefix`, `design/parking`, and the calculation of `design/power`). Everything else was read. No generator, no `fw`, no library, no hw implementation, no store and no board file exists.
- **Every battery number is an estimate.** No current, boot time or wake time was measured. The one-year question is decided by a measurement on a module.
- Values marked [assumed] or [estimate] are listed in the part that uses them. The ones that shape the whole design: 50 ms latency, `safe_after` 5 s, 3 crashes in 10 minutes, one flash write a minute, `idle_close_s` 30 s, the retained block size.
- **Places where parts still disagree** (found while this index was written; the ruling of step 3 holds in each case): [updates-and-security.md](design/updates-and-security.md) 12.6 names the two standard rows "DeviceEvent and ExecuteCommand", the stand-in of `design/prefix`; the real rows are `ExecuteCommand` (32) and `PublishEvent` (33). [protos-and-settings.md](design/protos-and-settings.md) quotes the sizes of form B of step 2 (8,544 B, dispatch 806 B); after the fix of step 3 they are 8,644 B and 880 B ([shape.md](design/shape.md) part 6). Its Open 6 speaks of an outline of the parking sensor that [shape.md](design/shape.md) has replaced by the sketch. The retained block is "at most 64 bytes" in [power.md](design/power.md) and holds a 32-byte crash record and about 32 bytes of fault counters in [safety-and-faults.md](design/safety-and-faults.md): the sizes do not add up.
- Vendor pages were read through a summarising fetch tool unless the part says it read the page as text.

**Downloads to approve.** None was needed to write this design. Nothing was fetched. Three downloads would close a question:

| name | source | licence | size | closes |
|---|---|---|---|---|
| esp32-arduino-libs, the release for ESP-IDF 5.5 | github.com/espressif/esp32-arduino-libs | per repository, not read | not known | whether the prebuilt Arduino libraries have power management |
| flatcc 0.6.4 | github.com/dvidelabs/flatcc | Apache-2.0 [published, via PP §1] | not checked (estimate: under 5 MB) | whether Buffers' C output for FlatBuffers works |
| the mbedtls release that the Pico SDK names | into the Pico SDK folder | not read | not known | a signed update on the Pico 2 (part 12) |
