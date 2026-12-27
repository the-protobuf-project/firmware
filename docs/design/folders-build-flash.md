# Firmware: design, part 15

**Status:** draft, step 3 (Depth). Part 15 of the design: folders, build and flash. **Design only.** Nothing was built, nothing was flashed, no serial port was opened, and nothing ran on a board. "Compiled" is not "tested". "Ran on this computer" is not "ran on a board". There is no `fw` tool, no firmware folder in runtime-cpp and no build entry yet: every file name below that does not exist today is a proposal.

**What was read.** [shape.md](shape.md) parts 1, 2 and 5 (the index is [design.md](../design.md)); [generated.md](generated.md) part 14 and [power.md](power.md) part 10 in their parts that touch folders and builds. The first draft was changed to agree with the lead's rulings of 27 December (the key `fw:`, `layers.txt`, the committed `firmware/gen/`, the plugin parameters, the flash map and the Pico store's new place). [safety-and-faults.md](safety-and-faults.md) part 9 (the board's pin table, the build check). [updates-and-security.md](updates-and-security.md) part 12 (slots) and 13.5 (what is in flash). [pico-store.md](pico-store.md) (where the Pico store sits). The sections "Flashing" and "Rules" of the owner's prompt (`embedded/firmware-prompt.md`). The example `examples/blink/firmware.yaml`. Link as read-only snapshots: link at `60d1346`, runtime-cpp at `ae96e81`, runtime-kotlin at `3c0a7d6`. Vendor pages and vendor tools as listed below. The marks are those of design.md ("How to read the marks").

| short | place |
|---|---|
| SH, SF, UP, PS | shape.md (parts 1 to 6), safety-and-faults.md, updates-and-security.md, pico-store.md of this folder. Section letters A to E below are this part's own |
| FP | the owner's prompt, `embedded/firmware-prompt.md` |
| rt:, lk:, rk: | runtime-cpp `ae96e81`, link `60d1346`, runtime-kotlin `3c0a7d6` (paths start at the repository root) |
| A2 | the step 3 note on how runtime-cpp is laid out (a read-only note of the lead; a line I did not open again says "A2") |
| IDF | https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32s3/ (pages: api-guides/tools/idf-py.html, api-guides/partition-tables.html, api-guides/usb-serial-jtag-console.html, api-reference/system/ota.html, api-reference/storage/nvs_flash.html) |
| ET | https://docs.espressif.com/projects/esptool/en/latest/esp32s3/ (esptool/basic-commands.html, basic-options.html, advanced-commands.html, scripting.html, troubleshooting.html, advanced-topics/boot-mode-selection.html, installation.html). Read through a summarising fetch tool, so a quote is the tool's reading. |
| ES | the source of esptool v5.7.0 (released 2026-11-24), `esptool/cmds.py` and `esptool/__init__.py`, read through the GitHub API into memory, nothing saved or installed. esptool itself is **not on this computer**. |
| SDK, FRK | `embedded/.toolchains/pico/pico-sdk` (2.3.1) and `embedded/.toolchains/pico/FreeRTOS-Kernel` (V11.3.3), on this computer |
| PT | `embedded/.toolchains/pico/picotool`: its README and `main.cpp`, source only. The version was not read. picotool is **not built or installed** on this computer. |
| ACLI | https://arduino.github.io/arduino-cli/1.6/ (sketch-build-process, sketch-specification, commands/arduino-cli_compile), read through a summarising fetch tool |
| RPI | https://www.raspberrypi.com/documentation/microcontrollers/pico-series.html, read through a summarising fetch tool |

**Vendor tools on this computer** [measured: `which esptool esptool.py idf.py picotool west ninja arm-none-eabi-gcc xtensa-esp32s3-elf-gcc` finds none of them; `which cmake cargo rustc` finds all three]. So no vendor command below was run, not even `--help`. Every command line is read from a vendor page or a vendor file, and its mark says which.

---

## 15. Folders, build and flash

**Decision.**

1. **Three layouts, one rule.** The firmware repository keeps what is written for people and for the tool: docs, protos, the plugin, the tool `fw`, the template, examples, test vectors. **No runtime code.** The code that runs on a device lives in the repository runtime-cpp, in the capability folder `firmware` beside `link`. A user's project holds what the owner writes (`firmware.yaml`, `proto/`, `app/`, `link.lock`) and what is generated.
2. **We do not replace a framework's build system.** For each framework `fw build` writes a small build entry into `build/BOARD-FRAMEWORK/` in the framework's own format, and runs the framework's own command: `idf.py`, `arduino-cli`, `cmake` with the Pico SDK, later `west`. Link already works this way: a component, a CMake include file, a module [checked: rt:link/platforms/README.md, "How an application picks its board"].
3. **One tool, five commands:** `fw new`, `fw build`, `fw flash`, `fw watch`, `fw check`. It is Rust. It calls vendor tools and does not copy what they do.
4. **The tool downloads nothing and installs nothing.** It names what is missing and the command to get it. This is the owner's rule "ask before any download" [checked: FP, Rules]. The Pico SDK would fetch picotool from the internet by itself if none is installed [checked: SDK tools/CMakeLists.txt:146-180]; `fw` stops that (B.3).
5. **A project is thin.** The template holds `firmware.yaml`, `proto/`, `app/` and the standard `link.lock`. Everything else is regenerated or pinned by version (D).
6. **Flashing is one command that is careful.** It finds the board, reads the chip, shows chip and build side by side, saves the board's contents first, writes, then watches the log. It never touches eFuses, secure boot or flash encryption (E).
7. **A development build and a release build.** `fw build` is a development build. `fw build --release` is a release build. This closes the open point of SF part 9 ("how a build is marked release"). A release build refuses `pins: open`, `dev_open_radio: true`, `dev_identity: true` and the memory transport, and runs the Link plugin with `lock_mode=check` (C).

---

## A. The three layouts

### A.1 The firmware repository

A folder here is text for people, a program that runs on the computer, or data that the program reads. No folder is compiled for a device.

```text
firmware/
  docs/        design.md (the index), design/ (the parts: shape, protos-and-settings, safety-and-faults, power, updates-and-security, generated, folders-build-flash, parking, pico-store), notes/, assets/ (SVG from the brand kit)
  proto/       the standard protos: tpp/firmware/v1/*.proto, link.yaml, link.lock (two rows)
  compat.yaml  the pair file: for each release the API number, the runtime-cpp commit, the link commit, the nanopb and kiln versions (part 14)
  plugin/      protoc-gen-firmware (Rust): writes the application base, the codec glue, the wiring table
  tool/        fw (Rust): new, build, flash, watch, check
  template/    what "fw new" copies: firmware.yaml, proto/, app/, link.lock
  examples/    complete projects (blink, parking): firmware.yaml, proto/, app/
  vectors/     test vectors shared by the runtimes: bytes in, bytes out, for the standard commands
  design/      sketches, thrown away (blink, commands, editions, parking, power, prefix)
  LINK-NEEDS.md, README.md, LICENSE
```

| folder | what it holds | state today |
|---|---|---|
| `docs/` | this document and its parts | exists [checked: listing of `docs/`] |
| `proto/` | the standard protos of `tpp.firmware.v1`, the Link rules for them, their lock | exists: 9 proto files, `link.yaml`, `link.lock` with two rows [checked: `proto/README.md`, `proto/link.lock`] |
| `plugin/` | the kiln and protoc plugin of this layer, in Rust (a skeleton made by `kiln plugin new firmware --lang=rust` built offline with kiln 0.3.0, A2 section 3.2) | not written |
| `tool/` | `fw` | not written |
| `template/` | the files of a new project, as they are | not written |
| `examples/` | `blink/` has a `firmware.yaml` and a proto; `parking/` has a proto | exists in part [checked: listing of `examples/`] |
| `vectors/` | a file of test vectors for the standard commands. The runtimes read it, as they read Link's `.linkvec` files [checked: A2 section 2]. | not written |
| `design/` | throwaway sketches that proved an API can be written. Never built into anything else. | exists [checked: listing] |

**Rule.** A file in this repository is never compiled into a device image. The device code is in runtime-cpp. A fix to the runner is a change in runtime-cpp; the firmware repository changes only when the plugin or the tool must follow.

### A.2 The capability `runtime-cpp/firmware`, folder by folder against `runtime-cpp/link`

runtime-cpp's own rule: "One folder per capability, and each one installs on its own", and "a new capability is a new folder at the root and one line in tools/members.txt" [checked: rt:README.md:7-10, 466-467]. `tools/check_members.sh` fails when a root folder that has a build file is not listed [checked: rt:tools/check_members.sh:30-44]. `tools/members.txt` holds one word today, `link` [checked: rt:tools/members.txt]. The new member is the folder and a second line, `firmware`. The root `CMakeLists.txt` then adds it with `add_subdirectory` [checked: rt:CMakeLists.txt:17-34].

```text
runtime-cpp/firmware/
  include/tpp/hw.h            C: the hardware functions (tpp_hw_*). Takes only Link's tpp/link/codes.h.
  include/tpp/firmware.hpp    C++: the one header an application base includes
  include/tpp/firmware/*.hpp  C++: runner, application base support, parts, settings, the decider
  src/                        the runner, the life states, the standard device service, settings, log, health
  hw/esp-idf/ arduino/ pico/ zephyr/ sim/    one hw implementation for each framework, and one for a computer
  boards/NAME/                the pin table, the flash map and the build pieces of one board (NAME as in link/platforms/boards)
  gen/                        the nanopb files of tpp/firmware/v1: committed, the same for every project, compared byte for byte in CI (part 14)
  layers.txt                  the layer rules as data, read by tools/check_layers.sh and by fw check (part 14)
  tests/                      one folder for each area; tests/checks/ holds the checks that need the folder's own data
  examples/                   golden generated files of small projects, and one build test for each framework
  checks.conf  BUILD.bazel  CMakeLists.txt  README.md   (sources.bzl, options.bzl if BUILD.bazel passes 200 lines)
```

The model is `link`: its folders are `include`, `src`, `drivers`, `platforms`, `adapters`, `hub`, `tests`, `examples`, `fuzz`, `benches`, and at the member root `BUILD.bazel`, `sources.bzl`, `options.bzl`, `CMakeLists.txt`, `library.json`, `checks.conf`, `README.md` [checked: listing of rt:link]. `BUILD.bazel` is 196 lines and `CMakeLists.txt` 200, so the source lists are in `sources.bzl` [measured: `wc -l` on the snapshot; checked: A2 section 1.2, rt:link/sources.bzl:1].

| `link` has | `firmware` has | same or not, and why |
|---|---|---|
| `include/tpp/link.h`, `link.hpp`, `tpp/link/*.h`, `tpp/link/cpp/*.hpp` | `include/tpp/hw.h`, `tpp/firmware.hpp`, `tpp/firmware/*.hpp` | **Same rule:** public headers are named `tpp/NAME...`. **Different:** `hw.h` is C and stands alone, because every part and every hw implementation includes it and nothing else of ours (SH part 1). |
| `src/tpp/link`: a C core, 75 files, no heap | `src/`: C++ files of the runner, life states, standard service, settings, log, health | **Different.** Link's core is C so that any language can call it [checked: rt:README.md:7-10]. The firmware layer has no other caller than the generated base, so it is C++ with `-fno-exceptions -fno-rtti`, as Link's C++ is [checked: A2 section 1.4, rt:tools/bazel/language.bzl:28]. No heap after start, as the owner asks [checked: FP, Rules]. |
| `drivers/`: transports (udp, serial, memory, bluetooth), `conn`, `shared` | **none** | **Different.** "Driver" is Link's word for a transport (design.md, Names). Firmware has no transport: it uses Link's. The code for one thing wired to the chip is a part, in `include/tpp/firmware/` and `src/`. |
| `platforms/{os,stacks,boards,zephyr}` | `hw/FRAMEWORK/` and `boards/NAME/`, both at the top | **Different.** Link's platform layer is OS ports, stack ports and boards, "each layer knows only the one below it" [checked: rt:link/platforms/README.md:11]. Firmware has no OS port and no stack port: it uses Link's os layer unchanged (SH part 2). What it has is layer 1 of SH part 1, the hw implementation, and the board. So both are at the top and the name `platforms` is not used (it is Link's word). |
| `platforms/boards/{host,esp32s3,pico2w,nrf52840dk}` | `boards/NAME/` with **the same names** | **One rule:** a firmware board NAME needs a Link board NAME, and a check in `tests/checks/` fails otherwise. The Link board holds the pins of Link's UART and the nonce source; the firmware board holds the pin table; both describe one real board. `esp32c6` has no Link board today, so it has no firmware board [checked: SH part 2, "Open (Link has no Arduino build)"]. |
| `platforms/boards/NAME/`: `board.h`, `board.c`, `board_config.h`, `build.sh`, `examples/` and the framework piece (`tpp_link/` for ESP-IDF, `tpp_link.cmake` for the Pico, `zephyr.cmake` and `*.conf` for Zephyr) [checked: listing of rt:link/platforms/boards] | `boards/NAME/`: `pins.yaml` (the pin table, SF part 9), `flash.yaml` (the flash map: the named areas of the flash with offset and size: boot loader, slots, settings store, identity, the Bluetooth stack's own storage; `fw check` refuses overlaps), the framework piece (`tpp_firmware/`, `tpp_firmware.cmake`, `firmware.conf` with an overlay), `partitions.csv.in` or `partitions.json.in`, `sdkconfig.defaults` | **Same shape:** the build pieces of the board sit in the board folder, one for each framework it supports. **New:** the two data files. `fw check` reads `pins.yaml` (the build check of SF part 9) and the tool writes it into the device as a table. This answers "its folder is part 15's" of SF part 9. |
| `adapters/nanopb` | **none** | The nanopb adapter is Link's [checked: A2 section 1.2]. Firmware uses it. The glue between Link's names and nanopb's names is generated for each project (SH part 5, "What is generated"; part 14). The nanopb files of the **standard** protos are the one thing of nanopb that `firmware` keeps: committed in `firmware/gen/` (part 14). |
| `hub/` | none | The standard service and the product's service are two services on one link; the hub is Link's [checked: rt:README.md, row "link/hub"]. |
| `tests/`: 350 files, one folder for each area, with `checks` | `tests/` with `runner/`, `life/`, `services/`, `settings/`, `parts/`, `hw_sim/`, `vectors/`, `checks/` | **Same shape** [proposal]. The layer check of SH part 1 is `tools/check_layers.sh` of the repository root, reading `firmware/layers.txt` (part 14); a first form exists as a sketch, 50 lines [checked: SH part 1, "How CI checks"]. `tests/checks/` keeps what needs the folder's own data (for example the board names against Link's). |
| `examples/`: thermometer, streams, esp32s3, starter, with goldens | `examples/`: `blink/` and `parking/` as goldens, and a build test for each framework | **Same:** Link's starter keeps copies of its generated files as goldens [checked: A2 section 2]. The firmware repository's CI regenerates them with the plugin and compares. So a runtime-cpp test can use generated code while runtime-cpp does not depend on the tool. |
| `fuzz/`, `benches/` | none for now | Nothing of ours to fuzz yet: the command decode is nanopb's and Link's. Added when the settings or batch decode needs it [proposal]. |
| `checks.conf` | `checks.conf` | **Same file, other values.** `HEADERS`: `tpp/hw.h` must compile alone as C11, C17, C23 and C++20, as Link's public headers do [checked: A2 section 1.4]. `NO_ALLOC_DIRS`: the no-heap rule. `CROSS_CONFIGS`: Link's list, because the same CPUs apply. `SIZE_BUDGETS` and `STATE_HEADER` are **not set**: nothing of ours is measured, and a budget with no number would be a guess. A member with no `checks.conf` gets no generic checks [checked: A2 section 1.4], so the file is not optional. |

**Two things outside the folder that a new member needs** (one line each in runtime-cpp's root; not done; both are listed for the Link session in LINK-NEEDS entry 11):

- `.clang-tidy` has a `HeaderFilterRegex` that names `include|src|tests|drivers|fuzz|benches` [checked: A2 section 1.3, rt:.clang-tidy:19]. `hw` and `boards` are not in it, so their headers would not be checked. The change is to add them, in the same commit as the member line (LINK-NEEDS entry 11). It is not made by this design.
- Link's `CMakeLists.txt` reads the C and C++ standards from `../tools/bazel/language.bzl` and fails if it cannot [checked: rt:link/CMakeLists.txt:5-12 in the listing above]. `firmware/CMakeLists.txt` will do the same, so it needs the whole checkout, not the folder alone.

**`firmware` depends on `link`. `link` never depends on `firmware`.** A check fails if a file under `link/` includes `tpp/firmware` or `tpp/hw.h`: it is `tools/check_needs.sh` of part 14 [decision; not written]. The first half is the include table of SH part 1.

**The layer rules as data (decided).** SH part 1 lists, for each folder, the header prefixes it may include. Two programs apply the same list: the shell check of runtime-cpp (for the library) and `fw check` (for a project). The list is one data file in the capability, `firmware/layers.txt`, read by both (the format is part 14's). Two copies would drift.

**The other runtimes.**

| repository | folder | holds | why only there |
|---|---|---|---|
| runtime-kotlin | `firmware/` beside `link/`, one line in `tools/members.txt` | a typed client of `tpp.firmware.v1.Device` over Link's Kotlin runtime: describe, pins, settings, health, log, restart, batch, events | Kotlin has a Link runtime: `link/` with `core`, `drivers`, `adapters`, `examples`, `tests` [checked: listing of rk:]. Its `tools/members.txt` lists `link` and `android/bluetooth` [checked: A2 section 1.6]. |
| runtime-go, runtime-rs | **none today** | when a Link runtime exists there: a folder `firmware` with the same client | Neither has a `link` folder [measured: `ls runtime/runtime-go/link` and `ls runtime/runtime-rs/link` both end "No such file or directory"]. The owner's prompt says the Link session is building them [checked: FP, "Where"]. |

Which repository holds the generated code of the standard protos for each language is **Open** (see the report).

### A.3 A user's project

```text
my-device/
  firmware.yaml     the wiring and the build. Written by the owner.                   committed
  proto/            the product's messages and service. Written by the owner.          committed
  app/              app.hpp: the one struct. Written by the owner.                     committed
  link.yaml        the Link rules of this product (the standard rules and its own). `fw new` writes it   committed
  parts/            optional: the project's own parts, only if it has one              committed
  test/             optional: the owner's tests                                         committed
  link.lock         Link's table of this product. Made by the Link plugin.             committed, never edited
  .gitignore        names gen/ and build/. Written once by fw new.                     committed
  gen/              service classes, payload code of the project's own protos, application base, wiring table, pin table, the standard protos   not committed, never edited
  build/            one folder for each build, and the backups of boards               not committed
```

| path | who makes it | committed | edited by hand | note |
|---|---|---|---|---|
| `firmware.yaml` | the owner, from the template | yes | yes | holds the pin of the tool version, the key `fw:` (D) |
| `link.yaml` | `fw new` writes it | yes | yes | the Link rules: the standard rules of `proto/link.yaml` and the product's own (part 14) |
| `proto/` | the owner, from the template | yes | yes | the standard protos are **not** copied in: `fw build` unpacks the pinned ones into `gen/protos/`, so an editor and kiln find them with one include path [decision] |
| `app/` | the owner | yes | yes | includes only what SH part 1 allows |
| `parts/` | the owner | yes | yes | SH part 1 names a folder `parts/` for the project's own parts. Decided: a project may have it |
| `test/` | the owner | yes | yes | the owner's tests; optional (decided) |
| `link.lock` | the Link plugin | **yes** | **never** | "generated, commit it, do not edit, do not merge textually" [checked: proto/link.lock:1]. It is the one generated file that is committed, because it is the wire table of devices in the field. The template's copy has the two standard rows [checked: proto/link.lock]; the product's own rows are appended (UP 12.6, the prefix rule). |
| `gen/` | `fw build` | **no** | never | Rebuilt at each build from `proto/`, `firmware.yaml` and the pinned tool. Deleting it loses nothing. Not committed because the pinned tool makes the same bytes again [assumed: the generators are deterministic; nothing was run]. |
| `build/` | `fw build`, `fw flash` | no | never | `build/BOARD-FRAMEWORK/` for each build; `build/backup/` for saved flash images (E). **`fw` has no command that deletes `build/backup/`.** A backup holds the owner flag, settings, the Wi-Fi password and bonding keys in the clear (UP 13.5). It is written with mode 0600 and never committed [decision]. |

**Never edited:** `gen/`, `build/`, `link.lock`. Of the three only `link.lock` is committed. `fw check` compares `link.lock` with the proto: a method that is gone may stay in the lock (its id stays reserved); a changed row is an error [proposal]. Link's plugin does the real check with `lock_mode=check` [checked: lk:plugin/README.md:169, values "update, check"].

**The power keys of `firmware.yaml` (proposals).** A block `power:` for a device that sleeps. None of the names is read by anything yet; the values are [assumed] first values, and the build values are of the build, not settings.

| key | values | first value | what it does |
|---|---|---|---|
| `link` | `on_demand`, `standing` | `standing` (a mains device); a battery product says `on_demand` | `standing`: the transports start at Boot (part 4). `on_demand`: they start only when the application asks (`want_link()`), and the generated entry sets the runner so (part 14, 14.3; power.md) |
| `link_wait_s` | seconds | 5 [assumed] | the longest keep awake for a session to open after `want_link()`; then the device may sleep |
| `link_quiet_ms` | milliseconds | 300 [assumed] | the session ends this long after the application's last send or served request, or when the host closes it; a `setting_write` the host has ready must arrive inside it |
| `link_backoff_s` | seconds | 60 [assumed] | after a wait that ended with no session, the next ask is not before this; it doubles at each failed wait. Designed, not shown |
| `link_backoff_max_s` | seconds | the heartbeat, 900 [assumed] | the back-off stops doubling here |

`deep_sleep_min_ms` is also a build value, one for each chip (power.md); where it is written is not decided here (Open 15).

**Rejected.** A copy of runtime-cpp inside every project (a `third_party/` folder or a git submodule made by `fw new`).

**Why.** A project would carry about 350 test files and three boards it does not use [checked: A2 section 1.2], and each project would move to a new runtime at its own time. The pin (D) says which runtime-cpp commit a project builds against. The checkout is one folder on the computer, named by `TPP_RUNTIME_CPP`.

---

## B. One build entry for each framework

**Decision.** `fw build` makes one folder for each build (one board with one framework): `build/BOARD-FRAMEWORK/`. In it is a small build entry in the framework's own format, and the framework's own build folder. `fw` then runs the vendor command and nothing more. It does not compile a file itself.

| framework key | folder | the entry is | the vendor command |
|---|---|---|---|
| `esp-idf` | `build/esp32s3-esp-idf/` | a project that adds two components | `idf.py` |
| `arduino` | `build/esp32s3-arduino/` | a sketch folder and two library folders | `arduino-cli compile` |
| `pico` | `build/pico2w-pico/` | a CMake project with two include files | `cmake` and `ninja`, the Pico SDK's way |
| `zephyr` (later) | `build/nrf52840dk-zephyr/` | a CMake application and a module | `west build` |

**What `fw build` does, in order.** Each stage stops the command when it fails.

1. `fw check` (C): the pin of the tool, the `firmware.yaml` check, the layer check. A release build runs it with release rules.
2. Find the checkout of runtime-cpp (`TPP_RUNTIME_CPP`) and compare its commit with the pin. It is not there, or a different commit: stop, and print the `git` commands that fix it. `fw` runs no `git` that fetches [decision].
3. Generate `gen/`: the standard protos of the pinned version into `gen/protos/`; Link's plugin for the device role (`target=cpp`, `api=service`, `config=`, `lock=link.lock`, `lock_mode=update`, or `check` in a release build); nanopb for the payload code; `protoc-gen-firmware` for the application base, the codec glue, the wiring table and the pin table. The wiring is passed to the plugin as a parameter holding the path of `firmware.yaml`; this works under kiln, protoc and buf from the project folder [checked: A2 section 3.3]. The command that drives them is kiln if it is on `PATH`, else `protoc` [decision]. The Link plugin and nanopb are the same ones the sketch used [checked: design/blink/generate.sh:17-36, where the sketch ran them under protoc].
4. Write the build entry into `build/BOARD-FRAMEWORK/`.
5. Run the vendor command.
6. Write `build/BOARD-FRAMEWORK/fw-build.json`: the tool version, the runtime-cpp commit, the standard protos version, board, chip, framework, flash size, release or development, the name of the image file, its size, the slot size, and its SHA-256 [decision]. `fw flash` reads this file; it never guesses what a build was made for. A size table (flash, RAM, stack, how much is ours) is printed from the build's map file, as the owner asks [checked: FP, "Checks before you report"]. Nothing measures them yet.

**Paths to vendor tools.** `fw` uses each vendor's own variable names: `IDF_PATH` (set by ESP-IDF's `export` script), `PICO_SDK_PATH`, `FREERTOS_KERNEL_PATH`, `PICO_TOOLCHAIN_PATH`, `ZEPHYR_BASE` [checked: the names are those of the Link examples, rt:link/platforms/boards/pico2w/examples/serial/CMakeLists.txt:2-3; rt:link/platforms/boards/nrf52840dk/build.sh:34]. The only name of ours is `TPP_RUNTIME_CPP`. Link's own build scripts use `TPP_IDF_PATH` and the like so that they find nothing by themselves [checked: rt:link/platforms/README.md:71-82]; a user who has run the vendor's setup script has already set the vendor's names, so `fw` reads those.

### B.1 ESP-IDF (the first board: ESP32-S3)

**Entry.**

```text
build/esp32s3-esp-idf/
  project/CMakeLists.txt      adds the two components, then includes IDF's project.cmake, then project(NAME)
  project/main/CMakeLists.txt idf_component_register(SRCS the generated main and the generated base REQUIRES tpp_firmware tpp_link freertos)
  project/sdkconfig.defaults  generated (below)
  project/partitions.csv      generated from the board's partitions.csv.in and flash.yaml
  out/                        idf.py's own build folder
  fw-build.json
```

The top file is Link's own two lines plus one [checked: rt:link/platforms/boards/esp32s3/examples/cpp/CMakeLists.txt:3-5, the first two lines are Link's]:

```cmake
list(APPEND EXTRA_COMPONENT_DIRS "RUNTIME/link/platforms/boards/esp32s3/tpp_link")
list(APPEND EXTRA_COMPONENT_DIRS "RUNTIME/firmware/boards/esp32s3/tpp_firmware")   # new
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(NAME)
```

The component `tpp_firmware` is in the board folder, as Link's `tpp_link` is, and for the same reason: it names the sources of the hw implementation `hw/esp-idf/`, the `src/` of the capability and the board file, and says `REQUIRES tpp_link`. Link's component pulls its sources from the root of the runtime-cpp checkout, so the whole checkout is needed [checked: rt:link/platforms/boards/esp32s3/tpp_link/CMakeLists.txt:8-9]. The component of `firmware` does the same.

**`sdkconfig.defaults`**, in the layers that Link's build already uses (the files are passed as `-DSDKCONFIG_DEFAULTS=a;b` [checked: rt:link/platforms/boards/esp32s3/build.sh:44]):

| layer | holds | mark |
|---|---|---|
| Link's | `CONFIG_IDF_TARGET="esp32s3"`, `CONFIG_COMPILER_OPTIMIZATION_SIZE=y` | [checked: rt:link/platforms/boards/esp32s3/examples/cpp/sdkconfig.defaults] |
| the board's (`boards/esp32s3/sdkconfig.defaults`) | the console, the flash mode, the options that need a radio for random (SH part 2) | not written |
| generated | the custom partition table, the rollback option `CONFIG_BOOTLOADER_APP_ROLLBACK_ENABLE=y`, the watchdog panic option `CONFIG_ESP_TASK_WDT_PANIC=y`, the flash size, NimBLE when the build lists a Bluetooth transport | the rollback and panic options are named by UP 12.2 and SH part 2 [checked]; the other symbol names are [assumed: from memory, the pages that list them were not opened] |

**No line that turns on Secure Boot or flash encryption is ever written** (`CONFIG_SECURE_BOOT`, `CONFIG_SECURE_FLASH_ENC_ENABLED` and their kin) [decision; the symbol names are [assumed]]. Signed updates without Secure Boot use two other options and no eFuse [checked: UP 12.2]; they are written when the owner names a signing key. The key's path comes from an environment variable and is never in `firmware.yaml` [decision: FP, Rules, "no secret in the repository"]. **Open:** the name of that variable, and whether `fw` signs at all in the first build.

**Partition table: two slots, settings and identity.** The decision of UP 12.4 ("picks the partition layout in the build") is made here. The table is the board's flash map for this chip: every row is a named area of `flash.yaml`, and `fw check` refuses two areas that overlap. Rules:

- Two app slots `ota_0` and `ota_1`, **no factory app**. With no factory app the bootloader boots the first OTA slot [checked: IDF ota.html: "If no factory app is included in the partition table, the first available OTA slot (usually ota_0) is booted"].
- An `otadata` partition (type `data`, subtype `ota`, 0x2000 bytes) [checked: IDF ota.html].
- **Two NVS partitions: `nvs` and `ident`**, the names that part 8 uses (8.5). `nvs` is the default label, so the framework's own users find it (Wi-Fi and Bluetooth bonds, with a persistent option [assumed: from memory, not read]): it holds the settings (one key, part 8) and the device's own state (the owner flag, bonding keys, the Wi-Fi password: UP 13.5). `ident` holds identity and calibration (part 8, 8.3) and is opened read-only by firmware. ESP-IDF allows NVS partitions with other labels, opened with `nvs_flash_init_partition()` [checked: IDF nvs_flash.html]. Minimum 12 KiB (3 pages) each [checked: same page]; a partition flagged read-only can be 4 KiB (part 8). Two partitions mean that `settings_reset` (one key erased, part 8) and the recovery of NVS cannot touch identity [decision]. It also means an update, which writes only the slot that is not running, touches neither (UP 12.5).
- The two small areas sit **below** the slots, at fixed offsets, so they do not move when the flash size changes. Only the slot size does.
- The layout belongs to the board. An update never changes it: ESP-IDF names a partition-table update "unsafe" [checked: UP 12.5, citing IDF OTA]. A new layout is a cable flash, and `fw flash` says so (E).

A table for a 4 MiB flash. 4 MiB is an assumption: the exact S3 board and its flash size are not known [checked: design.md, Decisions, "first board"]. `flash.yaml` of the board holds the real size; the sizes below are [estimate] and the image sizes of Link and firmware together are not measured.

| name | type, subtype | offset | size | holds |
|---|---|---|---|---|
| (bootloader) | | 0x0 | 0x8000 | the second stage bootloader [assumed: at 0x0 on the S3] |
| (table) | | 0x8000 | 0x1000 | the partition table [checked: IDF partition-tables.html: flashed at 0x8000] |
| `nvs` | data, nvs | 0x9000 | 0x6000 | settings and the device's own state, 24 KiB |
| `ident` | data, nvs | 0xF000 | 0x4000 | identity and calibration, 16 KiB (flagged read-only) |
| `otadata` | data, ota | 0x13000 | 0x2000 | which slot boots, and the "on trial" state (UP 12) |
| `phy_init` | data, phy | 0x15000 | 0x1000 | radio calibration, as in IDF's own two-OTA table [checked: IDF partition-tables.html] |
| `ota_0` | app, ota_0 | 0x20000 | 0x1C0000 | slot A, 1.75 MiB |
| `ota_1` | app, ota_1 | 0x1E0000 | 0x1C0000 | slot B, 1.75 MiB |
| (unused) | | 0x3A0000 | 0x60000 | 384 KiB: no core dump is kept (SF part 11) |

The offsets obey the rules of the page: app slots on 64 KiB, everything on 4 KiB [checked: IDF partition-tables.html]. `fw check` checks the same rules on the file it wrote. The slot size for 8 and 16 MiB is what is left after the small areas, halved, rounded down to 64 KiB [decision]. `fw build` stops when the image does not fit the slot, and says by how many bytes.

**Vendor command**, run in `project/`: `idf.py -B ../out -DIDF_TARGET=esp32s3 -DSDKCONFIG=../out/sdkconfig -DSDKCONFIG_DEFAULTS=… build`. `-B` and `build` are on the `idf.py` page [checked: IDF idf-py.html]. The two `-D` names are those of Link's script [checked: rt:link/platforms/boards/esp32s3/build.sh:43-44, which calls `cmake -D` directly]; that `idf.py` takes `-D` the same way is [assumed: the page was not read for it].

**What the user must have.** ESP-IDF 6.1 installed with its own setup, and its environment loaded in the shell (`IDF_PATH`, `idf.py`, the Xtensa compiler, CMake, Ninja and IDF's Python). A Python with `protobuf` for nanopb's generator [checked: design/blink/generate.sh:2]. kiln or protoc. The runtime-cpp checkout at the pinned commit. Link's ESP32-S3 board was built with ESP-IDF 6.1.0 [checked: rt:link/platforms/README.md:241]. **On this computer** none of the IDF tools is on `PATH` [measured, above].

**Not built, not checked today.**

- The component `tpp_firmware`, the project, the layered `sdkconfig.defaults` and the table do not exist. The table was not run through ESP-IDF's table tool.
- Link's ESP32-S3 component compiles; nothing of it ran on a board [checked: rt:link/platforms/README.md:236-243, :247-252].
- No image size is known, so the slot size is a guess [estimate].
- Whether a project with two NVS partitions opens both at the same time without a clash of namespaces: the page says namespaces of the same name in different partitions are separate [checked: IDF nvs_flash.html]. Nothing was run.

### B.2 Arduino (arduino-esp32)

**Link has no Arduino build.** "Arduino on ESP32: not built" [checked: rt:link/platforms/README.md:256; lk:docs/api.md:1951]. So **a firmware for Arduino cannot be linked today** (SH part 2, Arduino, Open). `fw build --framework arduino` stops now, in plain words: "Link has no Arduino build (LINK-NEEDS entry 7). Nothing was built." What follows is the design for the day Link has one. It has not been tried.

**How a sketch gets C++ code that is not in the sketch.** The facts from Arduino CLI 1.6:

- Files that are compiled from a sketch folder: `.ino`, `.cpp`, `.c`, `.S` in its root, and the contents of the `src/` subfolder, **recursively** [checked: ACLI sketch-specification, sketch-build-process]. Files outside the sketch folder are not compiled.
- A library is a folder. `arduino-cli compile` takes `--library PATH` for one library folder and `--libraries PATH` for a folder of libraries [checked: ACLI compile page]. `-I` options are made for each library the sketch includes [checked: ACLI sketch-build-process]. A library folder has `library.properties` and a `src/` folder [assumed: the library specification page was not read].
- Extra compiler flags: `--build-property`, repeatable [checked: ACLI compile page]. Which property name carries a flag (for example for `-std=gnu++20`) is [assumed].

So the entry is:

```text
build/esp32s3-arduino/
  sketch/sketch.ino      generated: setup() and loop() call the runner (SH part 3, Arduino). Folder and main file carry one name [assumed].
  sketch/src/gen/        a copy of gen/
  sketch/src/app/        a copy of app/ (never edited here: build/ is never edited)
  libs/tpp/              a library folder: library.properties and src/ with a copy of the files that Link and firmware need
  libs/nanopb/           a library folder: the three nanopb sources and pb.h, copied from the nanopb checkout
  out/                   --build-path
  fw-build.json
```

**Why copies.** The Link component pulls its sources by path from the root of the checkout [checked: A2 section 1.3]. A sketch compiles only what is inside its folders (above). So the files must be inside. `fw` copies them at each build (the list is one data file in `boards/esp32s3/`) and says it did. A copy is never edited and is rewritten the next time. A symbolic link would work on a Mac and not on every computer [assumed].

**Vendor command:** `arduino-cli compile --fqbn esp32:esp32:esp32s3 --library libs/tpp --library libs/nanopb --build-path out --build-property "…" --output-dir out/bin sketch`. The flag names are on the page [checked: ACLI compile page]. The board name `esp32:esp32:esp32s3` is [assumed: from memory]. Link's C++ layer needs C++20, and "some ESP-IDF and Arduino toolchains default lower" [checked: SH part 2, citing lk:docs/api.md:2028]; so the flags carry the standard.

**Libraries of the owner.** `libraries:` in `firmware.yaml` names Arduino libraries (SH part 1). `fw check` looks for each with `arduino-cli lib list` [assumed]. A missing one stops the build with the install command printed. `fw` never runs `lib install`: that is a download. A project that lists a library is "Arduino only" and `fw check` says so.

**What the user must have.** `arduino-cli` (the pages are for 1.6), the Espressif board package `esp32:esp32` ("core" in Arduino's own words) installed in it (the install command is [assumed]; the core's page names the Board Manager route [checked: arduino-esp32 installing.html]), kiln or protoc, nanopb and a Python for its generator. **Not on this computer:** `arduino-cli` was not looked for [not checked].

**Not built, not checked today.** All of it. Also: whether an include root of `sketch/src/gen` is on the compiler's path (the pages list only library and core paths, so `-I` flags are probably needed [assumed]); the offsets at which the sketch's binaries must be written for flashing (E); the partition table of a sketch (arduino-esp32 picks one by board setting; the sketch's own file is [assumed]); the C++ standard of the core; the build time of a copy of hundreds of files.

**The slots of an Arduino build.** arduino-esp32 uses the same OTA partitions as ESP-IDF, and its prebuilt libraries set the rollback option [checked: UP 12.2]. `fw` would pass the same table as B.1. Whether arduino-esp32 accepts a table file from the sketch folder is [assumed], not read.

### B.3 Pico SDK with FreeRTOS (Pico 2 W)

**Entry.** CMake files that follow Link's example one for one [checked: rt:link/platforms/boards/pico2w/examples/serial/CMakeLists.txt:1-14]:

```text
build/pico2w-pico/
  project/CMakeLists.txt     cmake_minimum_required; FREERTOS_CONFIG_FILE_DIRECTORY; include pico_sdk_import.cmake;
                             include FreeRTOS_Kernel_import.cmake (port RP2350_ARM_NTZ); project(NAME C CXX ASM);
                             pico_sdk_init(); include tpp_link.cmake; include tpp_firmware.cmake;
                             add_executable(NAME ...); target_link_libraries(NAME tpp_firmware tpp_link FreeRTOS-Kernel-Heap4 pico_stdlib);
                             pico_add_extra_outputs(NAME)
  project/config/FreeRTOSConfig.h   from the board's piece (one CPU: configNUMBER_OF_CORES 1, PS decision 6)
  project/partitions.json    from the board's partitions.json.in and flash.yaml
  out/                       the CMake build folder
  fw-build.json
```

- The two include lines are Link's: `include("<repo>/link/platforms/boards/pico2w/tpp_link.cmake")` after `pico_sdk_init()` and after the FreeRTOS import [checked: rt:link/platforms/boards/pico2w/tpp_link.cmake:8-9]. `tpp_firmware.cmake` is the second, new, in `firmware/boards/pico2w/`. It adds `PICO_FLASH_ASSUME_CORE1_SAFE=1` (PS decision 6) and a link-time guard against `multicore_launch_core1` (PS).
- `FreeRTOSConfig.h` comes from the board's piece because Link's example one is for Link's tests: `configUSE_TICKLESS_IDLE 0` [checked: rt:link/platforms/boards/pico2w/examples/config/FreeRTOSConfig.h:12, 22, quoted in SH part 2].
- `pico_add_extra_outputs` is the SDK's macro for UF2 and other outputs [checked: SDK test/kitchen_sink/CMakeLists.txt:170, used there].
- The partition table is made by `picotool partition create` from a JSON file in the schema of picotool [checked: PT json/schemas/partition-table-schema.json: `unpartitioned`, `partitions` with `name`, `id`, `start`, `size`, `families`]. Sizes are in K there [checked: same file, pattern `^\d+(k|K)$`].

**Vendor command.** As Link's example says: `cmake -G Ninja -S project -B out -DPICO_BOARD=pico2_w -DPICO_SDK_PATH=… -DFREERTOS_KERNEL_PATH=… [-DPICO_TOOLCHAIN_PATH=…]`, then `cmake --build out` [checked: rt:link/platforms/boards/pico2w/examples/serial/CMakeLists.txt:2-3; build.sh, function `build`, which adds `-DCMAKE_MAKE_PROGRAM`, `-DPICO_GCC_TRIPLE`, `-DPython3_EXECUTABLE`].

**Picotool: a download that `fw` does not allow.** The SDK 2.3.1 asks for picotool 2.3.0 or newer. With none installed it fetches the source from git and builds it, unless `PICO_NO_PICOTOOL` is set [checked: SDK tools/CMakeLists.txt:146-180; tools/Findpicotool.cmake:29-32; src/cmake/on_device.cmake:79-80]. Link's own script sets `-DPICO_NO_PICOTOOL=1` and says no UF2 is made [checked: rt:link/platforms/boards/pico2w/build.sh:41 and its header]. So:

- `fw build` first runs `picotool version`. Found and at least 2.3.0: it runs CMake and the SDK finds it. Missing or older: it **stops** and prints where to get picotool [decision].
- `fw build --no-picotool` sets `-DPICO_NO_PICOTOOL=1`: an ELF, no UF2, no hashing or signing, for a size table or CI [checked: on_device.cmake:79-80]. Not for flashing.

**Radio licences.** UDP and Bluetooth on the Pico 2 W use the SDK's radio support code and BTstack. The SDK's licence for that code allows it on Pico W family boards only, and BTstack's own licence forbids commercial use without an agreement with its authors [checked: rt:link/platforms/boards/pico2w/tpp_link.cmake:2-4; rt:link/platforms/README.md, "Licences"]. `fw build` prints those two sentences when the build lists `udp` or `bluetooth` and does not ask the owner to accept anything [decision; FP, Rules, "do not accept a licence for me"].

**The flash map of the Pico 2 W** (4 MiB, the areas of the board's `flash.yaml`). The partition table is at the start; the slots follow; the small areas of the device are at the end, with BTstack's own bank among them. Partitions start at 0x2000 [checked: PT README, "partition info" example]. The store of PS was moved below BTstack's bank: its first place overlapped the bank, and `fw check` now refuses any overlap of two areas.

| area | offset | size | holds | mark |
|---|---|---|---|---|
| partition table | 0x0 | 0x2000 | the ROM's table | [checked: PT README example starts partitions at 0x2000] |
| slot A | 0x2000 | 0x1FB000 (2028 KiB) | image slot (UP 12.2, "Pico 2") | [estimate: arithmetic below] |
| slot B | 0x1FD000 | 0x1FB000 (2028 KiB) | image slot | [estimate] |
| identity | 0x3F8000 | 0x1000 | identity and calibration (part 8, 8.5) | decision |
| store | 0x3F9000 | 0x4000 | settings and the device's own state (PS) | decision |
| BTstack bank | 0x3FD000 | 0x2000 | the Bluetooth stack's own storage; `PICO_FLASH_BANK_STORAGE_OFFSET` is set to this offset | [checked: SDK pico_btstack/include/pico/btstack_flash_bank.h:18-29] |
| last sector | 0x3FF000 | 0x1000 | left free: the SDK keeps it for a workaround of the RP2350 erratum E10 | [checked: same lines] |

How the numbers come [estimate: arithmetic]: the area from 0x2000 to the identity sector at 0x3F8000 is 0x3F6000 bytes, 1014 sectors of 4096. Two equal slots are 507 sectors each, 0x1FB000 bytes, 2028 KiB. Slot A ends at 0x1FD000 where slot B starts; slot B ends at 0x3F8000. The picotool partition file lists A and B only; the rest is outside the partitions [assumed: how the schema's `unpartitioned` entry is written was not read]. The first draft's slots were 2036 KiB each; they are 8 KiB smaller each, to make room for the identity sector and to move the store below the bank.

The Pico's flash map is checked like the ESP's (B.1): the areas fit the flash size, none overlaps, slots and the store are on sector boundaries; `fw build` stops when the image does not fit a slot, and says by how many bytes [decision].

**What the user must have.** The Pico SDK 2.3.x and FreeRTOS-Kernel V11.3.3 (the port `RP2350_ARM_NTZ`), an Arm GNU compiler (`arm-none-eabi-gcc` or another triple), CMake, Ninja, Python 3, a host C compiler (for pioasm), and picotool 2.3.0 or newer [checked: rt:link/platforms/boards/pico2w/build.sh header; SDK tools/CMakeLists.txt:146]. **On this computer:** the SDK and the kernel are in `.toolchains/pico`; `picotool` is source only; `ninja` and an Arm compiler are not on `PATH` [measured, above]; the Zephyr SDK has `arm-zephyr-eabi`, which Link's script accepts as the triple [measured: `ls` of its `gnu` folder; checked: build.sh].

**Not built, not checked today.** Link's pico2w board compiles and links; nothing ran on a board [checked: rt:link/platforms/README.md:236-243]. The firmware include file, `FreeRTOSConfig.h`, the partition JSON, the flash map and the guard do not exist. Whether the ROM boots A/B as UP 12.2 says was not tried. A Pico 2 build has no signed update without OTP (UP, Open).

### B.4 Zephyr (later)

On paper only. Link has a Zephyr module with `zephyr/module.yml`, a `Kconfig` and a `CMakeLists.txt`; an application adds it with `ZEPHYR_EXTRA_MODULES` and `CONFIG_TPP_LINK=y` [checked: rt:link/platforms/zephyr/zephyr/module.yml; rt:link/platforms/boards/nrf52840dk/examples/serial/CMakeLists.txt:2-5]. The firmware module is the same shape, in `hw/zephyr/`, and the board's own pieces (`firmware.conf`, a devicetree overlay) are in `boards/NAME/`.

- **Entry:** `build/nrf52840dk-zephyr/project/CMakeLists.txt` with `set(EXTRA_CONF_FILE …)`, `list(APPEND ZEPHYR_EXTRA_MODULES …)` for both modules, `find_package(Zephyr REQUIRED HINTS $ENV{ZEPHYR_BASE})`, `project(NAME)`, `target_sources(app PRIVATE …)` [checked: the same Link example, lines 2-5]. A devicetree overlay and a Kconfig fragment are generated from `firmware.yaml` because bus and PWM pins are fixed at build time in Zephyr (SH part 2).
- **Vendor command:** `west build -b nrf52840dk/nrf52840 project` with `-d out` [checked: the board name and the form in the comment of rt:link/platforms/boards/nrf52840dk/examples/serial/CMakeLists.txt:1; `-d` is [assumed]].
- **User must have:** a Zephyr 4.x tree and its SDK, `west`, `dtc`, CMake, Ninja. **On this computer:** Zephyr 4.5.1 and SDK 1.0.1 are in `.toolchains/zephyr`, and a `west` is in `.toolchains/venv/bin`; it is not on `PATH` [measured].
- **Not checked:** the whole entry. A Zephyr board other than the nRF52840 DK needs a Link board folder first (SH part 2). No MCUboot is on this computer (UP 12.2).

### B.5 The four entries side by side

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| user installs | ESP-IDF 6.1 with its environment | arduino-cli, the esp32 core | Pico SDK, FreeRTOS-Kernel, Arm compiler, CMake, Ninja, picotool | Zephyr tree, SDK, west, dtc |
| vendor command | `idf.py -B out build` | `arduino-cli compile` | `cmake`, `cmake --build` | `west build` |
| Link has it | compiles only | **not built** | compiles only | compiles only (one board) |
| slots made by | custom table, `otadata` | the core's table [assumed] | `picotool partition create` | MCUboot (not on this computer) |
| built here | no | no | no | no |


---

## C. The command-line tool `fw`

**Decision.** `fw` is one Rust program with five commands. It lives in `tool/`. It is the only thing a user installs from this project. It runs vendor tools and reads files; it has no copy of a vendor's logic. Host tools are Rust [checked: the brief of this stage]; no Python of ours.

| command | what it does, in one line | what it never does |
|---|---|---|
| `fw new NAME [--board B] [--framework F]` | Copies the template into a new folder `NAME/`, fills `name`, the board, the framework and the pin of the tool in `firmware.yaml`, and writes `.gitignore`. | Overwrite a folder that exists. Run `git`. Build, download or open the network. |
| `fw build [--board B] [--framework F] [--release] [--no-picotool]` | Runs `fw check`, generates `gen/`, writes the build entry, runs the vendor command, writes `fw-build.json` and the size table (B). | Edit a file of the owner. Run a compiler itself. Download or install anything. Open a serial port. Change `link.lock` in a release build. |
| `fw flash [--port P] [--no-save] [--yes]` | The ten stages of E: build, find the board, read the chip, compare, save, write, watch. | Touch eFuses, secure boot or flash encryption. Write when the chip does not match the build. Write when the save failed. Guess between two boards. |
| `fw watch [--port P]` | Opens the board's console and prints it until the user stops it (E). | Write to the board. Run when two boards could be meant and `--port` is not given. |
| `fw check [--apply]` | Checks the tool pin (D), `firmware.yaml` and the layers (below) and prints every problem with its file and line. | Compile. Open the network or a port. Write anything unless `--apply` is given, and then only `firmware.yaml` (D). |

**What `fw check` checks.** Each row is an error unless it says "warning".

| check | what | source |
|---|---|---|
| format | `firmware:` is a version this tool builds; no unknown key; the pin (D) | D |
| board and framework | the board folder exists in the runtime checkout, has the framework's piece, and the transports listed work on that pair. A pair that Link only compiles is a warning ("compiles only, never run on a board"). A pair that does not exist (`arduino` on any board today, `nrf52840dk` with UDP) is an error | SH part 2; rt:link/platforms/README.md:236-256 [checked] |
| pins | the seven errors and the warning of SF part 9: a pin the board's table refuses or does not have, a pin wired twice, an output with no `safe`, a pin of Link's UART wired as something else, `needs_link` without `max_hold_ms` or `external_pull`, wake pins of mixed levels or not RTC pads, `pins: open` in a release build | SF part 9 "Checked twice" [checked] |
| pin not known | a part whose `pin:` is `unknown` is an error: "set the pin from your board's schematic". Nothing is guessed: the pin of the LED of the first board is not known, and no text of this design gives a number for it as a fact (the pin 2 of the sketch is its simulated chip's) [decision] | the lead's ruling of 27 December; `examples/blink/firmware.yaml` says `pin: unknown` |
| development switches | `dev_open_radio: true` and `dev_identity: true` are errors in a release build and a warning line in a development build (UP 13.3; part 8, 8.3). The memory transport in `transports` is an error in a release build (UP 13.2) | UP 13 [checked]; `dev_identity` in a release build: [decision] |
| settings | the block `settings:` has a default for every field of the product's `Settings`, in the range of the proto, and no unknown field (part 8, 8.2) | part 8 |
| power | the block `power:`: `link` is `on_demand` or `standing`; the four numbers are above 0; `link_backoff_max_s` is not below `link_backoff_s` [proposal: the keys are proposals, A.3] | part 10 (power.md) |
| libraries | `libraries:` present means "Arduino only": the framework must be `arduino`, else error; and each library must be installed (B.2) | SH part 1 [checked] |
| flash areas | the areas of the board's `flash.yaml` (boot loader, slots, settings store, identity, the Bluetooth stack's own storage) do not overlap and fit the flash size | B.1, B.3 [decision] |
| layers | check (a), the include check, and check (b), the macro check, of SH part 1, on `app/` and `parts/`, with the rules of `layers.txt` | SH part 1 [checked: first form exists as a sketch] |
| lock | `link.lock` is present and has the two standard rows first (UP 12.6) | proto/link.lock [checked] |

Checks (c) and (d) of SH part 1 (a link check; the same sources compiled for every build) are CI of runtime-cpp and of the examples. `fw check` does not run them. A project's CI can run `fw build` for each of its builds; that is check (d) for one project.

**What `fw` calls, and only that.** Each vendor call is built from a list in the tool: the vendor program, the subcommand and the options that are allowed. Anything outside the list cannot be built by the tool [decision]. The list is the answer to "never touches eFuses" and is in E. The tool's tests scan its own source for the words of the banned list and fail on a hit [proposal; not written].

**Where it runs.** `fw` runs on the computer, in the project folder. It needs no network, writes only under `gen/`, `build/` and (with `--apply`) `firmware.yaml`, and reads vendor tools from `PATH` and from the vendors' own variables (B).

**Rejected.** Making `fw` a Python or shell script that wraps the vendors.

**Why.** The rule of the project is that host tools are Rust and that no Python is ours. A Rust program has one file to install, one version to pin (D), and tests on the computer. A shell script cannot be tested on the computer the way it must be (a fake board, a fake `esptool`). The cost is that the tool reads vendor output as text (E), which is brittle; the tool then pins the vendor versions it was tried with and says so when the output is not what it knows.

---

## D. How a project stays current

**Decision.** The template is thin: `firmware.yaml`, `proto/`, `app/` and the standard `link.lock`. The rest is regenerated, or pinned by version. A project pins **one** thing: the version of `fw`. The tool carries the rest: which runtime-cpp commit it was tried with, which version of the standard protos, which Link plugin.

```yaml
firmware: v1          # the format of this file, and the application API (SH part 5). A change that breaks what the owner writes is v2.
fw: 0.1.0             # the fw that made this project, or last moved it with fw check --apply. Written by fw. Not edited by hand.
name: blink
...
```

(The key `fw:` is new and is the name decided for it. Blink's example has `firmware: v1` and no `fw:` line yet [checked: examples/blink/firmware.yaml:2].)

| what | how it stays current | pinned by |
|---|---|---|
| `gen/` | regenerated at every `fw build` | the tool's version |
| the runtime (Link and firmware) | the tool names the runtime-cpp commit it was tried with, in its copy of the pair file `compat.yaml` (part 14); `fw build` compares it with the checkout and stops on a difference (B). The generated code and the runtime must agree, so this commit is the tool's, not the project's. The plugin and the library also check the API number `TPP_FW_API` (part 14) [decision] | the tool's version |
| the standard protos | unpacked from the tool into `gen/protos/` at every build. They only grow, by members of four oneofs; the two rows of the Link table, their names and message names never change [checked: proto/README.md, "The hash of a row covers…"]. So **`link.lock` never needs a change when the tool is newer.** | the tool's version |
| `link.lock` | never regenerated, only appended by the Link plugin | the owner's repository |
| the Link plugin, nanopb, kiln | what the tool was tried with; `fw check` prints a warning when the installed one differs | the tool's version |
| `firmware.yaml`, `proto/`, `app/` | the owner's own | the owner |
| the template | copied once by `fw new`. A newer template does not change an existing project. | none |

**What `fw` does when the project's pin is older than the tool.** The format `firmware:` is the compatibility line.

| the project | the tool | what `fw build` does | what `fw check` does |
|---|---|---|---|
| same format, same `fw:` | | builds | says nothing |
| same format, `fw:` older | newer | **builds**, with the tool's generator and the tool's runtime commit, and prints one line: "this project was made with fw 0.1.0; this is fw 0.2.0; run fw check". It does not change the pin. | lists what moving to this tool changes (the notes of each version between, kept in the tool), and with `--apply` writes `fw:` and any change to `firmware.yaml`. It shows changes to `app/` and `proto/` and **never makes them** |
| same format, `fw:` **newer** than the tool | older | **stops** (exit 2): "this project needs fw 0.3.0 or newer" | the same message |
| format older than the tool's oldest | newer | **stops** (exit 2) with the changes, or says which older `fw` still builds it | prints the changes |
| format newer than the tool | older | **stops**: the tool is too old | the same message |

- The pin is changed only by `fw check --apply`, so the project's history shows the day the owner moved.
- A project is rebuilt exactly by installing the `fw` named in its pin and the runtime commit in its `fw-build.json`. `fw-build.json` is the record (B). Installing an old `fw` is a download, so it is the owner's act.
- **What the tool never does on its own:** change `proto/`, `app/` or `link.lock`; move the checkout of runtime-cpp; install a newer `fw`.

**Open (the runtime pin of runtime-cpp today).** runtime-cpp pins link at a commit in its own `MODULE.bazel` as a dev dependency, and nothing fails when that pin falls behind: the pin `403cb23` is 5 commits behind link `60d1346` [checked: A2 section 1.5, measured there with `git rev-list --count`]. No version number ties the two repositories; both are 0.0.0 [checked: A2 section 1.5]. So "a runtime commit that the tool was tried with" is the only tie there is, and the tool's table of commits is a hand-kept list until the capability has a version of its own. **Open:** a version constant or a tag for `runtime-cpp/firmware` that `fw` can compare.

**Rejected.** A project that names a runtime-cpp commit and a standard-protos version of its own, next to the tool's.

**Why.** Three numbers that must agree can disagree. The generated code, the runtime and the standard protos move together; the tool is the one thing that knows which belong together. One pin is enough to rebuild a release, and the record in `fw-build.json` names the rest.

---

## E. Flashing in one command

**Decision.** `fw flash` is one command for every board and framework. ("Port" in this part means the computer's serial port, never Link's port.) It does what the owner asked [checked: FP, "Flashing"]: find the board; check that the chip is the one the firmware was built for, and show both before writing; save the board's contents to a file first, unless told not to, and stop if the save fails; never change eFuses, secure boot or flash encryption; say in plain words what to do when no board is found; then watch the log. "An empty chip has no radio firmware, so the first flash goes over USB. After that, updates can go over Link" [checked: FP, "Flashing"]. `fw flash` is the USB way. It never uses Link.

**The ten stages.** Each stage stops the command when it fails, and nothing after it runs. Nothing is written to the board before stage 7.

| # | stage | what `fw` does |
|---|---|---|
| 1 | the build | Run `fw build` for the board and framework if there is no build or a source is newer (this is why the owner's "one command: build, flash, and watch the log" is one command, [checked: FP, "Flashing"]); then read `build/BOARD-FRAMEWORK/fw-build.json`: chip, flash size, release or development, image. A failed build stops here. |
| 2 | find the board | Ask the vendor tool for one board (below). Two boards: stop, ask for `--port`. None: print the plain words (below) and stop. |
| 3 | read the chip | The chip type, its revision and its flash size, from the vendor tool. |
| 4 | security | Secure boot or flash encryption **on**: stop. They are never changed and never worked around. |
| 5 | compare and show | Chip and flash size of the board against those of the build, side by side. A difference in chip or flash size: **stop, with no option to go on.** A match: ask "Write? [y/N]" on a terminal. `--yes` answers the question, never the comparison. Without a terminal and without `--yes`: stop. |
| 6 | save | Read the whole flash into `build/backup/` (below). Failure of any kind (no space, the port lost, a short file): stop. `--no-save` skips this one stage. |
| 7 | write | The vendor tool writes the image and verifies it. |
| 8 | restart | The board restarts into the new firmware. |
| 9 | watch | `fw watch` (below). |
| 10 | report | One line: what was written, the file of the backup, the time. |

**What the display looks like** (the layout of the lines, not output of a run):

```text
                     the board                          the build
chip                 ESP32-S3 (revision v0.2)           esp32s3
flash                8MB                                8MB
secure boot          disabled                           (never changed)
flash encryption     disabled                           (never changed)
build                development, blink, 2026-12-27     (the image to write)
save to              build/backup/<mac>-<date>.bin, 8 MiB, about 91 s at 921600 baud
Write? [y/N]
```

**One honest limit of stage 5.** A chip is not a board. Two boards with the same chip and the same flash size look the same to every vendor tool: any ESP32-S3 board with 8 MB, any RP2350 with 4 MB. The comparison catches the wrong chip and the wrong flash size. It cannot catch the wrong board, and the display says "chip and flash match; the board itself cannot be read" [decision]. The Pico 2 and the Pico 2 W have the same chip, and both have 4 MB [checked: SDK src/boards/include/boards/pico2_w.h:77 for the W; the plain Pico 2 is [assumed]].

### E.1 The vendor tool and command behind each stage

**ESP32-S3: esptool (and `idf.py` for the write and the log).**

| # | command | what it gives | mark |
|---|---|---|---|
| 2 | `esptool flash-id` with no `--port` | esptool lists the serial ports and tries each until it finds an Espressif device [checked: ET basic-options.html]. The tool name is `esptool`, or `python -m esptool` [checked: ET installation.html]. To list ports itself and to refuse two boards, `fw` lists the names it expects (`/dev/cu.usb*` on a Mac, `/dev/ttyACM*` and `/dev/ttyUSB*` on Linux) and runs esptool once for each with `--port`. The Mac and Linux names for the S3's own USB port are on the IDF page [checked: IDF usb-serial-jtag-console.html]; the others are [assumed]. | `esptool` **is not on this computer**; its source was read |
| 3 | the same call | On connecting esptool prints `Chip type:` with the description and revision, `Features:`, `Crystal frequency:` [checked: ES __init__.py:572-578]; `flash-id` prints `Manufacturer`, `Device` and `Detected flash size` [checked: ES cmds.py:2451-2454; ET basic-commands.html: "Manufacturer: e0", "Device: 4016", "Detected flash size: 4MB"] | |
| 4 | `esptool --port P get-security-info` | prints `Secure Boot: Enabled` or `Disabled` and `Flash Encryption: Enabled` or `Disabled` [checked: ES cmds.py:2763-2791]. In Secure Download Mode the connect line reads "in Secure Download Mode" [checked: ES __init__.py:572]; `fw` stops on that too, because flash cannot be read there. The command is on the advanced-commands page, spelled `get_security_info` there and `get-security-info` on the basic page [checked: ET advanced-commands.html, basic-commands.html]. | |
| 6 | `esptool --port P -b 921600 read-flash 0 SIZE FILE` | SIZE is the flash size found in stage 3, in bytes. The page shows `read-flash 0 0x200000 flash_contents.bin` and says the size may be `ALL` [checked: ET basic-commands.html]. The initial connection is at 115200 and a higher baud applies to the transfer [checked: ET basic-options.html]. When it ends esptool prints the bytes, the seconds and the kbit/s [checked: ES cmds.py:2501-2570]. `fw` then checks that the file has exactly SIZE bytes, and computes its SHA-256 [decision]. Whether the read is checked against a hash inside esptool is [assumed]. | |
| 7 | `idf.py -B build/esp32s3-esp-idf/out -p P flash` | writes the bootloader, the table and the image at the offsets that ESP-IDF's build knows. `idf.py flash` builds first if needed [checked: IDF idf-py.html]; it has nothing to build because stage 1 ran `fw build`. That it verifies what it wrote is [assumed]. For an Arduino build the write is `esptool write-flash` with offsets that are not read yet (B.2). | |
| 8 | the restart | esptool resets the chip after writing (its `--after` default) [assumed]. | |
| 9 | `idf.py -p P monitor` | the console. `monitor` is named only in a combined example on the page [checked: IDF idf-py.html]; what it decodes (panics) is [assumed]. | |

**Pico 2 W: picotool and the BOOTSEL drive.** The board is found by USB, not by a serial port. In BOOTSEL mode the board is a USB device that picotool talks to, and also a drive that the computer mounts [checked: RPI; PT README, "-F ... without the USB drive mounted"].

| # | command | what it gives | mark |
|---|---|---|---|
| 2 | `picotool info -d` | lists devices in BOOTSEL mode; no flag selects, so with two boards `fw` stops and asks for `--ser` or `--bus` and `--address` [checked: PT README, "info" options]. A board that is running but not in BOOTSEL mode is found only with `-f`, which reboots a board that runs code with the SDK's USB stdio support [checked: PT README, "info", `-f`]. `fw` never adds `-f` by itself: it would restart a board someone is using. | picotool **not installed here**; its source was read |
| 3 | the same call | `-d` prints `type` (the chip), `package`, `chipid`, `available cpus`, `secure boot`, `debug enable` and `flash size` [checked: PT main.cpp:4114-4240]. | |
| 4 | the same call | `secure boot` is `1` when the OTP says so: **stop** [checked: PT main.cpp:4182-4184]. Whether the board's OTP asks for an encrypted image is not in that output: **Open**. `fw` calls no `picotool otp` subcommand that writes. | |
| 5 | `picotool info -a build/pico2w-pico/out/NAME.elf` | prints `target chip` of the image [checked: PT main.cpp:3697]. Compared with `type` of stage 3. | |
| 6 | `picotool save -a -v FILE.bin` | `-a` saves all of the flash; `-v` verifies what was saved [checked: PT README, "save"]. The type is chosen by `-t` or the extension: `uf2`, `elf` or `bin` [checked: same]. `fw` then checks the size is the flash size of stage 3. | |
| 7 | `picotool load -v build/pico2w-pico/out/NAME.elf` | writes the image into its partition, and `-v` verifies [checked: PT README, "load": it writes to the partition of its family unless `--ignore-partitions` is given]. A first flash of our layout must write the partition table first: `picotool partition create` makes a UF2 of the table, `picotool uf2 combine` joins files, `picotool load -x` loads a combined file [checked: PT README, "partition create" and the combine example]. When `picotool partition info` shows a table different from the build's, `fw` says so and writes the table first. Not tried. | |
| 8 | `picotool reboot -a` | reboots into the application [checked: PT README, "reboot", `-a`]. | |
| 9 | the console | picotool reads no log [checked: PT README, synopsis: no such command]. See `fw watch` below. | |

**The BOOTSEL drive is not used by `fw`.** Copying a UF2 file onto the drive is the Raspberry Pi way: the drive is named `RP2350` on a Pico 2, and the board restarts when the copy ends [checked: RPI]. A copy cannot save the board's contents, cannot compare the chip and cannot verify. So `fw flash` does not use it. The README tells a user without picotool how to do it by hand, and says that this skips stages 3 to 6 [decision].

**The vendor tools `fw` is allowed to call** (the allow-list of C; anything else is not built):

| vendor program | allowed | never |
|---|---|---|
| `esptool` | `flash-id`, `get-security-info`, `read-flash`, `read-mac` | `write-flash` is not called by `fw` itself (`idf.py flash` does the write). `erase-flash`, `erase-region`, `--force`, `--erase-all`: never. |
| `idf.py` | `build`, `flash`, `monitor` | any command of the eFuse or secure groups |
| `espefuse`, `espsecure` | **nothing**. `fw` never starts them. They are the programs that burn eFuses [checked: ET espefuse/index.html: "burn-efuse", "burn-key"…] | |
| `picotool` | `version`, `info`, `save`, `load`, `verify`, `reboot`, `partition info`, `partition create`, `uf2 combine` | `otp set`, `otp load`, `otp permissions`, `otp white-label`, `seal`, `encrypt`, `erase`: never [checked: PT README for the names] |
| `arduino-cli` | `compile`, `lib list` | `lib install`, `core install`, `upload` |
| `cmake`, `west` | the build, with the arguments of B | any fetch option |

esptool itself refuses to erase or write when it finds Secure Boot or flash encryption, unless `--force` is passed [checked: ET basic-commands.html for erase; ES cmds.py:2271-2306]. That is a second wall; the first is that `fw` stops at stage 4.

### E.2 When no board is found

The text `fw` prints, in plain words. Each line is a thing a person can do.

```text
No ESP32 board was found on any serial port.
  1. Is the cable plugged into the board and the computer? Use a cable that carries data;
     a poor cable is a known cause of failures.
  2. Some boards have two USB sockets. Use the one the board's guide names for programming.
  3. Is another program holding the port (a serial monitor, another fw)? Close it.
  4. On Linux: is your user in the group dialout (or uucp)?
  5. Put the board in download mode by hand: hold BOOT, press and release RESET (EN),
     then let go of BOOT. Run fw flash again.
  6. The board may be asleep, or its firmware may use the USB pins: the USB port then
     disappears. Do stage 5.
```

```text
No Raspberry Pi board in BOOTSEL mode was found.
  1. Unplug the cable. Hold the BOOTSEL button on the board. Plug the cable in while you
     hold it. Let go. A drive named RP2350 should appear.
  2. Is it a data cable? Is it plugged into the computer, not a charger?
  3. Is picotool installed? (fw checks this first.)
  4. On Linux picotool may need a udev rule; the picotool folder has one.
```

Sources: the esptool troubleshooting page lists the port, the permissions (`dialout` or `uucp`), the cable and the manual BOOT and EN sequence [checked: ET troubleshooting.html; ET boot-mode-selection.html: "hold the Boot button, which is connected to GPIO0, and press the EN button"]. The page does not say when to release BOOT; "let go after the reset" is [assumed]. The S3's USB port disappears when the application uses the USB pins or the chip is in deep sleep [checked: IDF usb-serial-jtag-console.html]. The S3's USB Serial/JTAG controller can start download mode by itself, so a button is usually not needed [checked: same page]. "Two sockets" is [assumed: from memory of the DevKit boards; the board is not known]. The BOOTSEL button, "hold it while you connect the cable" and the drive name are on the Raspberry Pi page [checked: RPI]. That page also places the button "under the USB port on the left side" of the board it shows, which is the Debug Probe, so the text above does not say where the button is [checked: RPI]. The udev folder exists in picotool [checked: listing of the picotool folder]; what it does is [assumed].

### E.3 The save

- **Where:** `build/backup/<id>-<date>.bin` in the project. ESP: `<id>` is the MAC; Pico: the `chipid`. [assumed for the MAC: esptool prints it on connect; `read-mac` exists [checked: ET basic-commands.html]].
- **What it holds:** the whole flash. So it holds what UP 13.5 lists: the owner flag, settings, the Wi-Fi password, bonding keys, later Link's key. **A backup is a clone of the device and a secret.** It is mode 0600, `.gitignore` names `build/`, and `fw flash` prints that line once.
- **What it is for:** to put the board back as it was (`esptool write-flash 0 FILE` and `picotool load` do that; `fw` has no restore command, because a restore is a write that skips the comparison), and to read the old partition table: on the ESP the table is at 0x8000 [checked: IDF partition-tables.html]. If the table of the build differs from the one in the backup, `fw flash` says "the layout changes; identity and settings of the old layout will not be found by the new firmware; the backup keeps them" [decision].
- **If the save fails:** stop. Nothing was written. The file that was started is left and named, so a person can look at it.
- **Time.** Arithmetic, no measurement. A byte is 10 bits on a serial line (8N1) [estimate: standard framing].

| board | flash | line rate | time at the line rate (a floor) |
|---|---|---|---|
| ESP32-S3, 921,600 baud | 4 MiB | 92,160 B/s | 4,194,304 / 92,160 = **45.5 s** [estimate] |
| | 8 MiB | | **91 s** [estimate] |
| | 16 MiB | | **182 s**, about 3 minutes [estimate] |
| ESP32-S3, 115,200 baud (the default) | 4 MiB | 11,520 B/s | **364 s**, 6 minutes [estimate] |
| | 8 MiB / 16 MiB | | **728 s** / **1,456 s**, 12 and 24 minutes [estimate] |
| Pico 2 W, picotool over USB | 4 MiB | not known | **a few seconds to about a minute** [estimate: USB full speed is at most 12 Mbit/s [assumed: not read], so 3 s is the floor for 4 MiB; a real tool is slower; `-v` adds a second pass [assumed]]. |

A real run is slower than the line rate. The S3's own USB port does not run at a serial baud rate, and what it gives is not known [assumed]. esptool prints the real speed when it ends [checked: ES cmds.py:2501-2570]. `fw` prints the floor before it starts and the real time after. **Nothing was measured: no board was opened.** The flash size of the owner's S3 board is not known (D, "first board").

### E.4 `fw watch`

- **ESP-IDF:** `idf.py -p P monitor` [checked: IDF idf-py.html, a combined example]. `fw watch` needs a terminal for it [assumed].
- **Pico:** the log is the SDK's stdio. Where it goes is a build option: USB (appears as a serial port) or a UART on pins [assumed: standard Pico SDK behaviour; stdio was seen only as `stdio_uart.c` in SF part 9]. Link's own serial transport on the Pico is UART1 on GP4 and GP5, and the SDK console is UART0 [checked: SF part 9, citing rt:link/platforms/boards/pico2w/board_config.h and SDK stdio_uart.c:25-44]. `fw watch` for the Pico reads the serial port that appears when the build has USB stdio on, at 115200 baud [assumed], and prints lines. It has no decoding. **Open:** whether the first Pico build turns USB stdio on.
- This console is the framework's text output. It is **not** the log ring of SF part 11; the ring is read over Link by a command (part 7).
- Never writes to the board.

### What `fw flash` never does

1. Never touches eFuses, OTP, secure boot or flash encryption: no `espefuse`, no `espsecure`, no `picotool otp` that writes, no `seal`, no `encrypt`. A chip that has them on stops the command at stage 4.
2. Never writes when the chip or flash size differs from the build.
3. Never writes when the save failed, unless `--no-save` was given.
4. Never erases the whole chip. The write replaces the regions of the image, and ESP-IDF's `flash` does not erase the rest [assumed: the `idf.py` page does not say].
5. Never guesses between two boards.
6. Never uses `--force`.
7. Never runs from a build that is not for this board: it reads `fw-build.json`.
8. Never flashes in a test: the tool's tests use a fake `esptool` and a fake `picotool` [proposal].
9. Never opens a serial port in any other command than `flash` and `watch`.

**Rejected.** (for E) A copy of esptool's protocol written in Rust, so that `fw` opens the serial port itself.

**Why.** esptool is the vendor's tool, kept current for new chips and flash chips, and it already refuses to write over Secure Boot or flash encryption. A protocol of our own would be a second implementation to keep current for each chip, and a bug in it could write wrongly. The cost is that `fw` reads text that esptool prints and its exit codes, which the scripting page does not document [checked: ET scripting.html: "doesn't document esptool's exit codes"]. So `fw` treats any failure it does not know as a stop, never as a success.

---

## Rejected

**A build system of our own in place of each framework's:** one CMake, one set of rules that compiles every file and writes a flash image for every board. (Chosen by the lead. Smaller rejections are inside A, C and E.)

## Why

- A framework's build does more than compile: bootloader, partition table, image header, linker scripts, signing, Kconfig or sdkconfig, devicetree. A build of ours would copy each of those and follow each vendor's releases, four times over.
- Link already works the vendors' way and has met the details: a component whose CMake file ESP-IDF reads once without the configuration, a CMake include after `pico_sdk_init()` and the FreeRTOS import, a module with Kconfig [checked: rt:link/platforms/boards/esp32s3/tpp_link/CMakeLists.txt:7; rt:link/platforms/boards/pico2w/tpp_link.cmake:7-9; rt:link/platforms/zephyr/zephyr/module.yml]. A project that already builds with a framework can add our pieces to its own build with the same lines.
- A person who knows ESP-IDF can read and fix what `fw` wrote, and the vendors' own error messages and documentation apply as they are.
- One command for flashing needs the vendors' tools anyway: esptool and picotool know the chips. The tool's work is the care around them: find, compare, save, never burn.
- The cost: the tool has four entry writers, and each framework's quirks reach the tool. The picotool fetch of the Pico SDK is one that was found while reading.

## Open

**Decided since the first draft** (rulings of 27 December): the Pico store and BTstack's bank no longer overlap (B.3: the flash map, with the identity sector and the store below the bank); each board folder has a flash map and `fw check` refuses overlaps; the layer rules file is `firmware/layers.txt`; the key is `fw:`; the pair file is `compat.yaml` and the number `TPP_FW_API`; `parts/`, `test/` and `link.yaml` are in a project; the nanopb files of the standard protos are committed in `runtime-cpp/firmware/gen/`; the plugin parameters are `wiring=`, `contract=` and `runtime=`; the LED pin is not known.

1. **A new member needs two lines outside its folder** (A.2): `tools/members.txt` (given) and the `HeaderFilterRegex` of `.clang-tidy` (not given: `hw` and `boards` are not covered). Listed for the Link session in LINK-NEEDS entry 11.
2. **Names not in the lead's list, proposed:** `--release`, `--no-picotool`, `--apply`, `--no-save`, `--yes`, `--port`; `build/backup/`; `fw-build.json`; `pins.yaml`, `flash.yaml`, `partitions.csv.in`, `partitions.json.in` in a board folder; `tpp_firmware` (component) and `tpp_firmware.cmake`, named after Link's `tpp_link`.
3. **The owner's "one command" and the lead's five commands.** The owner asks for one command that builds, flashes and watches [checked: FP, "Flashing"]. `fw flash` does all three (its stage 1 runs `fw build` when needed, and it ends in the log). `fw build` and `fw watch` stay for when only one is wanted. This reads the lead's list and the owner's wish together; it is not a contradiction, and it is stated here so that nobody reads "flash" as "write only".
4. **Where the generated code of the standard protos lives for the Kotlin client** (A.2). The C and C++ side is decided (committed in `runtime-cpp/firmware/gen/`). The Kotlin client needs its own; which repository holds the generated Kotlin is not decided here.
5. **Include paths for generation.** The sketch's `generate.sh` finds `google/api` and `buf/validate` protos in folders of two other repositories of this checkout [checked: design/blink/generate.sh:10-11]. A user's machine has neither. Whether kiln brings them, or the tool carries them in `gen/protos/`, is not settled. The Link plugin, nanopb and protoc were run by the sketch; none was run for this part.
6. **esptool is read as text.** Its exit codes are not documented [checked: ET scripting.html]. Its messages were read in the source of v5.7.0, not run. The tool must pin an esptool version range and treat any output it does not know as a stop (C, E).
7. **Pico: encrypted boot is not shown by `picotool info -d`** (E.1, stage 4): only `secure boot` is. Whether to read the OTP row for it is open. A first flash of the partition table has not been tried (E.1, stage 7). The log route of the Pico (USB stdio or UART) is not decided (E.4).
8. **Arduino:** nothing can be linked while Link has no Arduino build (B.2; LINK-NEEDS entry 7). The folder and library layout, the build property that carries the C++ standard, the board string and the flash offsets are [assumed].
9. **Flash size of the S3 board** is not known; the partition table of B.1 is for 4 MiB and every size in it is an [estimate]. No image size has been measured.
10. **Signing key.** How a path to the signing key reaches the build without entering `firmware.yaml` is not decided (B.1). Pico 2 has no signed update until the owner chooses (UP, 12.2 and Open).
11. **The template and a pin that is not known.** `pin: unknown` is an error in `fw check` (C), and Blink's example now says `pin: unknown` [checked: examples/blink/firmware.yaml:12]. So a fresh project does not build until the owner sets the pin. How the template makes the first blink easy without a guessed number is not decided.
12. **ESP32-C6** has no firmware board folder until Link has a board for it (A.2; LINK-NEEDS entry 7). The owner lists the C6 as a second board [checked: FP, "Boards and frameworks"].
13. **Runtime version tie** (section D, Open): no version links runtime-cpp and its users. Asked of Link (LINK-NEEDS entry 10).
14. **Files over 200 lines.** The pin table of a board is a hand-written YAML file and the line limit scans `.yaml` [checked: A2 section 1.4]. One line for each pin keeps `pins.yaml` near 60 lines for the S3 [estimate]; a longer one is split.
15. **Where `deep_sleep_min_ms` is written** (in `flash.yaml` of the board, or in `power:` of `firmware.yaml`) and the names of the power keys (A.3) are open; nothing reads them.

## Not checked

- **Nothing ran on a board, nothing was built, no port was opened.** The tool `fw`, the capability `firmware`, the plugin and every build entry and board file named here do not exist yet.
- No vendor command was run. esptool, `idf.py`, picotool, `west`, `arduino-cli`, Ninja and an Arm compiler are not on this computer's `PATH` [measured]. picotool and the SDK are on disk as source; the Zephyr SDK and the SDK of the Pico are there but were not run.
- The vendor pages were read through a summarising fetch tool, so a quote is its reading (list at the top). The page `build-system.html` of ESP-IDF and the page `api-guides/tools/idf-monitor` were not read (the first answered with an error). The Arduino library specification page was not read. The Raspberry Pi page was read for BOOTSEL and the drive only. Datasheets: none.
- esptool v5.7.0 was read as source for its printed lines and its security info. The picotool source on disk is of an unread version.
- Every number in E.3 is arithmetic, not a measurement. The partition sizes are guesses. The Pico slot sizes are arithmetic on a 4 MiB flash.
- Whether generated files are the same bytes at every run (A.3, `gen/` not committed) was not tested: no generator was run.
- What the owner's real S3 board is, which USB socket it has, and its flash size.
- Marked [assumed] in the text: names of ESP-IDF `sdkconfig` symbols, `idf.py` taking `-D`, esptool's reset after write and its checking of what it wrote, the Arduino board string and library layout, how the Arduino core takes a partition file, the USB speed of the RP2350, the MAC line of esptool's connect output, the name of `picotool`'s udev rule's effect, and the Pico 2's flash size.

## What this part asks of the other parts

- **Part 9 (SF):** its two open points on part 15 are closed here: the board's pin table is `firmware/boards/NAME/pins.yaml`; a release build is `fw build --release`.
- **Part 12 (UP):** the layout is chosen here (B.1, B.3): two app slots, two NVS partitions `nvs` and `ident` on the ESP, and on the Pico the slots, an identity sector and the store of PS, below BTstack's bank.
- **Part 14:** the build check is `fw check`. It uses the reader of `firmware.yaml` that the plugin of part 14 shares (part 14, D1), so there is one reader. SF part 9 now says so.
- **Part 8:** the partition names `nvs` and `ident` and the Pico's identity sector are the ones of part 8, 8.5.
- **power.md (part 10):** the build value `deep_sleep_min_ms` is one for each chip; where it is written in `flash.yaml` or `firmware.yaml` is not decided here. The keys `link`, `link_wait_s`, `link_quiet_ms`, `link_backoff_s` and `link_backoff_max_s` of the block `power:` are proposed in A.3.
