# Changes to the build prompt

For `embedded/firmware-prompt.md`, which is **not edited**. Each change gives the section, the sentence now, the sentence it should be, and why (with the part that decides it). Written in step 3 (Depth), 27 December 2026, after the parts of `docs/design/` and the rulings of that day. Parts: `shape.md` (1 to 6), `protos-and-settings.md` (7, 8), `safety-and-faults.md` (9, 11), `power.md` (10), `updates-and-security.md` (12, 13), `generated.md` (14), `folders-build-flash.md` (15), `pico-store.md`. Link at `60d1346`, runtime-cpp at `ae96e81`. Nothing here has run on a board.

## 1. Where

**Now.**
> embedded/firmware: empty. This job fills it.
> Another session is working on link and on Link in all four runtimes (C++, Kotlin, Go, Rust): do not edit them. If you need a change there, write down what and why, and tell me.

**Should be.**
embedded/firmware holds the design (docs/, proto/, examples/, the throw-away sketches in design/), and later the plugin, the tool `fw`, the template and the vectors. The code that runs on a device lives in runtime-cpp, in a new capability folder `firmware` beside `link`. Phase 2 may write in runtime-cpp, in that folder only, on its own branch or worktree, as agreed with the Link session. Link, Buffers, kiln and every other folder of Link stay read-only. A change that is needed in Link still goes to LINK-NEEDS.md.

**Why.** The owner's rule is that shared runtime code lives in the runtime repositories (part 14, generated.md 14.1; part 15, folders-build-flash.md A.2). Without permission to write there, Phase 2 cannot start. Two lines outside the folder (members.txt, the clang-tidy filter) are listed for the Link session in LINK-NEEDS entry 11.

## 2. Where Link stands, 27 December 2026

**Now.**
> Being built now, in this order: streaming, a simpler generated API, ready payload code for nanopb, the Go and Rust runtimes, encryption, MQTT and CAN, updates. Names in the generated code will change, so do not write against today's.
> Before Phase 2, ask me whether the generated API and the Go runtime are ready.

**Should be.**
Where Link stands, at link `60d1346` and runtime-cpp `ae96e81`: streaming is in the core and the plugin (a client-stream call exists; firmware does not use it). The simpler generated API (`api=service`) and the nanopb adapter with `target=nanopb` exist. No Go or Rust runtime exists (the `feat/link` branches are empty). Link's own encryption is specification and test vectors only; no runtime has it. There is no MQTT or CAN driver and no update capability. Boards: `host`, `esp32s3`, `pico2w`, `nrf52840dk`, compiled and never run on a board; no ESP32-C6 board and no Arduino build. Before Phase 2 the owner is asked only about the Go and Rust runtimes (not ready) and the permission of change 1.

**Why.** A1 of step 3 (read at those commits) and LINK-NEEDS.md entries 1 to 9. The old list says nanopb and the generated API are "being built"; both are met (LINK-NEEDS, "Met since step 2"). The open question about the Go runtime has an answer: no. The text goes old again, so the line "Check the repositories, not this text" stays.

## 3. What it does, item 4 (My code)

**Now.**
> **My code.** One folder, app/, with start, tick, on_command and on_event. A blank app builds and runs.

**Should be.**
**My code.** One folder, `app/`, with one struct that derives from a generated base. It has one member function for each method of the product's service, and the optional hooks `started()`, `link_up()`, `link_lost()`, `settings_changed()` and `settings_allowed(next)`. A period is an alarm the application sets; there is no tick. A blank app builds and runs, and answers UNIMPLEMENTED to a method it does not have.

**Why.** Part 5 (shape.md): `on_command` would get an untyped command, `tick` fights sleep (goal 5), and "tick" and "event" are Link's words (Names table). The owner writes a proto, `firmware.yaml` and one struct; Blink is 14 code lines.

## 4. The first table (the three layers)

**Now.**
> What runs on the device: board, framework, drivers, application

**Should be.**
What runs on the device: board, framework, parts, application

**Why.** "Driver" is Link's word for a transport. Our word for the code of one thing wired to the chip is "part" (Names table; part 1, shape.md; the capability has no `drivers/` folder, part 15 A.2). Same change wherever the prompt says "drivers".

## 5. Pins (What it does, item 3)

**Now.**
> Each board has a table of pins that may be used. Flash, PSRAM, USB and boot pins are refused with a clear error, not silently ignored.
> Each output has a safe value. When the link is lost for longer than a set time, outputs go to it.

