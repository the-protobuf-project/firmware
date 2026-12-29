# Blink in C

The project [`../blink`](../blink) again, with the owner's code in plain C (C11). One line of `firmware.yaml` makes the difference: `language: c`.
The generator then writes `gen/firmware/blink.app.h`, and the owner writes [`app/app.c`](app/app.c): one function for each method, and one table.

```c
const blink_handlers blink_app_handlers = {.get_led = get_led, .switch_led = switch_led};
```

A method left out of the table is answered "not implemented". A function returns 0, or a status of `tpp/link/codes.h` (`TPP_LINK_STATUS_...`). `started`, `link_up` and
`link_lost` are optional entries. `app->parts` has the wired parts and `app->runner` the alarms and posted records; the functions are in `tpp/firmware/app.h`.

**It ran on a board**, an ESP32-S3 with its LED on GPIO 48, over USB, on 28 December 2026: it answered get, on and off. That was a copy with `pin: 48` and `transports: [usb]`, built before the changes of that evening.
The project as it is here compiles and links for the ESP32-S3, and its tests ran on a computer.

## How it works

The runner, the parts and the link are the C++ library, as for `../blink`. The generated `gen/firmware/app.hpp` passes each call to the C table, so **the build needs a
C++20 compiler**, but the owner's file and the headers it includes are C11. Every part has a C interface: LEDs (`kind: gpio` and `ws2812`),
buttons, analog sensors and dimmers; [`../parts-c`](../parts-c) shows the last three.
When a project changes `language:`, run `fw generate`: it replaces the whole `gen/`. An old `gen/firmware/app.hpp` would hide the owner's `app/app.hpp`.

## Build and test

```sh
cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb> -DTPP_WIRING=firmware.test-pin.yaml [-DTPP_SANITIZE=ON]
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure
```

`blink_c_test` and `blink_c_e2e` are the test sources of `../blink`, unchanged, on the C app; `blink_c_small_test` tests a table with a method left out;
`blink_c_claim_test` is the claim test of `../blink` on `app/app.c`, with the files of the plugin's test case `claim-c`.
The pin, the ESP-IDF build and `blink_ctl` are as in [`../blink/README.md`](../blink/README.md).

## Size

ESP-IDF 6.1, ESP32-S3, `-Os`, test pin, the whole image as the size tool prints it (compiled on 27 December 2026, not run):

| Project | text | data | bss |
| --- | --- | --- | --- |
| `../blink` (C++) | 163,499 | 54,364 | 367,089 |
| `blink-c` (C) | 163,907 | 54,380 | 367,137 |
| difference | +408 | +16 | +48 |
