# What firmware needs from Link

For the Link session. One entry each: what, why, and what firmware does meanwhile.
Started in step 1 (Ground), updated in step 2 (Shape), 27 December 2026. Only needs that are already clear.
Read from snapshots: runtime-cpp `pairing` 18bf2f6, link `pairing` 403cb23. Nothing here has run on a board.

## 1. A way to wake the wait from outside

- **What.** One of two things: `Connect` and `Use` take a `tpp_os_signal` of the application and wake that one, or a call on the `Connection` that ends `wait` early and may be called from an interrupt. On every transport.
- **Why.** A battery device has one place where it sleeps. A sensor interrupt or a button must end that sleep. Today `Connection::wait` sleeps per transport and nothing can end it from outside. The memory transport has no wait at all.
- **Meanwhile.** The firmware's runner waits with `Connection::wait`. When the application watches a pin, the runner bounds that wait (50 ms as a first value), so such a device wakes 20 times a second. With no pin watch the wait is not bounded.

## 2. A clock that stays right through sleep

- **What.** `tpp_os_now_ms` stays monotonic and correct across FreeRTOS tickless idle and ESP-IDF light sleep, with a test that shows it. Say what a device does after deep sleep, where RAM is lost and the clock starts again.
- **Why.** Every Link timer and every alarm of the application uses this clock. The specification does not say what a device that sleeps between two reports should do: it comes back as a new session and pays a handshake each time.
- **Meanwhile.** The design treats every wake from deep sleep as a restart with a new session, and marks the cost of the handshake as not measured.

## 3. Payload code: nanopb first, and what stops another codec

Firmware's recommended default is protobuf through nanopb (the owner decides). nanopb 0.4.9.3 is on disk and was used for real in the sketches.

- **What, a.** The glue between the generated C++ and nanopb. By default the generated service header includes `blink/v1/blink.pb.h` and names `::blink::v1::Led`. nanopb writes a file of that same name, with the C name `blink_v1_Led`. The sketch sends the include to a hand-written header with `c_include`; that header gives the aliases and the `CodecFor` specialisations.
- **What, b.** The nanopb `.options` file from the bounds in the proto. It is written by hand. Buffers has no nanopb target.
- **What, c.** One number for the largest message. For one message of the command sketches Link says 245 bytes and nanopb says 381 (`design/commands/README.md`, "Things that looked wrong or surprising"). The cause is not found; that README gives an estimate. generator.md describes a compile-time check for this (section 8, `nanopb_assert`; section 13.1, `TPP_LINK_NANOPB_DEFINE`). Neither name is in `plugin/src` or in runtime-cpp at these commits.
- **What, d.** Another codec. `link.yaml` refuses every codec but protobuf, the generated code writes the protobuf id itself, and the sizes are computed for protobuf only. The runtime is ready: any type with a `CodecFor` works. Not needed for the default. Needed before FlatBuffers can be a second codec.
- **Why.** Firmware's goal is that a new sensor costs one hand-written function, not a codec and two glue files.
- **Meanwhile.** The glue and the `.options` file are written by hand in `design/blink` and `design/commands`, and marked.

## 4. Advertising data next to the Link service

- **What.** Confirm that with `bluetooth::Use` the application may set its own advertising data (a beacon, a second advertising set) while Link serves its GATT service on the same stack. If not, an option for it.
- **Why.** The parking sensor advertises as a beacon and also talks Link. `Connect` advertises only the name.
- **Meanwhile.** The design uses `Use`: the firmware starts the stack and owns the advertising. Nothing of this has run on a radio.

## 5. Boards and frameworks that the firmware plan names

- **What.** An ESP32-C6 board folder. The ESP32 boards built with Arduino. An OS port for an Arduino core that has no RTOS (a flag, wait-for-interrupt, `millis` widened to 64 bits). A Zephyr module that is not tied to one board: its Kconfig gate names the nRF52840 DK.
- **Why.** Link has `host`, `esp32s3`, `pico2w` and `nrf52840dk`. The owner wants Arduino as a full framework, and Zephyr must stay possible as a fourth.
- **Meanwhile.** The design names only what exists, and lists the rest as "needs a Link board or port". First light is the ESP32-S3 on ESP-IDF, which Link has.

## 6. A runtime for the other end

- **What.** A Link runtime for a computer in Go or Rust, and the matching target in `protoc-gen-link`.
- **Why.** The control tool of the build needs one. No Link code exists in runtime-go or runtime-rs. The only C++ host is in the tests (`link/tests/service/host_program.hpp`).
- **Meanwhile.** Tests on a computer use the C++ runtime on both ends over the memory transport, with the plugin's `role=host` output. No second runtime is written here.

## 7. One table per link, and a tool that knows only the standard services

- **What.** A way for a general tool to talk to any product device without that product's table. Today the usable ids are those of the shorter table, and only when it is a prefix of the longer one; tables that diverge disable every id (spec.md 9.3). All services of an application share one table and one `link.lock`.
- **Why.** Every device has the same general commands (information, pins, restart). A tool that knows only those must work with every product. If each general command were a method of its own, the first new one would make the tool's table and every older product's table diverge. The same holds for every other standard service, such as settings and update.
- **Meanwhile.** The general commands are one method with a `oneof`. It is the first row of every `link.lock` and never grows in the table. A product's own service has one method for each command.

## 8. A method must not run twice

- **What.** Confirm that with `Limits::parked` equal to `max_calls` a reply that cannot be sent at once is always kept, so the handler never has to answer Busy after it has done the work. Or give generated code a way to know that a request is a repeat.
- **Why.** A handler that answers Busy is called again when the host sends the request again. Switching an LED twice is harmless. Restarting twice, or counting twice, is not.
- **Meanwhile.** The application base of the sketch sets `parked` to `max_calls` and says in a comment what happens when every kept place is full.

## Seen while reading (not needs)

- The Pico SDK file `embedded/.toolchains/pico/pico-sdk/src/rp2_common/pico_btstack/LICENSE.RP` grants customers the use of BTstack in products made with the Pico W, Pico 2 W and RM2. runtime-cpp `README.md` line 394 says only that BTstack's own licence forbids commercial use without an agreement.
- link `docs/generator.md` section 1 (lines 18 and 51) says the kiln-abi crate is not used, while lines 696, 699 and 758 describe a design with it. `plugin/Cargo.toml` line 17 has an empty `[dependencies]`.
- link `docs/generator.md` section 8 (line 689) describes the parameter `nanopb_assert=1`, and `plugin/src` has no such parameter. Line 2389 says the C adapter now always writes that assertion. The macro that line names, `TPP_LINK_NANOPB_DEFINE`, is not in runtime-cpp.
- runtime-cpp `README.md` lines 302-303 still call the header of `link/tests/service` hand-written. `link/tests/service/BUILD.bazel` lines 9-10 say the files are byte-for-byte copies of generator golden files, and `Thermometer.service.hpp` starts with "GENERATED by protoc-gen-link".
- link `README.md` line 81 says the generated C service with kept replies "is being implemented", while link `plugin/README.md` lines 116-118 describe kept replies in the C service as built.
- The generated `Codecs::kId` (for example `link/tests/service/acme/device/v1/Device.service.hpp` line 21) is read by nothing in runtime-cpp `link`: `grep kId` finds only the generated headers, golden files, and unrelated constants in `benches` and `fuzz`.
- link `docs/api.md` line 1918 says the platforms README "How to add a board" is not written. runtime-cpp `link/platforms/README.md` exists, titled "Add a board", with status draft.
