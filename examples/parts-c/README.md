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

**Nothing has run on a board.** The tests ran on a computer.

```sh
cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb> [-DTPP_SANITIZE=ON]
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure
```

`gadget_c_test` is the test source of `../parts`, unchanged, on the C app; `gadget_c_small_test` tests a table with a method and an event left out.