**Should be.**
Each board has a pin table (`boards/NAME/pins.yaml`), and the project's wiring says which pins it uses; the general pin commands reach wired pins only. Flash, PSRAM, USB, Link's own UART and the radio's pins are refused with PERMISSION_DENIED or OUT_OF_RANGE and a log entry. A strapping (boot) pin may be wired as an input (a button on GPIO0) and is never reached by a command. Each output has a safe value; an output marked "needs the link" is also written with a hold time and returns to safe when it ends, and goes safe when the link is lost for longer than `safe_after`. Firmware is not a safety device: a load that moves or heats needs a hardware interlock.

**Why.** Part 9 (safety-and-faults.md): three lists, a hold time beside the PING of part 4, the strapping-pin rule, and the plain statement about interlocks. The hold time covers a controlling program that hangs with the link open, which PING does not.

## 6. What it does, item 5 (Updates)

**Now.**
> **Updates.** Through the updates capability above Link, when it is finished. Until then leave the place for it and say so.

**Should be.**
**Updates.** Link has no update capability. The device takes the image as four general commands (begin, write chunk at offset, finish, confirm: numbers 20 to 23 of ExecuteCommand), writes it to the slot that is not running, starts it once on trial, and keeps it only after a confirm; a restart before the confirm goes back. The framework checks the signature; no fuse or OTP is burned. A Pico 2 build has no signed update until the owner chooses. Design only.

**Why.** Part 12 (updates-and-security.md). The carrier exists in Link (a client-stream call) but is not used; the standard table stays two rows. The Pico 2 case is one of the owner's decisions in the index.

## 7. Template and annotations, the generator

**Now.**
> - **A generator, protoc-gen-firmware: not in this job.** Write one page at the end on what it would generate, with the hand-written code as the example.
> 6. **Template, updates, and the page on a generator.**

**Should be.**
- **A generator, protoc-gen-firmware, is part of the first build.** It is written in Rust, right after first light (Phase 2), when the first LED blinks. Its test files are the hand-written files of the sketches. `fw check` and the plugin share one reader of `firmware.yaml`.
6. **Template and updates.**

**Why.** Part 14.3 (generated.md), D4 and "Rejected: a generator after the first build": hand-written bases drift, the four "No" rows of goal 3 cannot be passed without one, and the pin check of part 9 needs a reader of `firmware.yaml` before the first user wires a pin.

## 8. Template and annotations, the protos

**Now.**
> The protos use the newest edition that the current kiln supports, and pass kiln -D warnings with no rule turned off. If a lint rule objects to editions, show me the conflict; do not turn it off.

**Should be.**
Our protos are proto3 and pass `kiln -D warnings` with no rule turned off. The same file in edition 2023 gives the same bytes with one feature line (`field_presence = IMPLICIT`) and kiln reports `core::0191::proto-version` on it; the rule stays on, so no proto of ours uses an edition today. The design accepts both, and the later generator writes the nanopb `.options` line that makes an edition file match proto3.

**Why.** shape.md, "proto3 and editions" (measured with kiln 0.3.0 on the sketch `design/editions`), and the index decision "proto3 for our own protos, editions accepted". This is the conflict the prompt asked to be shown.

## 9. Payloads

**Now.**
> Then show that the same pin command also works as FlatBuffers, chosen by Link's codec id, with sizes and speed next to each other.
> If Buffers cannot generate what you need today, tell me what is missing.

**Should be.**
FlatBuffers chosen by Link's codec id cannot be shown today: Link's plugin refuses a codec other than protobuf, writes the protobuf id into generated code, and computes sizes for protobuf only (LINK-NEEDS entry 9). Sizes and speed of FlatBuffers can be shown by hand beside protobuf, without Link's codec id, if the owner approves the download of flatcc (named in the index). Cap'n Proto is out (it cannot be built for a microcontroller as is). Buffers has no nanopb target, no `.options` file and no plain C target; Link's plugin writes the nanopb options today (`target=nanopb`), so firmware treats them as Link's now and Buffers' later.

**Why.** Payload code (shape.md) and part 14.3. Buffers a724044 has no nanopb output; Link's `target=nanopb` and the adapter in runtime-cpp exist (LINK-NEEDS, "Met since step 2").

## 10. Control it from Go

**Now.**
> - Use the Link runtime in runtime-go and the Go code that protoc-gen-link generates. Both come from the Link session; if they are not finished, stop and tell me. Do not write a second one.
> - A small Go program, fwctl: list devices, show device information, read and set a pin, watch an input, run a command. And a small Go server that does the same over HTTP, so that a backend can use it. Then one small example that sends the same pin command from Rust.

