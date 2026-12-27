# Blink

A device with one LED that a computer switches over Link. It is the first complete project of this repository: the owner writes `app/app.hpp` (12 lines of code) and
`firmware.yaml`; everything else is generated or is a build file. **The same app source builds for a computer and for the ESP32-S3.**
Status: it builds and its tests pass on a computer (Debug, Release, AddressSanitizer with UndefinedBehaviorSanitizer); the ESP32-S3 image compiles and links.
**Nothing has run on a board.** The LED pin of your board is not known: see "The pin".

## What is in the folder

| Path | What it is | Who writes it | Edit by hand? |
| --- | --- | --- | --- |
| `firmware.yaml` | the board, the framework, the transport and the wiring of the LED. Its pin is `unknown` | the owner | yes: set the pin |
| `firmware.test-pin.yaml` | the same wiring with a TEST pin (2), only to prove that the project builds, links and runs | us | no |
| `link.yaml` | Link's rules for this product: the standard service's rules, then the table name | the owner | yes |
| `proto/blink/v1/blink.proto` | the service `Blink` (`GetLed`, `SwitchLed`) and its three messages | the owner | yes |
| `app/app.hpp` | the application: two handlers on `parts.led`. Names no framework and no pin | the owner | yes |
| `link.lock` | the table of ids: the wire contract of devices in the field. **Committed, never edited** | Link's plugin | never |
| `gen/` | everything generated. **Committed here, never edited** (below) | `fw generate` | never |
| `CMakeLists.txt`, `cmake/wiring.cmake` | the build for a computer; the wiring check that every build does first | us | no |
| `test/` | the tests: the real App on the simulated chip, a host on Link's memory wire | us | no |
| `esp-idf/` | the build for the ESP32-S3: `CMakeLists.txt`, `main/CMakeLists.txt`, `sdkconfig.defaults` (the default partition table is enough) | us | settings only |
| `regen.sh` | the old steps that make `gen/` except `gen/firmware/` (it keeps that folder). **Stays until `fw generate --check` agrees with all of `gen/`** (see "Not there yet"), then it is removed | us | until `fw` agrees |
| `.gitignore` | names `build/` (the build output of `fw`) | us | yes |

| In `gen/` | What it is | Made by |
| --- | --- | --- |
| `protos/tpp/firmware/v1/` | the standard protos, copied byte for byte from the repository's `proto/` | `fw generate` |
| `link/` | the table unit `blink.table.hpp`, the service headers of `Blink` and of the standard `Device`, the contract `link.link.json`, the nanopb `.options` files | Link's plugin, role=device |
| `test/` | the same headers for the host (other names, so that device and host fit in one program), and `link.host.yaml` | Link's plugin, role=host |
| `nanopb/` | the C structs of `blink.proto` | nanopb 0.4.9.3 |
| `firmware/blink.wiring.hpp` | the wiring table, in the library's own row type `tpp::fw::Wire` | protoc-gen-firmware (**by hand for now**) |
| `firmware/blink.codec.hpp` | the nanopb types under the proto's names, the service header, then Link's `TPP_LINK_NANOPB_CODEC_FOR` lines | protoc-gen-firmware (**by hand for now**) |
| `firmware/blink.app.hpp` | the application base `BlinkApp<App>`: the sizes of the link, the parts, the binding of each method to the member of `App` of the same name | protoc-gen-firmware (**by hand for now**) |
| `firmware/blink.main.cpp` | the entry of the computer build: the device program on a serial line (a tty or a pseudo-terminal) | protoc-gen-firmware (**by hand for now**) |
| `firmware/blink.app_main.cpp` | the entry of the ESP-IDF build: `app_main` | protoc-gen-firmware (**by hand for now**) |

The first line of each file in `gen/firmware/` says that it was written by hand. `gen/firmware/blink.wiring.hpp` is made for the TEST pin (it says so); `fw generate`
makes it from the wiring file of the project, and a build refuses a table whose pin is not the wiring file's.

## The pin

`firmware.yaml` keeps `pin: unknown`. **A build refuses it**: `fw check` says "wiring.led.pin is not set", and so do the CMake files of both builds, with the same
words. Nothing guesses a number. Set the GPIO of your board's LED in `firmware.yaml`, run `fw generate`, and build. To prove size and link without a board,
every build takes the wiring file as a variable and the project has `firmware.test-pin.yaml` (pin 2, "TEST PIN, not a real board"):

```sh
-DTPP_WIRING=firmware.test-pin.yaml      # the computer's CMake: a -D variable. The ESP-IDF build also reads the environment variable TPP_WIRING.
```

## The three commands

The paths are yours; nothing is downloaded. `TPP_RUNTIME_CPP` is the runtime-cpp checkout (it holds `link/` and `firmware/`), `TPP_NANOPB_DIR` is a nanopb 0.4 folder.

