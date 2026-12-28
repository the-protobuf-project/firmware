# Dial in C

The project [`../dial`](../dial) again, a lamp that shines as its settings say, with the owner's code in plain C (C11): `language: c` in `firmware.yaml`, and
[`app/app.c`](app/app.c). Each field of the message `Settings` is a member of `app->settings`:

| Field | Handle | Read with |
| --- | --- | --- |
| `int32`, `int64`, enum | `tpp_fw_number_setting` | `tpp_fw_number_setting_get` |
| `bool` | `tpp_fw_flag_setting` | `tpp_fw_flag_setting_get` |
| `bytes` | `tpp_fw_bytes_setting` | `tpp_fw_bytes_setting_get` |

- The optional entry `settings_changed` of the table runs after a change, when the new value is in the store.
- With `claim:`, `app->claim_hold` is the hold time of the button.
- **`settings_allowed` is for C++ only.** A C application cannot refuse a value that is inside its range.

**Nothing here has run on a board.** `dial_c_test` is the test source of `../dial`, unchanged, on the C app; `test/more.cmake` adds it to the generated build. The ESP32-S3 image compiles and links.

The project has the layout of [`fw new`](../../docs/new-project.md): `config/` says USB or Bluetooth, encryption, the name and the console, and the build files are generated.

```sh
fw test            # builds into build/host and runs the tests
fw build           # the firmware for the ESP32-S3, with ESP-IDF
```