**Should be.**
Host tools are Rust. Neither runtime-go nor runtime-rs has Link code, and `protoc-gen-link` has no Go or Rust target, so the control program cannot be written yet; the Link session is asked for a Rust runtime first and a Go one after (LINK-NEEDS entry 8). The build and flash tool `fw` (new, build, flash, watch, check) is Rust and does not need Link. The control program (list devices, device information, read and set a pin, watch an input, run a command) is Rust too, on that runtime. The Go server and the Go checks (`go vet`, the race detector) apply only if a Go program exists. Until then control is shown from the C++ host over the memory transport in tests, and a typed Kotlin client of the standard service is possible. Workers write C, C++, Rust and Kotlin, not Go.

**Why.** Part 15 C (folders-build-flash.md: `fw` is Rust, "no Python of ours") and the common rule "host tools are Rust". Measured at the commits: runtime-go 94487e8 and runtime-rs e284666 have no Link file, and the plugin targets are c, cpp, kotlin, contract, nanopb.

## 11. Flashing

**Now.**
> It finds the board, checks that the chip is the one the firmware was built for, and shows both before it writes.
> An empty chip has no radio firmware, so the first flash goes over USB. After that, updates can go over Link.

**Should be.**
`fw flash` is the one command, with ten stages (part 15, E): build, find the board, read the chip, check that secure boot and flash encryption are off, compare chip and flash size with the build and show both, save the whole flash to `build/backup/` (mode 0600; a backup is a clone of the device), write, restart, watch, report. A different chip or flash size stops the command with no option to go on. A chip is not a board: two boards with the same chip and flash size look the same, and the display says so. It calls esptool, `idf.py` and picotool only, never `espefuse`, `espsecure`, `--force` or a picotool OTP command. The first flash is over USB. After that, updates go over Link with the commands of change 6; a Pico 2 build has no signed update until the owner chooses.

**Why.** Part 15 E (folders-build-flash.md), with the plain-words text for "board not found" and the allow-list of vendor commands. Nothing was run: no vendor tool is on this computer.

## 12. Rules (radio)

**Now.**
> Anyone near the board can reach it over Bluetooth, and anyone on the network over Wi-Fi. Say plainly what is protected and what is not. Controlling pins over radio without encryption is a development option that is off by default. Do not invent cryptography.

**Should be.**
Anyone near the board can reach it over Bluetooth, and anyone on the network over Wi-Fi, and Link has no authentication and no encryption in any runtime. So over a radio the device serves reading only; writes (pins, PWM, settings, restart, update, and also `pin_setup`, `pin_watch` and `log_level`) are answered PERMISSION_DENIED unless the development switch `dev_open_radio` is on. It is off by default, a release build refuses it, and the device information shows it. A session with no accepted call for `idle_close_s` is closed by the device. The claim is a flag, not protection. The table of what is and is not protected is 13.9. No cryptography is invented: signatures are the framework's.

**Why.** Part 13 (updates-and-security.md), with the rulings on the product methods (reading only if marked NO_SIDE_EFFECTS), the batch rule, the idle close and the memory transport (refused in a release build).

## 13. The special version: it shows up on the phone

**Now.**
> A build option, setup, for a board that should appear on a phone as soon as it starts.
> After setup the board leaves setup mode. Holding a button brings it back. A board in setup mode accepts nothing except setup until it is paired.

**Should be.**
A build option, claim, for a board that should wait for its owner. A board with no owner is in the life state Unclaimed: pins safe, only the claim service served. After a claim it goes on to LinkWait. Holding a button brings a claimed board back to Unclaimed. The claim sets an owner flag and has no secret; the first peer that reaches the board claims it, so it is a flag and not protection. The three phone ways (Companion Device Manager, Fast Pair, AccessorySetupKit) need advertising data beside Link's service, which Link has not run (LINK-NEEDS entry 4). Phase 5 is named "Claim version".

**Why.** Part 4 (shape.md, Unclaimed "is the build prompt's setup mode") and part 13.8 (updates-and-security.md). "Setup" and "paired" would promise more than the claim gives; "pairing" is Bluetooth's own word for something else (13.4).

## 14. Boards and frameworks, Arduino

**Now.**
> Three frameworks only: **ESP-IDF, Arduino and FreeRTOS**. The same application source builds for all three; the framework is chosen by the build, never by an #ifdef in application code.
> 3. **The other frameworks and boards.** Arduino, then FreeRTOS on the Pico 2 W, then the ESP32-C6.

