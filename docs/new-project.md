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
| `firmware.yaml`: board, framework, parts and pins | `gen/`: messages, tables, the entries, the command-line client, nanopb, the settings of ESP-IDF |
| `config/*.ini`: how Link reaches it, name, build options | `link.lock` (with `--update-lock`) |
| `test/`, `link.yaml`, `README.md`, `.gitignore` | |

`fw generate --check` fails when a generated file is old or was edited. When a file is in the way that `fw` did not write (a `CMakeLists.txt` of yours, say), `fw generate` stops
and writes nothing. Commit both columns.

| After an edit of | run |
| --- | --- |
| `app/`, `test/` or `config/` | the build |
| `firmware.yaml` | `fw generate`, then the build |
| the proto, with a new method | `fw generate --update-lock`, then the build |

Each `test/*.cpp` is compiled into one test program. For more, such as a script that runs the device and its client, write `test/more.cmake`: `host/CMakeLists.txt` takes it in
([an example](../examples/build-light/test/more.cmake)).

## Call it from the command line

`fw test` also builds `build/host/lamp_ctl`, a program made from your proto: one command for each method and one flag for each field. Nobody writes it.

```sh
build/host/lamp_ctl help                          # the commands; help switch-led has the fields
build/host/lamp_ctl PORT switch-led --on          # {"name":"led","on":true}
build/host/lamp_ctl --stay 10 PORT switch-led --on
```

