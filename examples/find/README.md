# find: how phones find the board

Blink's `firmware.yaml` with a `find:` block. The generator writes, into `gen/firmware/`:

| file | for |
|---|---|
| `blink.find.h` | the firmware (C and C++): the advertisement and the scan response bytes, with a compile-time check that each fits in 31 bytes |
| `blink.find.plist` | the iPhone app: keys to paste into Info.plist |
| `blink.find.swift`, `blink.find.kt` | the iPhone and Android apps: the constants to search for. No logic, no dependencies |

`apple: false` leaves out the plist and Swift files; `android: false` leaves out the Kotlin file. A project without a `find:` block gets none of them.

**Fast Pair.** `fast_pair: fast_pair.local` names a file, relative to `firmware.yaml`, with a line `model_id: 0xRRGGBB`. Only that line is read; the private key in the same file is never read, copied or printed. `*.local` is in `.gitignore`. A missing file is an error. It adds 7 bytes to the advertisement.

**Open.** The exact text form of a service id in Info.plist is not confirmed: the file writes it in upper case with dashes. Whether `NSAccessorySetupBluetoothNames` should list the name when the app searches by service id only is not confirmed either. No company identifier is written.

The files are checked by `cargo test` in `plugin/`: one test reads them back and fails when they disagree; `FIND_UPDATE=1 cargo test` rewrites this folder's `gen/`.
