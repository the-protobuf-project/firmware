# firmware

**What runs on the device: board, framework, parts and your application, on top of Link and Buffers.**

> **Status: design stage. There is no firmware to flash yet.** This repository holds
> the design, the protos and small sketches that prove the design on a computer.
> Nothing here has run on a board. The build starts when the design is agreed.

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

## Where to start

1. [`design/blink/app/app.hpp`](design/blink/app/app.hpp): the application above, as it is in the sketch.
2. [`examples/blink`](examples/blink): its proto and its `firmware.yaml`.
3. [`docs/design.md`](docs/design.md): every decision in one table, with links to the details.
4. [`docs/design/parking.md`](docs/design/parking.md): a battery parking sensor, all the way through.

## What is here

| Path | What it is | Stays? |
| --- | --- | --- |
| [`docs/`](docs) | The design. [`docs/design.md`](docs/design.md) is the index. | Yes |
| [`proto/`](proto) | The standard device service: information, commands, pins, settings, health and log. | Yes |
| [`examples/`](examples) | What a user's project contains. Today: protos and `firmware.yaml` only. | Yes |
| [`design/`](design) | Sketches that run on a computer. About half of the files are generated. | No, thrown away after the build starts |
| [`LINK-NEEDS.md`](LINK-NEEDS.md) | What firmware needs from Link. | Until Link has it |

## Where the real code will go

The shared code that runs is not kept here. It goes in the runtime repositories, as Link's does.

| Code | Repository | Exists today? |
| --- | --- | --- |
| Device library: runner, parts, hardware functions, boards | `runtime-cpp`, folder `firmware/` | No |
| Clients for the other end | `runtime-kotlin`, `runtime-go`, `runtime-rs`, folder `firmware/` | No |
| Generator, command-line tool `fw`, project template | here: `plugin/`, `tool/`, `template/` | No |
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

`design/parking` and `design/prefix` build the same way, and `ctest` runs one test program for each sketch. `parking` reuses `fw/` and `hw/` of `design/blink`, so keep that folder beside it. An editor shows missing includes until
CMake has been run, because the include paths come from the two checkouts.
