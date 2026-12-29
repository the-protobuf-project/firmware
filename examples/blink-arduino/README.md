# Blink for Arduino

The project [`../blink`](../blink) again, built with Arduino. One line of `firmware.yaml` makes the difference: `framework: arduino`.
`app/app.hpp` is the file of `../blink`, byte for byte; two tests hold that.

**It ran on a board**, an ESP32-S3 with its LED on GPIO 48, over USB, on 29 December 2026: it answered get, on and off, 30 connections of 30, and again after a restart.
That was a copy of this project with `pin: 48` and `transports: [usb]`. As it stands here, with Link on UART0, it has not run on a board.

## What you write

| Path | What it is |
| --- | --- |
| `app/app.hpp` | your application: one function for each method of the service |
| `firmware.yaml` | board, framework and wiring. **Its pin is `unknown`: set it** ([how](../blink/README.md#set-the-pin)) |
| `proto/`, `link.yaml` | the service and Link's rules |

You write no `.ino` file. `fw generate` makes it (`gen/firmware/blink.ino`): `setup()` starts the device and `loop()` runs it. `loop()` does not come back while the
device runs, so there is no place for code of yours in it: use the alarms of the runner in your app.
`Serial` is on the USB port of the chip. UART0 (GPIO 43 and 44) carries Link: do not use it.
With `transports: [usb]` the chip's USB port carries Link instead: one cable is enough, and your app must not call `Serial.begin()`.

## Build with fw

You need `arduino-cli` and the board package `esp32` by Espressif, version 4.0.0 (Arduino IDE: Boards Manager). fw installs neither. You also need a runtime-cpp
checkout, nanopb and the generators ([tool/README.md](../../tool/README.md) lists every flag).

```sh
fw generate --project .                                    # after you set the pin
fw build --project . --runtime <runtime-cpp> --nanopb-dir <nanopb>
fw flash --project . --runtime <runtime-cpp> --nanopb-dir <nanopb> --dry-run      # shows every command, writes nothing
```

The core expects 4MB of flash. For a board with another size add its option, for example `--arduino-options FlashSize=8M`.
Without a board, copy `firmware.test-pin.yaml` over `firmware.yaml` in a copy of the project: pin 2 is only a test value.

## Open it in the Arduino IDE

`fw build` leaves a sketchbook in `build/esp32s3-arduino/`. In the IDE:

1. Settings, Sketchbook location: that folder (its full path).
2. File, Open: `build/esp32s3-arduino/blink/blink.ino`.
3. Tools, Board: ESP32S3 Dev Module. Set **USB CDC On Boot: Enabled** (the build stops without it), USB Mode: Hardware CDC and JTAG, Core Debug Level: None,
   Erase All Flash Before Sketch Upload: Disabled, and the flash size of your board.

Do not edit there: the next `fw build` writes the files again. Change `app/` and run `fw build`. These steps follow how Arduino lays out a sketchbook; the IDE itself was not
tried. An upload from the IDE makes no backup, as `fw flash` does.

## Libraries

Add `libraries: [Preferences]` at the top level of `firmware.yaml` to use an Arduino library in your app. The project then builds only for Arduino. This project lists none.

## Test on the computer

```sh
cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb> -DTPP_WIRING=firmware.test-pin.yaml [-DTPP_SANITIZE=ON]
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure
```

The test sources are those of `../blink`, used and not copied.

## Size

ESP32-S3, test pin, the whole image as `xtensa-esp32s3-elf-size` prints it (compiled on 28 December 2026 with runtime-cpp `ef0e645`, not run):

| Build | text | data |
| --- | --- | --- |
| `../blink`, ESP-IDF 6.1.0 | 165,247 | 54,364 |
| `blink-arduino`, arduino-esp32 4.0.0 | 292,943 | 78,770 |
| difference | +127,696 | +24,406 |

The core's libraries are prebuilt, with more in them than Blink needs. The bss column is left out: for the Arduino image it also counts address space that uses no memory.
arduino-cli says 371,677 bytes of program (28% of the 1,310,720 of the default partition) and 28,284 bytes of global variables (8%).
