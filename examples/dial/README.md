# Dial

A dimmed lamp that shines as its **settings** say, and a button that gives the claim up. It shows how a product gets settings: write a message `Settings` in the proto, the
defaults in `firmware.yaml`, and `device_service: true`. A host then lists, reads, writes and resets them with the setting commands of `tpp.firmware.v1.Device`, by field number.

- The range of a setting is its `buf.validate` rule. The device checks it: a value outside is refused and nothing is written.
- `setting_write` answers OK when the value is in the flash. The device then calls `settings_changed()` of `app/app.hpp`.
- The same device with the owner's code in C, under the same test, is [`../dial-c`](../dial-c).
- `settings_allowed(next)` of `app/app.hpp` refuses what no single range can say: here a brightness and a correction that together leave 0 to 1000. It must allow the defaults: a reset
  always works. The two depend on each other, so a host writes them in an order in which each step is allowed.
- A host has 16 writes at once and then one a minute, so that it cannot wear the flash out. A restart gives none back.
- Holding the button is a factory reset: the settings, `pairing_code` included, are erased before the owner is. A claim erases them too, so a new owner never gets old values.
- `pairing_code` has `INPUT_ONLY`: it is a secret, and the device never sends it back.
- Setting 19000 is the library's own: how long the button must be held to give the claim up, in milliseconds.

> **Status: draft.** Tested on a computer, on the simulated chip over Link's memory wire. The ESP32-S3 image compiles and links. **Nothing here has run on a board.**

The project has the layout of [`fw new`](../../docs/new-project.md): `config/` says USB or Bluetooth, encryption, the name and the console, and the build files are generated.

```sh
fw test            # builds into build/host and runs the tests
fw build           # the firmware for the ESP32-S3, with ESP-IDF
```