```sh
# 1. Generate (needs fw and the tools of tool/README.md: protoc, Link's plugin, protoc-gen-firmware, nanopb with Python, kiln, the include folders).
fw generate --project .                  # writes gen/; "fw generate --check --project ." writes nothing and says what is not current

# 2. Build for the computer and test (out of tree: nothing is written into this folder)
cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb> -DTPP_WIRING=firmware.test-pin.yaml [-DCMAKE_BUILD_TYPE=Release] [-DTPP_SANITIZE=ON]
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure
BUILD/blink_device /dev/ttyXXX           # optional: the device program on a tty or the slave side of a pseudo-terminal (never a board's port, here)

# 3. Build for the ESP32-S3 with ESP-IDF 6.1 (what was run: cmake + ninja to the ELF, offline, then esptool 4.11 by hand for the .bin, because ESP-IDF 6.1's own
#    image step needs esptool 5.x, which was not on the machine; "idf.py" itself was not run)
export TPP_RUNTIME_CPP=<runtime-cpp> TPP_NANOPB_DIR=<nanopb> TPP_WIRING=firmware.test-pin.yaml
idf.py -C esp-idf -B BUILD-IDF set-target esp32s3 build          # the same CMake project; or: fw build (tool/), which is another worker's
```

`TPP_SANITIZE=ON` builds the project, the library and Link with AddressSanitizer and UndefinedBehaviorSanitizer. The tests use googletest when it is installed, else
Link's small stand-in. Warnings are errors (`-Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror`) on our files, with one exception: see "Library findings".

## What was tested, and where

On a computer, in Debug, Release and AddressSanitizer+UndefinedBehaviorSanitizer, **13 tests pass** (`test/`): the real `App` on the simulated chip (`tpp::firmware_hw_sim`) and a
host on the other end of Link's memory wire (stated as a byte stream, as a serial line is, with the same limits as the device):

- the LED pin is an output at its safe level, and nothing else was done to the chip, before the first message; the host switches the LED on and off and reads it back;
  a LED with another name is refused;
- a power loss, and a crash, in each life state (Boot, Check, LinkWait, Running, LinkLost, and for the power loss Safe too): the first action of the new start is the
  LED's safe setup, the LED is off, and the device is useful again; in Safe the link opens, every command is "not implemented" and no pin is written;
- a lost link: the LED stays as the owner's code set it (the LED does not need the link), the device goes on, a returning host reads it;
- bad commands, each measured on the link counters and on the pin: an unknown id (refused by Link before anything is sent), a payload one byte longer than the device
  announced (refused by Link on the host), bytes that are not the request (a cut field, noise, a name over the proto's 8 bytes: the answer is InvalidArgument and no pin
  is written), and a call to row 32 of the standard service, which this build does not implement: the host sees **Unimplemented**.

`blink_device` was started on a pseudo-terminal made for the test: it stays alive and sends Link's first packet. That is all it was run for.
**Not tested:** anything on a board, the real UART, the real GPIO, timing, the watchdog on silicon, the stack high-water mark (see the ESP-IDF numbers in the report).

## Library findings (what the device library made harder than it should be)

1. `tpp/firmware/app.hpp`: three lambdas capture `app` and do not use it when the App has none of `started()`, `link_up()`, `link_lost()`: Clang with `-Werror` refuses it.
   Blink's App has none. The computer build adds `-Wno-unused-lambda-capture` for Clang (`CMakeLists.txt`) until the library is fixed; GCC (the ESP-IDF build) has no such warning.
2. `tpp::fw::Wire` has no `active` field, so the active level is written twice: once in `firmware.yaml` and the generator must repeat it in `Parts` (`Led{wire, Active::High}`).
3. `Runner::wire()` is called from the generated `bind(conn, runner)`, which needs the Link connection; so a program cannot call `Runner::boot()` ("the first act") before
   it has opened the link. Blink's entries open the link first and `start()` calls `boot()`.
4. The standard service is not served, so the generated limits use the service's own sizes (`Blink::kMaxMessage` 12, `kHandlersNeeded` 2) and not the table's
   (`blink_table::kMaxMessage` 240, `kHandlersNeeded` 3). The generator has to know that. `Limits::stream` must follow the transport (`serial`: true).
5. The singleton name (`led`) is checked and filled in by the base; the library has no helper for it, so each generated base repeats `strcmp` and `memcpy`.

## The table

`link.lock` started from the standard lock (`proto/link.lock` of the repository), so the standard rows come first, for ever:
32 `tpp.firmware.v1.Device.ExecuteCommand`, 33 `...Device.PublishEvent`, then Blink's 34 `blink.v1.Blink.GetLed`, 35 `blink.v1.Blink.SwitchLed`.
The standard protos are in the same run. The device does **not** implement the standard service in build 1: no handler is registered for id 32, so Link
answers it as a known id with no handler (Unimplemented; from Link's documents, not run for this project). Nothing of the standard service is compiled: the headers `gen/link/tpp/firmware/v1/Device.*.hpp`
and `gen/test/tpp/...` are generated and not included, and no nanopb code of the standard messages is made here. What the rows cost the table:
`kTableSize` 2 to 4, `kMaxMessage` 12 to 240 (the largest standard reply), `kHandlersNeeded` 2 to 3. Use `Blink::Fits` (12 bytes), not the table's
`Fits`, when the link is to be small.

## Not there yet

- `regen.sh` is not removed, because the condition is not met: protoc-gen-firmware does not write `gen/firmware/`: the files are by hand. `fw generate --check` on a copy with the test pin agrees byte for byte on `protos/`, `link/`, `test/`
  and `nanopb/`, and reports the five files of `gen/firmware/` (the plugin's wiring row is still its own `WiredPin`, not the library's `Wire`).
- A board: nothing has run on one. The LED pin is `unknown`.
- **Question:** Link's serial transport and the console must not share one UART. The image puts Link on UART1 (GPIO 17 and 18, Link's Kconfig defaults) and leaves the console on
  UART0. Which UART and pins your board gives Link is yours to decide (`menuconfig`, "Link").