**Should be.**
Three frameworks first, Zephyr possible later as a fourth: ESP-IDF, Arduino and FreeRTOS. The same application source builds for all three (the layer check and the `#ifdef` check enforce it). **Link has no Arduino build and no ESP32-C6 board** (LINK-NEEDS entry 7), so an Arduino firmware cannot be linked yet and `fw build --framework arduino` stops with a plain message. A project that lists Arduino libraries is Arduino only and gives up the one-source goal. Phase 3 order: FreeRTOS on the Pico 2 W first (Link has its board; it compiles only), then Arduino and the ESP32-C6 when Link has them.

**Why.** Part 1 and part 2 (shape.md), part 15 B.2 and A.2 (folders-build-flash.md). Measured at the commits: Link's boards are host, esp32s3, pico2w, nrf52840dk, and its README says "Arduino on ESP32: not built".

## 15. Battery (a goal the prompt does not state)

**Now.**
> (The prompt says nothing about this.)

**Should be.**
Add to the opening, after the table of layers: **A battery device sleeps, and a battery product runs at least a year.** The receiver is assumed to be a mains-powered gateway over Bluetooth. The 50 ms bounded wait of the runner is for development only; a battery product needs a real wake from Link (LINK-NEEDS entry 1). Deep sleep ends in Boot, an open Link session holds deep sleep, and what must survive is in the retained block (at most 512 bytes [estimate of the need]) or in the store. Every battery number in the design is an estimate; the one-year question is decided by a measurement on a module.

**Why.** Part 10 (power.md) and goal 5 of the index. On the ESP32-S3 with ESP-IDF the estimate is 299 days with a beacon on every wake and 445 days on a change and at the heartbeat (the owner chooses; the index shows both). With the prebuilt Arduino libraries it is shorter, because they have no automatic light sleep (part 10), so a battery product on Arduino is not designed.

## 16. Rules (the LED and the board)

**Now.**
> Each README says how to go from a clean machine to a blinking LED, and every command in it has been run.

**Should be.**
Each README says how to go from a clean machine to a blinking LED, and every command in it has been run. The LED pin of the owner's ESP32-S3 board is not known: the example says `pin: unknown`, `fw check` refuses a build with an unknown pin, and the README tells the owner to set the pin from the board's schematic. No text gives a pin number for it as a fact; the pin 2 of the sketch is the simulated chip's. If the board's LED is an addressable RGB part, it needs a part of its own or an LED on a free pin.

**Why.** Part 5 (shape.md, Blink), the index ("first board") and part 15 C (the check "pin not known"). The prompt names the board only as "ESP32-S3, which I have".

## 17. The application API of a battery product, and the first battery test (Phases, item 2)

**Now.**
> 2. **First light, on the ESP32-S3 with ESP-IDF.** Boot, device information, commands and pins, over serial, controlled by fwctl from my Mac. The flash command.

**Should be.**
Add after the last sentence: **The application API of a battery product** has three more parts, shown in the sketch `design/parking`. (1) `kept`: one plain struct `Kept`, at most 128 bytes, the only state of the application that survives a deep sleep; the generated base saves it in the retained block and puts it back before `started()`; it is all zero at power on. `started()` runs at every Boot and arms the same alarms in the same order. (2) `runner().want_link()`: the transport starts only when the application asks, and the application gets `link_up()` when a session opens. (3) **The report that waits:** a report made while no session is open is not sent; the application keeps the reason in `kept` and sends it in `link_up()`, and the report number is taken only when a report is really sent. **The first battery test of Phase 2 is a wake cycle on the simulated chip:** the sketch `design/parking` has it (a chip that destroys the application at every deep sleep and builds it again; 53 tests on a computer, none on a board). The second is the same cycle on the ESP32-S3 board, with the radio, the retained memory and a real wake, not run before the owner agrees to use the board. The owner's file of the sketch is about 100 code lines (see design/parking/README.md). No battery life is claimed from either: a year is decided by a measurement on a module.

**Why.** Part 10 (power.md, "The parking sensor: no standing session"), part 14 (generated.md, 14.3, "The base and a deep sleep") and protos-and-settings.md 8.4 (the settings copy). The sketch's README lists what it does not show: a real chip, a real radio, the store, the back-off, and a report lost in a closing session. The wake from Link (LINK-NEEDS entry 1) and a report known to have arrived (entry 12) are still asked of Link.