PORT is the serial port of the board, or that of `build/host/lamp_device`, the same app on this computer. **It speaks over the wire only,** not over Bluetooth. With
`encryption.ini` on it needs the key: `lamp_ctl --key-file link-key.local --key-id 1 PORT switch-led --on`. [Its rules](https://github.com/the-protobuf-project/runtime-cpp/blob/main/firmware/README.md) are with the library.

## A gateway for a backend

Write `gateway: true` in `firmware.yaml` (or make the project with `fw new lamp --gateway`). Then a backend calls the device with gRPC, with the service of your proto, and you write nothing for it:

```sh
fw generate
fw build --gateway                                # needs cargo. The first time it downloads crates and takes minutes
build/gateway/debug/lamp_gateway 50051 PORT       # stays, also when the board is unplugged and plugged in again
grpcurl -plaintext -d '{"name":"led","on":true}' 127.0.0.1:50051 lamp.v1.Lamp/SwitchLed
```

- **It is for one computer.** It listens on 127.0.0.1, and every program on that computer can call it. With another address and no certificate it does not start. There is no sign-in.
- A call that got no answer is not sent again: the backend gets `UNAVAILABLE` or `DEADLINE_EXCEEDED` and decides. A status of the device arrives unchanged.
- It reaches the device over the cable only, not over Bluetooth. A device with encryption is refused with a sentence that says so. It carries streams, but the device side that `fw` generates does
  not serve them yet (`examples/kinds` has one by hand).
- It was tested on a computer with the device program of `examples/build-light`, not with a board.

## What comes back after a power cut

Write a message `Remembered` in the proto. Each field is one value that the device keeps in its flash:

```proto
// What the device remembers when its power is cut.
message Remembered {
  // How bright the lamp was, in percent.
  int32 brightness = 1;
}
```

After `fw generate` the app has it, loaded before `started()`:

```cpp
std::int32_t percent = 50;            // what holds when nothing is remembered
remembered.brightness.get(percent);   // false, and percent as it was, when there is none
remembered.brightness.keep(80);       // from now on. In C: lamp_remembered_brightness_keep(app, &percent)
remembered.brightness.forget();
```

The flash is written once the value stood still for 2 seconds, and at most once in 10 seconds, so call `keep` as often as you like; a power cut in the first seconds can lose the last change.
At most 4 fields: put values that belong together in one message. After an update that changes a field's type or rules its old value is ignored. With the line
`claim:` in `firmware.yaml` the values belong to the owner: a factory reset and a new claim erase them. Without it only `forget()` does. [All the rules](../plugin/README.md).

## config/

One small file for each topic. Every key must be there, and each fact is in one place: a key of `config/` in `firmware.yaml` (`transports:`, `main_stack:`, `encryption:`) is an error. Only
`encryption.ini` may be missing, in a project that is older than it: that means `enabled = no`.

| Key | Values |
| --- | --- |
| `usb.ini` `port` | `usb` (the USB socket of the chip) or `uart0` (GPIO 43 and 44) |
| `bluetooth.ini` `enabled` | `no`, `yes` or `switchable` |
| `encryption.ini` `enabled` | `no` or `yes` |
| `encryption.ini` `key_id` | 0 to 255: the number of the key, the same on the phone or computer |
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
| `no` | the wire; no Bluetooth code is in the firmware | 246,416 |
| `yes` | Bluetooth | 473,328 |
| `switchable` | one of the two; both are in the firmware | 515,536 |

A switchable device keeps its choice in flash and reads it at the start. Your app changes it:

```cpp
use_bluetooth(true);   // from the next start on. In C: tpp_fw_use_bluetooth(true)
```

It gives an error in a firmware that does not have both. When the chosen one cannot start, the device uses the other one, and after
repeated crashes at the start it takes the wire first.

> **Give the device a second way back.** A radio that starts and that no phone can reach counts as started, so the device stays on it. Call `use_bluetooth(false)` from
> something that needs no link: a button that is held for some seconds, for example. Nothing generated does this for you.

## Encryption

Off at first: whoever reaches the port, or is in range of the radio, can use the device and listen. To turn it on:

```sh
fw key new                    # writes link-key.local: one key, for this one device. git ignores it
# config/encryption.ini: enabled = yes
fw build                      # or pio run. Without the key both stop and name the command
```

Then only a phone or a computer with the same key and the same `key_id` can open a session, over the wire and over Bluetooth. `fw test` works with both values: the host of
your tests takes the key too. The protection is Link's own; Bluetooth's pairing is not used.

- **Whoever can read the flash can read the key.** So can whoever has the firmware file, the folders `build/` and `.pio/`, or a copy of the flash in `build/backup/`.
- **Nobody independent has reviewed** the design. It ran on a board over USB, in `examples/build-light`; it has never run over Bluetooth or against a phone.
- **One key for one device.** With the same key in two devices, one opened device opens both.
- Back to `no`: the next `fw build` or `fw test` removes every build folder that held the key. `pio run` empties only its own. Saved copies of the flash and `link-key.local` stay.
- **PlatformIO does not see that the key is another one.** `fw key new` removes the old builds by itself. When you put a key file there, or take it away, by hand, delete `.pio/build` too.

The size of the same firmware with encryption: 345,184 bytes over the wire, 571,136 over Bluetooth and 604,752 with both. With `no`, none of it is in the firmware.

## Flash it

`fw flash` builds, looks at the board, saves its flash, asks and only then writes ([the steps](../tool/README.md#fw-flash)).

**`pio run -t upload` does none of that.** It does not check the chip, the size of its flash or its security settings, it saves no copy, and it does not ask. What was on the board is gone.

## Arduino

`fw new lamp --framework arduino` makes a project **without PlatformIO**: PlatformIO's own Arduino is 2.0.17, and its compiler is too old for the C++20 of the library. `fw build`
builds it with arduino-cli and Espressif's core 4.0.0. It has no `config/`, no Bluetooth, no encryption and no `fw test`; Link runs on UART0, or on the chip's USB port with `transports: [usb]`.

## What was run

Everything in the first block, in C++ and in C, and with the three values of `enabled`, with the network blocked and runtime-cpp from a folder. The Arduino project was built with `fw build`.
PlatformIO also took runtime-cpp from a git repository on the same computer; it has **not** yet taken it from GitHub, where the parts that these projects need must be merged first.
Encryption was built with both values, over the wire, over Bluetooth and with both, and switched from yes to no and back; `fw test` ran with it on. The choice between USB and Bluetooth is tested on the simulated chip. **No image of a new project has run on a board yet**, and neither have `switchable` and the values of `Remembered`.
What did run on a board, from the examples: [build-light](../examples/build-light/README.md#what-ran-on-a-board) and [parts](../examples/parts/README.md).

## An older project

A project without `config/` works as before: its `firmware.yaml` has `transports:`, and its CMake files are its own.
