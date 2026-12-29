# Gadget in C

The project [`../parts`](../parts) again, a button, an analog sensor and a dimmed output, with the owner's code in plain C (C11). One line of `firmware.yaml` makes the
difference: `language: c`. The owner writes [`app/app.c`](app/app.c): one function for each method, one for each event it wants, and one table.

```c
const gadget_handlers gadget_app_handlers = {
    .get_gadget_state = get_gadget_state,
    .adjust_dimmer = adjust_dimmer,
    .started = started,
    .button_pressed = button_pressed,
    .button_released = button_released,
};
```

Each part of `firmware.yaml` is a member of `app->parts`; the functions are in `tpp/firmware/app.h`:

| `part:` | Handle | Functions |
| --- | --- | --- |
| `button` | `tpp_fw_button` | `_is_pressed`, `_status`; events `NAME_pressed` and `NAME_released` in the table, both optional |
| `analog` | `tpp_fw_analog` | `_read` (millivolts), `_last_mv`, `_is_valid`, `_status` |
| `dimmer` | `tpp_fw_dimmer` | `_set` (0 to `TPP_FW_DIMMER_FULL`, 1000), `_value`, `_safe_value`, `_status` |
| `led` | `tpp_fw_led` | see [`../blink-c`](../blink-c) |

The build needs a C++20 compiler, as for `../blink-c`: the runner, the parts and the link are the C++ library. The owner's file and the headers it includes are C11.

**It ran on a board**, an ESP32-S3 over USB, on 28 December 2026, before the project got its `config/`: 17 of 17 checks passed, the same as for `../parts`. The build of today is compiled, and its tests ran on a computer.

The project has the layout of [`fw new`](../../docs/new-project.md): `config/` says USB or Bluetooth, encryption, the name and the console, and the build files are generated.

```sh
fw test            # builds into build/host and runs the tests
fw build           # the firmware for the ESP32-S3, with ESP-IDF
```

`gadget_c_test` is the test source of `../parts`, unchanged, on the C app; `gadget_c_small_test` (`test/small/`) tests a table with a method and an event left out. `test/more.cmake` adds both to the generated build.
