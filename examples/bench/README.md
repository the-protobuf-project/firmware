# Bench

A device with **no service of its own**. It answers the standard device service, `tpp.firmware.v1.Device`, so a program on a computer can ask what the device is, read its
health and its log, use the free pins of the board, and restart it. The project is two files: `firmware.yaml` and an empty `app/app.hpp`. There is no proto, no `link.yaml` and no `link.lock`.

> **Status: draft.** Tested on a computer, on the simulated chip over Link's memory wire. The ESP32-S3 image compiles and links. **Nothing here has run on a board.**

The one line that turns the service on, in any project:

```yaml
device_service: true
```

It is off by default. `pins: open` is a second, separate line: without it every pin command is refused. It is for development, and a release build refuses it.

## What it answers

| Command | Answer |
| --- | --- |
| `describe`, `supported`, `health`, `log_read` | The device, what it can do, its counters, its last 24 log lines (three at a time) |
| `pin_setup`, `pin_write`, `pin_read`, `pin_watch` | A free pin. The pins of the board (flash, USB, Link, console, boot pins) and the pin of a part (here pin 2, the LED) are refused with PERMISSION_DENIED |
| `log_level`, `restart`, `batch` | `restart` answers first and restarts at least 100 ms later. A batch runs one to four steps, all of them |
| `analog_read`, `pwm_write` | A free pin with an ADC or a PWM, set up first (`PIN_MODE_ANALOG_INPUT`, `PIN_MODE_PWM_OUTPUT` with `pwm_hz` 10 to 40000, 0 for 1000). At most four PWM pins; a fifth is RESOURCE_EXHAUSTED and stays as it was |
| the settings | UNIMPLEMENTED, "not supported here": Bench has no message `Settings`. `examples/dial` has one |
| Anything newer than this firmware | The reply `unknown` |

It publishes `started`, `pin_changed` and `fault`. Over a radio transport only the reading commands work, unless `firmware.yaml` says `dev_open_radio: true`.

## Build and test on a computer

```sh
cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp checkout> -DTPP_NANOPB_DIR=<nanopb 0.4 folder>
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure      # add -DTPP_SANITIZE=ON for the sanitizers
```

`BUILD/bench_device SERIAL_DEVICE` runs the device on the simulated chip over a tty. After a change of `firmware.yaml` run `fw generate --project .`.
For the board, `fw build --project .` makes the ESP-IDF image; the pin of the LED is a test pin, so set yours first. `TPP_FW_VERSION` (a compiler define, default "dev") is the version that `describe` tells.

## The tests

`test/` has a real host on the other end of the wire: every command (`read_test`, `pin_test`, `analog_test`, `batch_test`, and `settings_test` with a table of settings that the test adds), what is refused (`refuse_test`: pins, the radio rule, unknown and broken
commands), the events (`event_test`, and `drop_test` for a full queue), a lost link, a restart, a crash that leaves a pin driven and Safe (`life_test`), the claim (`claim_test`,
`claim_safe_test`), settings with a power loss while saving and a full or damaged store (`settings_life_test`), how often they may be written and what the application refuses (`settings_limit_test`), an owner record that is read late or that a newer firmware wrote (`owner_state_test`), and the largest request (`size_test`).
