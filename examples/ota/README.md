# An update over the air

A light that gets a new program over [Link](https://github.com/the-protobuf-project/link). Version 1 breathes blue and goes onto the board by cable, once. Version 2 breathes green and is sent: the board
stores it beside the running program, checks it, restarts into it **on trial**, and keeps it only when somebody says so. Version 3 is broken on purpose: it never says that it works, and the board goes back
by itself.

> **A sample.** Nobody independent has reviewed it. **Whoever has the file `update-key.local` can put any program on the board.**

## What ran

| | State |
| --- | --- |
| The whole story on a computer | ran: the real application, the real update service, the real sender and real signatures. The flash, the bootloader and the board are simulated |
| A cut and a resume, a wrong signature, no confirmation, the power cut at each step of the switch | ran, in the same way |
| The images of versions 1, 2 and 3 for the ESP32-S3 | ran on one ESP32-S3 over USB on 2026-12-29: the update from 1 to 2 with a cut and a resume, the return from 3 to 2, and ten refusals: two by the sender, eight by the board, a valid program under the release of another one included |
| The same over Bluetooth | version 2 compiled. Not run, and the debugger on a phone does not take this device yet (see [Bluetooth](#bluetooth)) |

Not tried on a board: a power cut during the update. The tests on a computer do that.

## How it goes

| Step | Who | What happens |
| --- | --- | --- |
| 1 | `ota_release` | describes the image in a release file and signs it |
| 2 | `ota_send` | checks the release and offers its 108 bytes to the board |
| 3 | the board | refuses, or takes the image piece by piece into the slot that does not run |
| 4 | the board | checks the SHA-256 and the signature, and restarts into the new program |
| 5 | the new program | is on trial for 60 seconds. It must say that it works, **and** somebody must say "keep" |
| 6 | the board | keeps it; or, after 60 seconds or any restart, starts the old program again |

The board refuses, and the running program stays, when the signature is wrong or by a key it does not know; when the release is for another product or another revision of the board; when the version is older
than the running one; when the running image is offered again; and when the image is cut short or changed.

A cut during the sending costs nothing: the same command goes on at the last 4096 bytes that the board stored.

## Try it on the computer

The tools are the ones of `fw`, found by the same variables ([the table](../../tool/README.md#finding-the-tools)). Nothing is downloaded. `TPP_IDF_PATH` is ESP-IDF 6.1: the computer uses its Mbed TLS too.

```sh
cmake -S . -B build/host -DTPP_RUNTIME_CPP="$TPP_RUNTIME_CPP" -DTPP_NANOPB_DIR="$TPP_NANOPB_DIR" -DTPP_IDF_PATH="$TPP_IDF_PATH"
cmake --build build/host
ctest --test-dir build/host --output-on-failure     # about 70 seconds: version 3 is left on trial for one of them
```

## Put it on a board

An ESP32-S3 with 8 MB of flash and an RGB LED on GPIO 48 (`firmware.yaml`; then `tools/generate.sh`).

**1. Two key pairs, once.** Git ignores all four files. The private ones can be read by you alone (mode 0600) and are never printed.

```sh
R=build/host/release/ota_release
$R key update-key.local update-key.pub.c        # the board trusts this one; the public half goes into the image
$R key release-key.local release-key.pub        # the sender trusts this one
```

**2. Version 1, by cable.** This replaces the bootloader and the partition table: save the flash first.

```sh
tools/build-image.sh 1 build/v1
(cd build/v1 && esptool --chip esp32s3 --port PORT write-flash $(tr '\n' ' ' < flash_args))
```

**3. Version 2, over Link.**

```sh
tools/build-image.sh 2 build/v2
$R sign --image build/v2/otalight.bin --out v2.release --device-key update-key.local --release-key release-key.local \
   --product otalight-esp32s3 --vendor cfbff0d193755685968c48ce8b15ae17 \
   --sequence 2 --security-version 0 --hw-mask 1 --expires 2027-12-31
S=build/host/sender/ota_send
$S PORT send build/v2/otalight.bin v2.release --trust release-key.pub     # ends with "on trial"
$S PORT keep                                                              # within 60 seconds
$S PORT status
```

`send --keep` keeps the program as soon as it says that it works. `back` returns to the old one during the trial, `cancel` gives up before the restart, `history` lists what the board remembers.

**4. Version 3** the same way, with `--sequence 3`. `send --keep` ends with "rolled back" after a minute.

What has no default in `sign` is a decision: `--security-version` (the board never again takes a release below the highest that was kept), `--hw-mask` (bit n is revision n of the board; this one is
revision 0), `--expires` (a day, or `never`), `--sequence` (higher than every release before) and `--vendor` (here the UUID of example.com).

## The release file

It is a protobuf message with two parts, each with its own signature (ECDSA P-256 with SHA-256, by Mbed TLS):

| Part | Who checks it | What it is |
| --- | --- | --- |
| the envelope | the sender | the manifest with the fields of [RFC 9124](https://www.rfc-editor.org/rfc/rfc9124.html), section 3, as protobuf |
| the device's part | the board | the 108 bytes of the updates library, made from the manifest |

The sender checks the envelope first, then makes the 108 bytes again from the manifest and refuses any difference. It refuses a manifest that has expired, and one with anything that the board cannot do:
encryption, compression, differences to another image, dependencies, more than one image. A field that it does not know is refused too.

The message that holds the two parts, `otalocal.v1.LocalRelease`, is **local to this sample**. The IETF's own format for such manifests is CBOR and still a draft; this is not that format, and a tool for
one does not read the other.

## What it does not protect against

- **A stolen key stays valid.** The board trusts one key and has no list of bad ones. Only an update whose image holds another key ends it, and the thief can sign one as well.
- **The board does not know the date.** It has no clock, so `--expires` is checked by the sender alone. Another sender can offer an old release that is still newer than the running program.
- **The board does not see the release number.** It compares versions, and the security version. The sender keeps no list of the numbers it has seen.
- **One signer.** Nobody else has to agree to a release.
- **Without encryption on the link anybody who reaches it can say "keep", "back" or "cancel".** They cannot install a program that is not signed.
- **Whoever holds the board can write any program by cable.** There is no secure boot and no flash encryption.
- The image in the release is not secret, and bytes that an older program left behind the image in the slot are not checked.

**No eFuse is burned.** Secure boot, flash encryption and anti-rollback are for ever, and this sample never turns them on: `esp-idf/check_settings.sh` stops a build that has one of them. The return to the
old program is a setting of the bootloader that only writes to the flash.

## Bluetooth

`tools/build-image.sh 2 build/v2-bluetooth OTA_BLUETOOTH=ON` makes an image whose one link is Bluetooth. It has only been compiled. The debugger on a phone sends releases, but it refuses a device whose link
has more than the update service, as this one has. Until that is changed use the USB cable. For the app there is
`ota_release phone v2.release release-key.pub v2.phone`: the device's part alone, after the checks of the sender. Without encryption anybody in range can connect.

## Files

| Path | What it is |
| --- | --- |
| `app/` | the light: its three programs, the question "does it work?", and the order in which everything starts |
| `proto/`, `firmware.yaml`, `link.yaml` | the light's own service `GetLight`, the pin, and Link's rules for both services |
| `update/` | the service `tpp.updates.v1.Updates` beside a generated application, on one link |
| `crypto/` | SHA-256 and the signature check, by calls to PSA Crypto; the same file on the board and on the computer |
| `release/` | the release file, the key pairs and `ota_release` |
| `sender/` | `ota_send` |
| `esp-idf/` | the board: the entry, the partition table, the settings and their check |
| `test/` | the simulated board and the tests |
| `gen/`, `release/gen/`, `link.lock` | generated by `tools/generate.sh` and `release/generate.sh`: not edited |

**What you can take with you.** `update/`, `crypto/`, `release/` and `sender/` know nothing of the light. A product needs more: a place for its releases, a service that hands them out, groups of devices, a
rollout in steps, a safe place for the keys, and records of who got what.

## The flash

8 MB, in `esp-idf/partitions.csv`: two slots of 3 MB, and `nvs` at 0x9000 with 0x6000 bytes, as in the other examples. The board keeps the state of an update there, in the namespace `ota`.

## What to know

- After five failed updates the board takes no more until it restarts.
- A program on trial that cannot open its link restarts at once, and the old one comes back. One that hangs is restarted by the watchdog.
- The stack of the main task, 12288 bytes, is an estimate.
- `works()` in `app/app.hpp` is what a new program must answer with yes. Here it asks for an open link and an LED without an error. Ask what matters to your product.
