# firmware

**What runs on the device: board, framework, parts and your application, on top of Link and Buffers.**

> **Status: draft.** Five examples have run on one ESP32-S3: [`build-light`](examples/build-light/README.md#what-ran-on-a-board),
> [`parts`](examples/parts), `parts-c`, and copies of [`blink`](examples/blink) and `blink-c` over USB. The rest works on a computer only. The app of
> `examples/blink` answers calls from a terminal and from a gRPC client, over a serial line and over
> UDP, on the simulated chip. Its image for the ESP32-S3 compiles and links. Set the LED pin of your
> board first: the build refuses `pin: unknown`.

<p align="center">
  <img src="docs/assets/hero.svg" alt="blink.proto and firmware.yaml go through the generators into generated code; with your app and the device library it becomes one image for the ESP32-S3, and Link over a USB cable joins it to blink_ctl on the computer." width="900">
</p>

Your proto and wiring file are generated into code, which is built with your app and the device library into one image that a computer reaches over Link.

Firmware is the third embedded layer. It uses the two below it, and neither knows about it.

| Layer | Job |
| --- | --- |
| Buffers | What the bytes of a message are |
| [Link](https://github.com/the-protobuf-project/link) | How those bytes get there and back |
| **Firmware** | What runs on the device |

## What you will write

A project is a proto, a `firmware.yaml` that says what is wired to which pin, and one
struct with a function for each method. This is all the C++ for an LED that you switch
from a computer:

```cpp
struct App : blink::v1::BlinkApp<App> {
  tpp::link::Rpc GetLed(const blink::v1::GetLedRequest&, blink::v1::Led& led) {
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }

  tpp::link::Rpc SwitchLed(const blink::v1::SwitchLedRequest& request, blink::v1::Led& led) {
    parts.led.set(request.on);
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }
};
```

## Start a project

```sh
fw new lamp && cd lamp
fw test        # on this computer
pio run        # the firmware, with PlatformIO; or: fw build
```

You own the app, the proto, `firmware.yaml` and the small files in `config/`, which say whether the device uses USB, Bluetooth or a choice between them, and whether the link is encrypted. Everything
else is generated, `platformio.ini` too. [A new project](docs/new-project.md) has the details.

## Where to start

Read [One LED, from a proto to a backend](docs/led-story.md) first: it follows one gRPC call through the
gateway, Link and the firmware to the LED, and says where Buffers fits.

<p align="center">
  <img src="docs/assets/led-backend.svg" alt="A backend calls blink_gateway with gRPC; the gateway makes the same call to the ESP32-S3 over Link, by serial or UDP, and the answer comes back the same way." width="900">
</p>

A backend calls the LED with gRPC, and the gateway makes the same call to the device over Link.

1. [`examples/blink/app/app.hpp`](examples/blink/app/app.hpp): the application above, in the real project.
2. [`examples/blink`](examples/blink): its proto, its `firmware.yaml`, its tests and its commands ([README](examples/blink/README.md)).
   [`examples/blink-c`](examples/blink-c) is the same project with the app in plain C,
   [`examples/blink-arduino`](examples/blink-arduino) the same app built with Arduino, and
   [`examples/parts-c`](examples/parts-c) a button, an analog sensor and a dimmer in C;
   [`examples/dial-c`](examples/dial-c) reads settings in C.
   [`examples/kinds`](examples/kinds) tests the generated command-line client.
   [`examples/build-light`](examples/build-light) shows on the board's RGB LED how a software build is going ([README](examples/build-light/README.md)).
   [`examples/ota`](examples/ota) replaces its own program over Link: signed, on trial, and back by itself when it is broken. Tested on a computer, not yet on a board ([README](examples/ota/README.md)).
3. [`docs/design.md`](docs/design.md): every decision in one table, with links to the details.
4. [`docs/design/parking.md`](docs/design/parking.md): a battery parking sensor, all the way through.

## What is here

| Path | What it is | Stays? |
| --- | --- | --- |
| [`docs/`](docs) | The design. [`docs/design.md`](docs/design.md) is the index. | Yes |
| [`proto/`](proto) | The standard device service: information, commands, pins, settings, health and log. | Yes |
| [`examples/`](examples) | What a user's project contains. `blink` is complete: app, `firmware.yaml`, proto, `gen/`, a computer build with tests, `blink_ctl` (the program for the computer) with an end-to-end test over pseudo-terminals, `gateway/` (gRPC to Link, for a backend) and an ESP-IDF entry (Link on UART0, console on USB Serial/JTAG). `dial` shows a product's settings. `parking` is protos and `firmware.yaml` only. | Yes |
| [`plugin/`](plugin) | `protoc-gen-firmware`, in Rust, on kiln's plugin template: reads `firmware.yaml`, checks the wiring, writes the wiring table, the application base and the entries. One service per proto. | Yes |
| [`tool/`](tool) | The command `fw`, in Rust: new (with the template of a project in `tool/template/`), generate, check, build, test, flash (with a dry run) and watch. `flash` has only met fake vendor programs. | Yes |
| [`design/`](design) | Sketches that run on a computer. About half of the files are generated. | No, thrown away after the build starts |
| [`LINK-NEEDS.md`](LINK-NEEDS.md) | What firmware needs from Link. | Until Link has it |

## Where the real code will go

The shared code that runs is not kept here. It goes in the runtime repositories, as Link's does.

<p align="center">
  <img src="docs/assets/repositories.svg" alt="Which repository holds what. The firmware repository holds docs, the standard protos, the plugin protoc-gen-firmware, the tool fw, the template, examples, vectors and compat.yaml. The firmware tool and plugin write gen/ in your project. Your project compiles runtime-cpp at the commit of compat.yaml. runtime-cpp holds link and firmware: firmware uses link, and link never includes firmware." width="900">
</p>

The firmware repository, the runtime-cpp checkout and your project are three separate places.

| Code | Repository | Exists today? |
| --- | --- | --- |
| Device library: runner, parts, hardware functions, boards | `runtime-cpp`, folder `firmware/` | On the branch `feat/firmware`. 99 tests ran on a computer |
| Clients for the other end | `runtime-kotlin`, `runtime-go`, `runtime-rs`, folder `firmware/` | No |
| Generator and command-line tool `fw` | here: `plugin/`, `tool/` | Yes, in part (see the table above) |
| Project template | here: `tool/template/` | Yes, for the ESP32-S3 |
| Your application and the code generated for it | your own project | |

[Folders, build and flash](docs/design/folders-build-flash.md) and
[What is generated](docs/design/generated.md) have the details.

## Run the sketches on a computer

You need CMake, a C++20 compiler, a checkout of
[runtime-cpp](https://github.com/the-protobuf-project/runtime-cpp) (tested at `ae96e81`) and
one of [nanopb](https://github.com/nanopb/nanopb) (tested at 0.4.9.3).

```sh
cmake -S design/blink -B /tmp/fw-blink -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb>
cmake --build /tmp/fw-blink
ctest --test-dir /tmp/fw-blink --output-on-failure
```

The real project, `examples/blink`, has its own commands: see [`examples/blink/README.md`](examples/blink/README.md).

`design/parking` and `design/prefix` build the same way, and `ctest` runs one test program for each sketch. `parking` reuses `fw/` and `hw/` of `design/blink`, so keep that folder beside it. An editor shows missing includes until
CMake has been run, because the include paths come from the two checkouts.
