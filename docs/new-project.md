# A new project

`fw new` writes a project that builds at once. You write what the device does; the rest is generated. It is a PlatformIO project, and `fw build` makes the same firmware
with ESP-IDF alone.

## Make it

```sh
fw new lamp                   # --language c for an app in plain C; --board esp32s3 is the only board today
cd lamp
fw test                       # the app and its tests on this computer, no board
pio run                       # the firmware, with PlatformIO
fw build                      # the same firmware, with ESP-IDF itself
```

`fw` finds its tools by variables ([the table](../tool/README.md#finding-the-tools)). Set `TPP_RUNTIME` to your runtime-cpp folder: `fw test` and `fw build` need it, and `fw new`
then writes `config/local.ini`, so that PlatformIO uses that folder too. `pio run` needs PlatformIO with `espressif32 @ 7.1.0`; the first run downloads the platform when it is missing.

**Look at the pin of the LED in `firmware.yaml` before you flash.** 48 is right for many ESP32-S3 boards, not for all.

## What is yours, and what is not

| You write it, `fw` never touches it again | `fw generate` writes it, you do not edit it |
| --- | --- |
| `app/app.hpp` (or `app/app.c`): what the device does | `platformio.ini`, `CMakeLists.txt`, `src/CMakeLists.txt` |
| `proto/lamp/v1/lamp.proto`: what can be asked of it | `host/CMakeLists.txt`: the build for this computer |
| `firmware.yaml`: board, framework, parts and pins | `gen/`: messages, tables, the entries, nanopb, the settings of ESP-IDF |
| `config/*.ini`: how Link reaches it, name, build options | `link.lock` (with `--update-lock`) |
| `test/`, `link.yaml`, `README.md`, `.gitignore` | |

`fw generate --check` fails when a generated file is old or was edited. When a file is in the way that `fw` did not write (a `CMakeLists.txt` of yours, say), `fw generate` stops
and writes nothing. Commit both columns.

| After an edit of | run |
| --- | --- |
| `app/`, `test/` or `config/` | the build |
| `firmware.yaml` | `fw generate`, then the build |
| the proto, with a new method | `fw generate --update-lock`, then the build |

## config/

One small file for each topic. Every key must be there, and each fact is in one place: a key of `config/` in `firmware.yaml` (`transports:`, `main_stack:`) is an error.

| Key | Values |
| --- | --- |
| `usb.ini` `port` | `usb` (the USB socket of the chip) or `uart0` (GPIO 43 and 44) |
| `bluetooth.ini` `enabled` | `no`, `yes` or `switchable` |
| `bluetooth.ini` `start_with` | `usb` or `bluetooth`: what a switchable device uses until the app has chosen |
| `device.ini` `name` | what phones see: 1 to 29 letters, digits, spaces, `_`, `-`, `.` |
| `device.ini` `version` | the version of your firmware, 1 to 16 of the same characters |
| `device.ini` `console` | `uart0`, `usb` or `none`; never the port that Link uses |
| `device.ini` `main_stack` | 4096 to 65536 bytes |
| `device.ini` `optimize` | `size`, `speed` or `debug` |
| `device.ini` `flash` | `4MB`, `8MB` or `16MB` |

A wrong value has a file and a line:

```console
$ fw check
config/bluetooth.ini:9: [bluetooth] enabled must be one of no, yes, switchable, not `maybe`.
```

`pio run` reads the same files and stops for the same mistakes, but it names the key and not the line.
`config/local.ini` is for this computer only, and git ignores it. It has only sections `[env:...]` of PlatformIO.

## USB, Bluetooth, or both

The size of the firmware (`firmware.bin` of `pio run`) for the project as `fw new` writes it, as measured; the path of the project can move it by a few bytes:

| `enabled` | Link runs over | Bytes |
| --- | --- | --- |
| `no` | the wire; no Bluetooth code is in the firmware | 245,888 |
| `yes` | Bluetooth | 472,816 |
| `switchable` | one of the two; both are in the firmware | 514,944 |

A switchable device keeps its choice in flash and reads it at the start. Your app changes it:

```cpp
use_bluetooth(true);   // from the next start on. In C: tpp_fw_use_bluetooth(true)
```

It gives an error in a firmware that does not have both. You cannot lock yourself out: when the chosen one cannot start, the device uses the other one, and after
repeated crashes at the start it takes the wire first. One gap is left: a radio that starts well and that no phone can reach counts as started. So keep a way to
call `use_bluetooth(false)` that needs no link, a button for example.

The Bluetooth connection is **not encrypted**, and nobody is asked who they are. `config/encryption.ini` is the name kept for that topic; it does not exist yet.

## Flash it

`fw flash` builds, looks at the board, saves its flash, asks and only then writes ([the steps](../tool/README.md#fw-flash)). `pio run -t upload` writes without all that.

## Arduino

`fw new lamp --framework arduino` makes a project **without PlatformIO**: PlatformIO's own Arduino is 2.0.17, and its compiler is too old for the C++20 of the library. `fw build`
builds it with arduino-cli and Espressif's core 4.0.0. It has no `config/`, no Bluetooth and no `fw test`; Link runs on UART0.

## What was run

Everything in the first block, in C++ and in C, and with the three values of `enabled`, with the network blocked and runtime-cpp from a folder. The Arduino project was built with `fw build`.
PlatformIO also took runtime-cpp from a git repository on the same computer; it has **not** yet taken it from GitHub, where the parts that these projects need must be merged first.
The choice between USB and Bluetooth is tested on the simulated chip. **No image of a new project has run on a board yet.**

## An older project

A project without `config/` works as before: its `firmware.yaml` has `transports:`, and its CMake files are its own.
