# Blink

A device with one LED that a computer switches over Link. The owner writes `app/app.hpp` (two handlers), `firmware.yaml` and `proto/`; `gen/` is generated and is
committed. **The same app source builds for a computer and for the ESP32-S3.** The LED of `firmware.yaml` is the board's built-in addressable RGB LED (`kind: ws2812`).

> **Which way is which.** This is the smallest project that shows every step by hand: its own `CMakeLists.txt`, its own ESP-IDF project in `esp-idf/`, and `transports:` in `firmware.yaml`. For a project of your
> own use [`fw new`](../../docs/new-project.md): `config/` says USB or Bluetooth and the rest, and the build files are generated. [`../build-light`](../build-light), [`../parts`](../parts),
> [`../dial`](../dial) and [`../bench`](../bench) have that layout.

**It ran on a board**, an ESP32-S3 with its LED on GPIO 48, on 28 December 2026: the LED switched, and a person saw it blink. That was a copy of this project with `pin: 48` and `transports: [usb]`,
built before the changes of that evening. The project as it is here, with Link on UART0, has not run on a board. On this computer the tests pass and the device program talks to `blink_ctl` over a pseudo-terminal; the ESP32-S3 image compiles and links.

<p align="center">
  <img src="../../docs/assets/blink-run.svg" alt="From boot to a switched LED: the device sets its outputs safe, the link opens and the handshake runs; then blink_ctl on switches the LED and the device answers." width="900">
</p>

The device makes its outputs safe and opens the link; then `blink_ctl` shakes hands, asks for the LED on and gets the answer.

## Files

| Path | What it is |
| --- | --- |
| `firmware.yaml` | board, framework, transport and the wiring of the LED. **Its pin is `unknown`: set it** |
| `firmware.test-pin.yaml` | the same with a TEST pin (2), only to prove build, link and tests |
| `proto/blink/v1/blink.proto`, `link.yaml`, `link.lock` | the service `Blink` (`GetLed`, `SwitchLed`), Link's rules, the table of ids (never edited) |
| `app/app.hpp` | the application; names no framework and no pin |
| `gen/` | generated: Link's code (`link/`, `test/`), nanopb structs, and `firmware/` (written by `protoc-gen-firmware`) |
| `host/blink_ctl.cpp` | the program for the computer: `blink_ctl PORT get|on|off` (stand-in for the later `fwctl`) |
| `gateway/` | gRPC for a backend: `blink_gateway` turns each gRPC call into the same call over Link ([README](gateway/README.md)). Built with `-DBLINK_GATEWAY=ON` |
| `test/` | unit tests on the simulated chip; `e2e.sh` and `pty_wire.c` for the end-to-end test |
| `esp-idf/` | the ESP-IDF project: Link on UART0 (GPIO 43 and 44), the console on USB Serial/JTAG |

## Set the pin

A build refuses `pin: unknown`. ESP32-S3-DevKitC-1 boards use GPIO 48 (first version) or 38 (v1.1) as far as we know; check the print on your board. Put the number in
`firmware.yaml`, run `fw generate --project .` (`gen/` must follow the wiring file; there is no ready-made file per pin), and build. Without a board, build with
`-DTPP_WIRING=firmware.test-pin.yaml`: the pin is only a test value.

## Build and test on the computer

`TPP_RUNTIME_CPP` is the runtime-cpp checkout (it holds `link/` and `firmware/`), `TPP_NANOPB_DIR` a nanopb 0.4 folder. Nothing is downloaded.

```sh
cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb> -DTPP_WIRING=firmware.test-pin.yaml [-DTPP_SANITIZE=ON]
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure
```

`blink_test` runs the real App on the simulated chip with a host on Link's memory wire. `blink_e2e` runs the real `blink_device` and the real `blink_ctl` on two
pseudo-terminals: get, on, get, off, get; the same after boot text on the line; and a clear failure when nobody answers or the port does not exist.
By hand: `pty_wire` prints two ports; run `BUILD/blink_device PORT_A` and `BUILD/blink_ctl PORT_B on`.

## Build for the ESP32-S3

ESP-IDF 6.1, offline. The wiring file must be the one `gen/` was made from.

```sh
export TPP_RUNTIME_CPP=<runtime-cpp> TPP_NANOPB_DIR=<nanopb> TPP_WIRING=firmware.test-pin.yaml
idf.py -C esp-idf -B BUILD-IDF set-target esp32s3 build
```

The image compiles and links. This image was not run on a board; a copy with another pin and transport was (see the top).

## Flash and switch the LED

Flashing needs **esptool 5.x**, which ESP-IDF 6.1 brings: `idf.py -B BUILD-IDF -p PORT flash`. With the board's USB-serial bridge on UART0
(GPIO 43 and 44), the same cable carries Link; the console is on the chip's USB Serial/JTAG. Other boards: change the pins in menuconfig, "Link".

```sh
BUILD/blink_ctl PORT on       # led on
BUILD/blink_ctl PORT get      # led on
BUILD/blink_ctl PORT off      # led off
```

`blink_ctl` waits up to 8 s for the handshake (a board may print boot text and reset when the port opens), then calls with a 3 s deadline. It exits 0, or 1 with one sentence
when the port cannot be opened, nothing answers, or the call fails.

## Not there yet

- A run on a board with Link on UART0. The LED pin is `unknown` until you set it.
- The standard `Device` service is not served: Link answers its ids as Unimplemented. `device_service: true` in `firmware.yaml` turns it on ([`../bench`](../bench)); it is off here to keep the image small.
