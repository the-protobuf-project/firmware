# @NAME@

Firmware for the ESP32-S3 with Arduino, made with `fw new --framework arduino`. You write what the device does; the rest is generated.

| Your file | What it says |
| --- | --- |
| `@APPFILE@` | what the device does: one function for each method |
| `proto/@NAME@/v1/@NAME@.proto` | what a computer can ask of it |
| `firmware.yaml` | what is wired to which pin. **Check the pin of the LED on your board** |
| `link.yaml` | rules of the connection; leave it as it is at first |

Everything in `gen/` is generated, the sketch `@NAME@.ino` too. Commit it, and `link.lock`.

```sh
fw generate                   # after an edit of firmware.yaml or the proto (--update-lock after a new method)
fw build                      # with arduino-cli and the board package esp32 by Espressif, 4.0.0
fw flash --dry-run            # shows every step; without --dry-run it asks before it writes
```

**There is no PlatformIO here.** PlatformIO's own Arduino is 2.0.17, whose compiler is too old for the C++20 of the library. Link runs on UART0 (GPIO 43 and 44); Bluetooth, the
folder `config/` and `fw test` are for projects with ESP-IDF: `fw new NAME`.
