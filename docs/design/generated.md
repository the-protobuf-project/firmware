# Firmware: design, part 14

**Status:** draft, step 3 (Depth). Part 14 of the design: which repository holds what (a new rule of the owner), what is generated in a finished project, and protoc-gen-firmware. Parts 1 to 6 are in [shape.md](shape.md), power is [power.md](power.md), and [design.md](../design.md) is the index. The parking sensor's count is in [parking.md](parking.md). The first draft was changed to agree with the lead's rulings of 27 December: the committed nanopb files of the standard protos, the key `fw:`, the plugin parameters, `link.yaml`, `parts/` and `test/`.

**Nothing here has run on a board.** "Compiled" is not "tested". "Ran on this computer" is not "ran on a board". This file has no code of its own: it is design. The plugin is not written; two small probes were run (G2 below).

**What was read.** Parts 1 and 5 and "Blink, all the way through" of shape.md. The sketch `design/blink` and the example `examples/blink`. `proto/README.md` and `design/prefix/README.md`. Link and runtime-cpp as read-only snapshots: link at `60d1346` (short name lk:) and runtime-cpp at `ae96e81` (rt:). kiln at v0.4.5 (the repository) and 0.3.0 (installed). Lines of lk: and rt: that only the scouts of this step opened are marked "scout".

| short | meaning |
|---|---|
| SK, EX | `design/blink`, `examples/blink` |
| PR, PX | `proto/README.md`, `design/prefix/README.md` |
| SF | [safety-and-faults.md](safety-and-faults.md), parts 9 and 11 |
| G1 | a run made for this part: protoc 37.0 with protoc-gen-link built offline from link `60d1346` (`target=cpp+nanopb+contract`, `api=service`, `role=device`, `lock_mode=update` from `proto/link.lock`, `proto/link.yaml` lines plus `table: blink`) over the nine standard protos and `blink.proto`. Then nanopb 0.4.9.3 over the same ten files. Counts are `wc -l` of the output. Nothing was written outside the scratch folder. |
| G2 | a probe plugin made from `kiln plugin new firmware --lang=rust` (kiln-abi 0.3.0): it reads the file named by the parameter `wiring=firmware.yaml`. Run under protoc 37.0, buf 1.76.0 and kiln 0.3.0. |

---

## 14.1 Which repository holds what

![Which repository holds what](../assets/repositories.svg)

**Decision.** All shared runtime code lives in the runtime repositories, as Link's does. The firmware repository holds no runtime code. A capability folder `firmware` is added to runtime-cpp beside `link`. It depends on `link` (the os layer, the error codes, the Connection). `link` never depends on it. **The library builds and is tested alone in runtime-cpp**, with no project and no generator: the nanopb files of the standard protos are committed there (below).

### Every kind of file

| kind of file | repository | folder |
|---|---|---|
| hw header: the hardware functions, C | runtime-cpp | `firmware/include/tpp/hw.h` |
| firmware library: runner, application base support, parts, settings, the decider, C++ | runtime-cpp | `firmware/include/tpp/firmware.hpp`, `firmware/include/tpp/firmware/*.hpp` |
| runner, life states, standard device service, settings, log, health | runtime-cpp | `firmware/src/` |
| hw implementations | runtime-cpp | `firmware/hw/{esp-idf,arduino,pico,zephyr,sim}/` |
| a board's pin table and build pieces | runtime-cpp | `firmware/boards/NAME/` (NAME as in `link/platforms/boards`) |
| the nanopb files of `tpp/firmware/v1` (the standard protos; the same for every project) | runtime-cpp | `firmware/gen/`, committed. Made by a script from the firmware repository's `proto/` at the commit named in `compat.yaml`; CI of the firmware repository regenerates them and compares them byte for byte |
| tests and examples of the library | runtime-cpp | `firmware/tests`, `firmware/examples` |
| facts for the generic checks | runtime-cpp | `firmware/checks.conf`; new: `firmware/layers.txt` (below) |
| build entries, member line | runtime-cpp | `firmware/BUILD.bazel`, `firmware/CMakeLists.txt`, `firmware/README.md`; one line in `tools/members.txt` |
| typed client of `tpp.firmware.v1.Device` | runtime-kotlin | `firmware/` (a Link runtime exists in Kotlin today) |
| the same client | runtime-go, runtime-rs | `firmware/` each, only when a Link runtime exists there. None does [checked by scout: no Link file on main of runtime-go 94487e8 and runtime-rs e284666] |
| standard protos, their `link.yaml` and `link.lock` | firmware | `proto/` |
| protoc-gen-firmware (Rust) | firmware | `plugin/` |
| the command-line tool `fw` (Rust): new, build, flash, watch, check | firmware | `tool/` |
| the project template | firmware | `template/` |
| examples, one whole project each | firmware | `examples/` |
| test vectors shared by the runtimes | firmware | `vectors/` (the pattern of Link: spec and vectors in link, running code in the runtimes [checked by scout: lk:README.md:17-18]) |
| the pair file (below) | firmware | `compat.yaml` |
| design text; sketches (thrown away) | firmware | `docs/`; `design/` |
| a project's own files | the user's project | `firmware.yaml`, `link.yaml`, `proto/`, `app/`, `link.lock`; and, when it has them, `parts/` and `test/` |
| generated files, never edited | the user's project | `gen/` |
| build output, not committed | the user's project | `build/` |
| not ours | other | nanopb (runtime and generator, 0.4.9.3), the framework (ESP-IDF and the rest), protoc-gen-link (link repository, `plugin/`), kiln |

**Decided:** a project has `link.yaml` (the sketch needs one [checked: SK:link.yaml:1-5], and PR step 2 says a product puts the standard rules into its own `link.yaml` [checked: PR "Use in a product"]); `fw new` writes it. A project may have `parts/` (its own parts; part 1 names such a folder) and `test/` (the owner's tests).

### Where each file of design/blink goes

| file of SK (lines) | future home | note |
|---|---|---|
| `app/app.hpp` (20) | `examples/blink/app/app.hpp`; a project's `app/` | hand-written; stays |
| `app/blank.hpp` (4) | `template/app/app.hpp` | the template starts as the blank application |
| `blink.options` (4) | gone | Link's plugin writes it (`target=nanopb`): 6 lines [measured: G1]. The hand file was a workaround [checked: SK:blink.options:1] |
| `CMakeLists.txt` (75) | library targets: runtime-cpp `firmware/CMakeLists.txt`. The rest: written into `gen/` | the googletest or minigtest choice moves to `firmware/tests` |
| `fw/app.hpp` (42) | runtime-cpp `firmware/include/tpp/firmware/app.hpp` | |
| `fw/distance.hpp` (25) | runtime-cpp `firmware/include/tpp/firmware/distance.hpp` | |
| `fw/parts.hpp` (58) | runtime-cpp `firmware/include/tpp/firmware/parts.hpp` | layer 3 |
| `fw/runner.hpp` (191) | runtime-cpp `firmware/include/tpp/firmware/runner.hpp` and `firmware/src/` | at the 200-line limit [checked: rt:tools/check_line_limit.sh:8]: it is split before it grows. It has the deep-sleep and link-wish functions of the parking sketch (`keep`, `keep_settings`, `want_link`, `link_on_demand`) |
| `fw/alarms.hpp` (107), `fw/retained.hpp` (57), `fw/linkwant.hpp` (54), `fw/hook.hpp` (44) | runtime-cpp `firmware/include/tpp/firmware/` (the alarm table with its order numbers, the retained block, the wish for a link, the start hook) | new since the first draft: they came with the deep-sleep sketch [measured: wc -l] |
| `gen/device/`: `blink.table.hpp` 34, `blink.link.hpp` 38, `blink.service.hpp` 73 | project `gen/link/` | the file name moved between link pins: `Blink.service.hpp` now [measured: G1 against SK:gen/device] |
| `gen/host/` (3 files, 145) | project `gen/test/` | the role=host run, for the test rig only |
| `gen/nanopb/`: `blink.pb.h` 92, `blink.pb.c` 18 | project `gen/nanopb/` | `blink.pb.h` is byte for byte the file of G1 [measured: diff] |
| `generate.sh` (39) | `tool/`: `fw build` | the same steps, in Rust |
| `hw/tpp/hw.h` (41) | runtime-cpp `firmware/include/tpp/hw.h` | grows from 4 to about 20 functions (part 2) |
| `link.host.yaml` (9) | `fw` writes it into `gen/test/` | the same table, other names |
| `link.lock` (17) | project `link.lock` | the finished one has 31 lines: the 2 standard rows come first [measured: G1] |
| `link.yaml` (5) | project `link.yaml` | about 13 lines with the standard rules [estimate] |
| `README.md` (47) | thrown away | `examples/blink/README.md` is new |
| `sim/sim.cpp` (80), `sim/sim.hpp` (37) | runtime-cpp `firmware/hw/sim/` | |
| `test/blink_test.cpp` (183) | `examples/blink/test/` | the owner's tests |
| `test/check.hpp` (33) | runtime-cpp `firmware/include/tpp/firmware/test/check.hpp` | |
| `test/rig.hpp` (65), `test/host.hpp` (82) | generated into `gen/test/`; the part that is the same for every project (wire, clock) goes to runtime-cpp `firmware/include/tpp/firmware/test/rig.hpp` | |
| `test/parking_outline.cpp` (130) | thrown away | the sketch that replaced it is `design/parking` ([its README](../../design/parking/README.md); the project later is `examples/parking`, [parking.md](parking.md)) |
| `tools/check_layers.sh` (50) | runtime-cpp `tools/check_layers.sh` (the engine) and `firmware/layers.txt` (the rules) | below |
| `would-generate/blink.app.hpp` (84) | the golden file of the plugin: `plugin/testdata/blink/golden/` | part 14.3 |
| `would-generate/blink.codec.hpp` (55) | the golden file, shorter | Link's adapter now gives the codec (14.3) |

Line counts of SK are [measured: wc -l].

### How a project gets the two repositories at matching versions

Today nothing ties two repositories. Both Bazel modules are 0.0.0 [checked: rt:MODULE.bazel:5; link's the same, scout]. Link's contract JSON has no format version [checked by scout: lk:plugin/tests/cases/starter/golden/acme/thermo/v1/thermo.link.json, top-level keys]. The rule is:

1. **One number for the pair, the API number.** A line `#define TPP_FW_API N` in runtime-cpp `firmware/include/tpp/firmware/api.hpp`, and the same N in the plugin. N counts pairs, it is not a version: it goes up when the shape that generated code and the library share changes (base class names, hooks, the wiring struct, the codec lines), or when a member is added to a standard proto that the library must handle.
2. **One pair file.** `compat.yaml` in the firmware repository has a block for each release: `api`, the runtime-cpp commit it was tested with, the link commit (protoc-gen-link and the `link` folder of runtime-cpp agree there), the nanopb version, the kiln version.
3. **The project names one thing: the release of `fw`.** A key `fw: 0.1.0` in `firmware.yaml`. `fw` has the pair file of its release inside. `fw new` puts the checkout of runtime-cpp at that commit in a cache (`TPP_RUNTIME_CPP` names another one for offline work, as in part 15) and passes it to the build. A project that uses Bazel also pins the commit in `MODULE.bazel`, and `fw check` compares it with the pair file.

| mismatch | what stops it | when | message says |
|---|---|---|---|
| plugin API against the library's | the plugin reads the API line of the checkout named by its parameter `runtime=` and refuses | generation | both numbers, the release, the line of `compat.yaml` |
| the same, when the files were generated by another tool or at another time | `static_assert(TPP_FW_API == N)` at the top of every file of `gen/firmware/` | compile | the same |
| Link's plugin against Link's runtime | Link's own `static_assert(...Fits(limits))` [checked: SK:would-generate/blink.app.hpp:25]; the plugin refuses a contract with a key it needs missing and names the key | generation, compile | Link's text, ours |
| nanopb generator against nanopb runtime | the generated header refuses another `pb.h`: `#if PB_PROTO_HEADER_VERSION != 40` [checked: gen/nanopb/blink/v1/blink.pb.h:8 of G1; nanopb pb.h:512] | compile | nanopb's |
| a standard proto older than the library | the library names a member that does not exist: compile error in `firmware/src` | compile | the compiler's |
| a standard proto newer than the library | the API number goes up for every such member (rule 1), so the first row catches it | generation | the first row |
| the committed `firmware/gen/` against the standard protos | CI of the firmware repository regenerates the files from `proto/` at the commit of `compat.yaml` and compares them byte for byte | CI | the files that differ |

None of these is a fault in the field. The wire stays safe by Link's lock: the standard rows are fixed for ever [checked: PR, first paragraph], so a tool and a device of two releases still agree on ids. Link has no format number in its contract JSON and no version that ties link and runtime-cpp. A change of a key name in Link's contract JSON is caught only because the plugin names the missing key. Both are asked of Link (LINK-NEEDS entry 10); meanwhile `compat.yaml` carries the link commit.

### What CI in runtime-cpp checks, so that link never includes firmware

- **The rule is data.** Each `checks.conf` gets two lines: `NEEDS=(...)`, the members it may use (link: `()`; firmware: `(link)`), and `OWN_INCLUDES=(...)`, the header prefixes and folder names it owns (link: `tpp/link`, `link/`; firmware: `tpp/firmware`, `tpp/hw.h`, `firmware/`). Other engines source `checks.conf` and ignore a variable they do not know [checked: rt:link/checks.conf:1-2].
- **Check 1, the scan.** A new `tools/check_needs.sh` (sh, under 200 lines) runs in `checks.yml` beside "Members and folders agree" [checked: rt:.github/workflows/checks.yml:35-64]. For every member it reads every `#include` and every label or path in a `BUILD.bazel`, `CMakeLists.txt` or `*.bzl` of its tree, tests and examples too. A prefix that another member owns and that is not in `NEEDS` fails with the file and line. So `link` naming `tpp/hw.h` fails. A third capability is covered with no change to the script.
- **Check 2, the graph.** A test in `tools/`: `bazel query 'somepath(//link/..., //firmware/...)'` has no result. This sees a dependency that comes through a macro.
- **Check 3, the deletion.** A CI job copies the repository, deletes `firmware/` and its line in `tools/members.txt`, and builds and tests `link` there. Nothing else shows "link builds without firmware" more plainly.
- `tools/check_members.sh` keeps its job: it fails when a folder with a build file is not listed [checked: rt:tools/check_members.sh:34-44]. The member line is one word, so it carries no dependency. That is why the dependency goes in `checks.conf`. The member order in `tools/members.txt` is `link` then `firmware` (the root `CMakeLists.txt` adds members in file order [checked: rt:CMakeLists.txt:17-34]).
- `firmware/checks.conf` also makes the existing checks apply: public headers compile alone as C11, C17, C23 and C++20 with `-Wpadded -Wconversion -Wshadow` [checked: scout: rt:tools/check_headers.sh:14-25]; no allocation in the core archives (`NO_ALLOC_DIRS`); a size budget; the 200-line limit [checked: rt:tools/check_line_limit.sh:8]; doc comments. A member with no `checks.conf` gets none of these [checked: rt:.github/workflows/checks.yml:46-59].

None of these checks is written. G1 did not run them.

### Layer check (a) across three places

Part 1 says check (a) is a list of allowed header prefixes for each folder [checked: shape.md part 1, "How CI checks"]. The rules cannot sit in the plugin or in `fw` alone, because they describe the headers of runtime-cpp. So:

- **The rules are one data file, `firmware/layers.txt`, in runtime-cpp.** They change in the same commit as the headers they describe. The format is a proposal:

```
layer app      files app/**                      allow tpp/firmware/ gen/ <std>      deny tpp/hw.h link/drivers/ <framework>
layer parts    files firmware/**/parts* parts/** allow tpp/hw.h tpp/link/codes.h <std> deny tpp/link/ tpp/firmware/ <framework>
layer library  files firmware/src/** gen/firmware/** allow tpp/ gen/ <std>           deny <framework>
layer hw       files firmware/hw/<fw>/**         allow tpp/hw.h link/platforms/os/ <own framework>  deny <other frameworks>
```

- **Two readers, one data file.** In runtime-cpp CI the engine is the shell script `tools/check_layers.sh` (the sketch's script, [checked: SK:tools/check_layers.sh:1-50], made to read the file; `LAYERS=layers.txt` in `checks.conf`). In a project the reader is `fw check` (Rust), which reads `layers.txt` from the runtime-cpp checkout the project builds with. So a project is checked against the rules of its own runtime version.
- **The two readers cannot drift:** `vectors/layers/` in the firmware repository holds small trees, each with the expected failures. Both run them.

| place | folders | layer | who checks |
|---|---|---|---|
| runtime-cpp | `firmware/hw/*/`; `firmware/include/tpp/hw.h`; the parts headers; the rest of `firmware/include` and `firmware/src` | 1; 2; 3; 4 | CI of runtime-cpp: `tools/check_layers.sh` |
| firmware repository | `plugin/testdata/*/golden` (what the plugin writes); `examples/*/app` | 4 (the generated base); 5 | CI of the firmware repository, with a runtime-cpp checkout at the commit of `compat.yaml` (as Link's CI checks out runtime-cpp [checked by scout: lk:.github/workflows/ci.yml:65, 74-78]) |
| a project | `app/`; `parts/` if there is one; `gen/firmware/` | 5; 3; 4 | `fw check`, and `fw build` runs it first |

`gen/link/` and `gen/nanopb/` are other tools' output and are not checked. Checks (b), (c) and (d) of part 1 stay in runtime-cpp (b, c) and in the project's CI (d, `fw check --all-builds`); none is written. The limit of part 5 stays: check (a) reads direct includes only. The split gives a place for the fix, a narrow header that the generated base includes. It does not make it.

### What in runtime-cpp does not fit yet

| # | what | evidence | what changes |
|---|---|---|---|
| 1 | clang-tidy does not check headers of `hw`, `boards` or `examples` | `HeaderFilterRegex: '^[a-z_]+/(include\|src\|tests\|drivers\|fuzz\|benches)/'` [checked: rt:.clang-tidy:19]. `firmware/include`, `src` and `tests` match. The folder where framework headers are included, `firmware/hw`, does not. Link's `platforms` does not either | add `hw` and `boards`. Findings that this adds in Link's `platforms` if it is added there too: not measured. Listed for the Link session in LINK-NEEDS entry 11 |
| 2 | "each one installs on its own" is false for a capability that needs `link` | [checked: rt:README.md:7]. Even `link` reads `../tools/bazel/language.bzl` [checked: rt:link/CMakeLists.txt:5-12], and its ESP-IDF component pulls sources from the repository root, so it needs the whole checkout [checked by scout: rt:link/platforms/boards/esp32s3/tpp_link/CMakeLists.txt:8-10] | the sentence becomes "each one installs with the members it names and the tools of the repository" (LINK-NEEDS entry 11) |
| 3 | no version ties two repositories | above | the API number and `compat.yaml` |
| 4 | the pin that lags | `tpp_link` is a dev dependency at commit `403cb23` [checked: rt:MODULE.bazel:22-25], 5 commits behind link `60d1346` [measured by scout: git rev-list --count]. It holds the test vectors only, so today the lag hurts nothing. With firmware it does: the plugin writes code for a runtime at one link commit. G1 shows names moving between pins (`blink.service.hpp` to `Blink.service.hpp`) | the `link:` line of `compat.yaml` is the one source; the firmware CI runs the plugin end to end at that commit. Nothing in runtime-cpp fails on the gap (LINK-NEEDS entry 10) |
| 5 | a capability whose sources include generated headers (**decided**) | the standard device service in `firmware/src` includes `tpp/firmware/v1/device.pb.h`. Link's runtime has no such include | the nanopb files of the standard protos are **committed in `runtime-cpp/firmware/gen/`**, the same for every project, made by a script from the firmware repository's protos at the commit of `compat.yaml`, and compared byte for byte in CI. So the library builds and is tested alone in runtime-cpp. The Link service header of `Device` stays generated in each project, because it needs the project's table. The folder `gen/` is added to the capability's list (A.2 of part 15) |
| 6 | nanopb is never vendored or downloaded | `TPP_NANOPB_DIR` must name a folder, or every target is skipped with a message [checked: rt:link/adapters/nanopb/CMakeLists.txt:2-3, 7] | the CI job of `firmware` sets it, and a skipped firmware test is a failure there |
| 7 | the plugin has no Bazel rule | no `link_generate` rule exists [checked by scout: lk:plugin/README.md:238-247]; kiln is not in the Bazel registry [checked by scout] | a Bazel project runs `fw build` outside Bazel and commits `gen/`, or passes the inputs as declared files (14.3) |

### The first hour (goal 1)

- **What stays:** `fw new blink`, edit `app/app.hpp`, `fw build`, `fw flash`. The owner's files are the same.
- **What is new:** a second repository is fetched. `fw new` does it at the pinned commit and caches it. Size of its files: 5.7 MB for the snapshot of runtime-cpp [measured: du -sh, no .git]. Time for the fetch: not measured. With no network, `TPP_RUNTIME_CPP` names a checkout.
- **What the owner no longer sees in the tree:** the runner and the parts are not in the project; they are in the cache. A reader who wants them is sent to `runtime-cpp/firmware` by the README of the template.
- **A new kind of error:** the API number. It shows only when someone overrides `TPP_RUNTIME_CPP` with another release, and it says what to do.
- **What is not changed by this part:** nanopb's generator needs Python and the protobuf module [checked: SK:generate.sh:2, 13]. It is not ours. Part 15 says who installs it.

**Rejected.** The runtime inside the firmware repository (`firmware/runtime/` or `firmware/lib/`): one repository, one commit, no pair to match.

**Why.**
- It is the owner's rule: shared runtime code lives in the runtime repositories.
- The runtime repositories have what a library needs and the firmware repository would have to copy: the member rule, the 200-line limit, the no-alloc check, the header compile check, the size budget, the cross builds, the fuzz targets [checked: rt:.github/workflows/checks.yml:35-64; rt:tools/].
- Kotlin, Go and Rust clients of the Device service would depend on a repository that holds C++ they do not build. They are runtimes, so they sit in runtimes.
- What is given up is the one commit. The price is the API number (above). It is a price, and it is small: one line in a header, one in the plugin, one file of pairs.

---
## 14.2 What is generated

**Decision.** Every file of a finished project is in one of four classes.

- **generated:** a tool wrote it. It is never edited. The tool is named.
- **shared runtime:** it lives in a runtime repository and is compiled into the project. The repository is named.
- **framework:** ESP-IDF, FreeRTOS, lwIP and the rest. It is not ours and not counted.
- **hand-written:** the owner wrote it. The proto and the YAML files are hand-written too, though they are not device code.

The project is Blink on ESP32-S3, ESP-IDF, over serial, with the standard device service in the same link (part 6). So the finished project has the two standard rows and the two rows of Blink in its table [measured: G1, `link.lock` has 31 lines and 4 entries]. The sketch had only the two rows of Blink [checked: SK:link.lock:1-17]. The standard protos are not copied into the project by hand: `fw build` unpacks the pinned ones into `gen/protos/` (part 15, A.3), so an editor and kiln find them with one include path.

### Every file

| file | class | made by, or lives in | lines | mark |
|---|---|---|---|---|
| `firmware.yaml` | hand-written | the owner | 13 | [measured: wc -l EX:firmware.yaml] |
| `link.yaml` | hand-written | `fw new` writes it, the owner keeps it | 13 | [estimate: the 11 lines of `proto/link.yaml` [measured] plus the table name] |
| `proto/blink/v1/blink.proto` | hand-written | the owner | 77 (52 code) | [measured] |
| `app/app.hpp` | hand-written | the owner | 20 (14 code) | [measured] |
| `app/app_test.cpp` (optional) | hand-written | the owner | 183 in the sketch, 7 tests | [measured]; not in the device image |
| `link.lock` | generated | protoc-gen-link, `lock_mode=update`, then committed | 31 | [measured: G1] |
| `gen/link/blink.table.hpp`, `blink/v1/Blink.service.hpp`, `Blink.link.hpp` | generated | protoc-gen-link | 34 + 73 + 38 = 145 | [measured: G1] |
| `gen/link/tpp/firmware/v1/Device.service.hpp`, `Device.link.hpp` | generated | protoc-gen-link | 74 + 36 = 110 | [measured: G1] |
| `gen/link/link.link.json` | generated | protoc-gen-link, `target=contract`; it is the input of protoc-gen-firmware, not compiled | 156 | [measured: G1] |
| `gen/link/**/*.options`, 10 files | generated | protoc-gen-link, `target=nanopb`. Nine of the ten are the standard protos' and are used only to make `firmware/gen/`; the project's own is `blink.options` | 67 | [measured: G1] |
| `gen/nanopb/blink/v1/blink.pb.{c,h}` | generated | nanopb 0.4.9.3 | 110 | [measured: G1] |
| `tpp/firmware/v1/*.pb.{c,h}`, 18 files | shared runtime | nanopb 0.4.9.3, **committed in runtime-cpp `firmware/gen/`**, not in the project. The same for every project | 2,221 | [measured: G1] |
| `gen/firmware/blink.app.hpp` | generated | protoc-gen-firmware | about 90 | [estimate: SK:would-generate/blink.app.hpp is 84, [measured]] |
| `gen/firmware/blink.codec.hpp` | generated | protoc-gen-firmware | about 40 | [estimate: 7 payload types, one alias and one macro line each; the sketch's 55 lines had a hand-written codec template that Link's adapter now replaces] |
| `gen/firmware/blink.wiring.hpp` | generated | protoc-gen-firmware | about 25 | [estimate] |
| `gen/firmware/main.cpp` (the entry, `app_main`) | generated | protoc-gen-firmware | about 15 | [estimate] |
| `gen/esp-idf/`: `CMakeLists.txt`, `main/CMakeLists.txt`, `sdkconfig.defaults`, `partitions.csv` | generated | protoc-gen-firmware | about 60 | [estimate]; not device code |
| `gen/test/`: `rig.hpp`, `host.hpp`, `link.host.yaml`, `CMakeLists.txt` | generated | protoc-gen-firmware; `fw` writes `link.host.yaml` and runs the role=host pass | about 160 | [estimate: SK `rig.hpp` 65 + `host.hpp` 82 + `link.host.yaml` 9 = 156, [measured]]; not in the device image |
| the firmware library: `tpp/hw.h` about 220, headers about 1,200, `src/` about 2,500 | shared runtime | runtime-cpp `firmware/` | about 3,920 | [estimate: the sketch's `fw/` is 578 lines in 8 files since the deep-sleep work (runner, alarms, retained block, link wish, hook, app, parts, distance), `hw.h` 41 for 4 functions, [measured: wc -l]; the life states, the standard device service, settings, log and health are not in it] |
| `hw/esp-idf/` about 600, `boards/esp32s3/` about 150 | shared runtime | runtime-cpp `firmware/` | about 750 | [estimate] |
| Link: `src`, `include`, `hub`, `drivers`, os port, UART port, board, nanopb adapter | shared runtime | runtime-cpp `link/` | 17,106 (11,989 code) | [measured: wc -l and awk over the folders the ESP32-S3 component takes sources from [checked: rt:link/platforms/boards/esp32s3/tpp_link/CMakeLists.txt:17-29], tests excluded; the whole `drivers` folder is counted, so the number is a little high] |
| nanopb runtime: `pb.h`, `pb_common`, `pb_encode`, `pb_decode` | shared runtime, not ours | nanopb | 4,636 (3,082 code) | [measured] |
| ESP-IDF, FreeRTOS, lwIP, esp_timer, UART driver | framework | Espressif | not counted | not measured |
| `build/` | not committed | | | |

The totals of lines in the table are not added: the file lines are counted as the files are, comments and blanks included, unless "code" is given.

### Goal 3's 80% for Blink, two ways

Goal 3 says about 80% of device code comes from the proto, the plugins and the shared library. "Device code" here is what is compiled into the image: the C++ and C files above, not the YAML, the JSON, the options or the build files.

| count | device code | the owner's C++ | the owner's C++ share | not written by the owner |
|---|---|---|---|---|
| **1. Without the Link and nanopb runtimes**: generated (255 + 2,331 + about 170) and the firmware library (about 4,670) and the owner's | about 7,450 | 20 | 0.3% | 99.7% |
| 1, if the owner is counted with the proto and both YAML files (123 lines in all) | about 7,550 | 123 | 1.6% | 98.4% |
| **2. With them**: the same, plus Link 17,106 and nanopb 4,636 | about 29,200 | 20 | 0.07% | 99.9% |
| 2, with the 123 lines | about 29,300 | 123 | 0.4% | 99.6% |

How little the estimates matter: with only the measured generated files (2,586 lines) and nothing for the library, the owner's 20 lines are 0.8% (99.2% not written by the owner). With the library at a fifth of the estimate, 0.5%. [measured and estimate: arithmetic on the table above]

**A third count, not asked, and the only one that tests the goal.** The library and the standard messages are the same for every project. Take what a project adds: the owner's 123 lines against what is generated for this project alone: Blink's Link headers 145, its options 6, its nanopb 110, `gen/firmware/` about 170, build files about 60. That is about 491 generated lines, so about **80%** of 614 are generated. If `gen/firmware/` and the build files are half of the estimate, it is about **75%**. 230 of the 491 lines are estimates. So for a project as small as an LED the goal is met at its edge, not by a margin.

**Verdict.** The 80% holds for Blink in both counts, by a margin so large that it says little: the library is big and the project is one LED. The goal is a promise about a change: a new sensor is a proto change, a wiring change and one function. The parking sensor is counted that way, and with its own numbers, in [parking.md](parking.md); the owner's file of the sketch is about 100 code lines (see design/parking/README.md).

**Open:** every estimate above waits for the files it estimates. They are replaced by [measured] when the plugin and the library exist.

**Rejected.** One percentage of lines as the proof of goal 3.

**Why.** The percentage is the share of a library's size. It stays above 99% for any application, so it cannot fail. It also counts nanopb's output as an achievement: 2,221 of the 2,331 nanopb lines are the standard messages, the same in every project and no help to the owner. The test of a change shows what the owner writes for a new thing, and that is what goal 3 is for.

---

## 14.3 protoc-gen-firmware

**Decision.** One protoc plugin, `protoc-gen-firmware`, in `plugin/` of the firmware repository. It is written in Rust and started from `kiln plugin new firmware --lang=rust`. It writes what Link's plugin and nanopb do not: the glue between the proto, `firmware.yaml` and the library. It is part of the first build (decided: the generator is not a later job).

### What it writes, from which input

| output | written from | already covered by |
|---|---|---|
| **The application base** of each product service, `gen/firmware/STEM.app.hpp`: the sizes of the link (`kLimits`, `Store`, `LinkConfig`), the parts, the binding of each method to the owner's member function (`if constexpr (requires ...)`), the name check of a singleton, the rule that `Limits::parked` equals `max_calls`, Busy only when every kept place is full, and `kept` of the application saved and restored across a deep sleep, with its static_asserts (below) | the contract JSON (kind, direction, channel, payload names, sizes, idempotency); the proto (method names, resource pattern, `idempotency_level`); `firmware.yaml` (parts, transports) | Link's plugin writes the service class and the table [measured: G1]. Nobody writes the glue: it is by hand in the sketch [checked: SK:would-generate/blink.app.hpp:1-3] |
| **The nanopb alias namespace and the codec lines** for Link's adapter, `gen/firmware/STEM.codec.hpp`: one `using` for each payload message, one `TPP_LINK_NANOPB_CODEC_FOR(...)` line for each payload type, with the name of Link's own `kXxxMaxSize` constant, never its number | the contract JSON (payload names and sizes) and the C naming rule of nanopb | Link's adapter gives the macro and the size check `TYPE_size >= MAX_SIZE` [checked by scout: rt:link/adapters/nanopb/include/tpp/link/nanopb.h:102-103]. Link's plugin writes the `.options` [measured: G1, `blink.options` 6 lines]. nanopb writes the structs. The alias and the macro lines are by hand today [checked by scout: A1 §1a "still by hand"] |
| **The settings glue**, `gen/firmware/STEM.settings.hpp`: for each field of the product's `Settings` message one row (number, kind, minimum, maximum, default) and the range check, so a value out of range is answered OUT_OF_RANGE before the owner's code sees it. Not written for Blink: it has no `Settings` message | the `Settings` message and the `buf.validate` ranges in its field options | nobody. Link needs bounds on the messages it carries and refuses without them [checked: PR "Sizes"]; it does not check a range on the device. Buffers' draft 0027 would make bounds, not range checks [checked by scout: buffers a724044, proposals/embedded/0027:19-20] |
| **The wiring table**, `gen/firmware/STEM.wiring.hpp`: a row for each wired pin (part, pin, role, safe level, `needs_link`, `max_hold_ms`) and the masks of wired and refused pins. It makes the 7 build checks of part 9 and fails the build with the pin and the reason [checked: SF "Checked twice"] | `firmware.yaml` and the board's pin table in `firmware/boards/NAME/` of the runtime-cpp checkout | nobody. Link's board folders hold the pins of Link's UARTs and the nonce source only [checked: SF:67] |
| **The build files of each framework**, `gen/esp-idf/` and so on, and the entry (`app_main`, `setup` and `loop`, `main`) | the `build:` block of `firmware.yaml` and the board folder | Link's board folder has the ESP-IDF component of Link [checked: rt:link/platforms/boards/esp32s3/tpp_link/CMakeLists.txt:1-8]. The generated files name it. The content of each framework's files is part 15's |
| **The computer test rig**, `gen/test/`: the device type on a memory wire with the simulated chip, the typed host, a clock the test moves | the role=host pass of Link's plugin (run by `fw` with `link.host.yaml`), the wiring table, `hw/sim` | Link's plugin writes the host service class [checked: SK:gen/host]. The rig is by hand in the sketch [checked: SK:test/rig.hpp, host.hpp] |

**The base and a deep sleep.** The generated base saves and restores `kept` and holds the static_asserts. It does so only when the application has a member `kept` (one plain struct `Kept`); Blink has none and compiles as before [checked: design/parking/README.md, "Deep sleep", row (a)].

- **Save and restore.** The base registers `kept` and the decoded `Settings` with the runner (`Runner::keep`, `Runner::keep_settings`). The runner saves them in the retained block before a deep sleep and puts them back before `started()`. At power on, and when the block fails its check, `kept` is all zero and the settings are read from the store ([power.md](power.md), decision 4; [protos-and-settings.md](protos-and-settings.md) 8.4). On a chip that keeps RAM nothing is restored.
- **The static_asserts.** `Kept` is trivially copyable and at most 128 bytes: the sketch's base holds both [checked: design/parking/README.md]. The check that the settings copy fits its place and that every piece of the retained block fits the chip (at most 512 bytes in all) is of the same kind and fails the build [decision; not in the sketch].
- **The entry** sets the runner to start its transports only when the application asks (`link_on_demand`) when the power block of `firmware.yaml` says `link: on_demand`; with `link: standing` the transports start at Boot ([power.md](power.md); the keys are proposals in [folders-build-flash.md](folders-build-flash.md) A.3). In the sketch the rig sets it.
- **Not written.** The sketch's base is by hand (`would-generate/parking.app.hpp`, function `bind`); the plugin is not built.

Left to the others, and not written again here: the service class, the flat `link.hpp`, the table, the lock, the `.options` and the contract JSON (protoc-gen-link) [checked by scout: lk:plugin/README.md:179-185]; the structs and codec tables (nanopb). **Buffers covers nothing of this today.** It has no nanopb target, no `.options` file, no plain C target, and it does not read `buf.validate` for a device [checked by scout: rg over buffers a724044; proposals 0027 to 0030 are drafts]. **Open:** link's own docs disagree about who owns the `.options` file: generator.md:12 says Buffers will, the plugin writes it today [checked by scout]. Firmware treats nanopb options as Link's today and Buffers' later, and never writes them.

**What it shares with Link's and Buffers' plugins:** data, not code. It reads Link's contract JSON, which is Link's own view of its table. It follows Link's rule that every bound is in the proto. Link's plugin has no dependencies and no library crate [checked by scout: lk:plugin/Cargo.toml:17], so there is no code to share.

### Pins are not in the proto

**Decision.** A pin, a part and a board are never in the proto. They are in `firmware.yaml` only.

- One proto must serve every board (goal 2). The LED pin of Blink differs per board; for the S3 board of the first build it is not known (part 5): `pin: unknown` in the example, and `fw check` refuses a build until the owner sets it from the board's schematic (part 15).
- The proto is the API that a phone, a gateway and a tool read. A pin in it would publish the wiring to every reader.
- kiln's and AIP's rules know nothing about pins, so a pin in an option would be a value that no check reads.

**Rejected:** a custom option on a message or a field naming its pin. **Why:** the three reasons above. The cost of the decision is a second file; the wiring check of part 9 makes it a single source of truth, for it reads that file and nothing else.

### How firmware.yaml reaches it

**Decision.** By a path parameter, `wiring=firmware.yaml`, opened from the working directory of the tool that runs the plugin. Two more path parameters, decided with it: `contract=gen/link/link.link.json` (Link's contract JSON) and `runtime=PATH` (the runtime-cpp checkout: the board's pin table and the API line). So the three are `wiring=`, `contract=` and `runtime=`.

| tool | how the parameter is given | measured |
|---|---|---|
| protoc | `--firmware_opt=wiring=firmware.yaml` | G2: the plugin read the file, 13 lines. Opened from the working directory of protoc |
| buf | `opt: wiring=firmware.yaml` in `buf.gen.yaml` (a local plugin) | G2: the same, run from the project folder (`buf generate proto`). The working directory buf gives a plugin was not documented [checked by scout]; here it is the folder buf was run in |
| kiln | `-C firmware.wiring=firmware.yaml` | G2: the same, kiln 0.3.0 cuts `firmware.wiring` at the first dot [checked by scout: kiln cmd/kiln/emit.go:110-137]. Run from a subfolder, the plugin said "cannot read firmware.yaml: No such file": the path is relative to where kiln was run |
| Bazel | the files are declared inputs of the action, and the plugin opens them from the execution root | not run. Link's note says the same [checked by scout: lk:plugin/README.md:242-246] |

- `fw` always runs the tool from the project root, so a relative path works in all three.
- kiln joins the `-C` values of one plugin with commas, and a value cannot hold a comma [checked by scout: cmd/kiln/emit.go:110-137]. A path with a comma cannot be given; `fw check` says so before the run.
- The plugin does not need kiln on `PATH` when it uses only the request. G2 ran under protoc with `env -i PATH=/usr/bin:/bin`, where `kiln` is not found, and it worked [measured]. The skeleton's own text says the plugin runs kiln under protoc and buf to get facts [checked: the skeleton's `src/main.rs`:9-10]. That happens only when the code calls `g.ir()` or `g.facts()`. This plugin does not.

**Rejected:** a parameter that carries the YAML itself (`wiring=led:2,...`). **Why:** kiln joins values with commas and the format cannot hold one; a file can hold anything.

### The decisions of the plugin

**D1. Language and start.** Rust, from the skeleton. The skeleton is a small crate: `Cargo.toml` (edition 2024, `kiln-abi = "0.3.0"`, `publish = false`), `src/main.rs` 37, `src/generate.rs` 108, `src/tests.rs` 21, a CI file of 35 lines, `README.md` 59, and `testdata/library/{params,proto,golden}` [measured by scout: the skeleton of kiln 0.3.0; `cargo build --offline` exit 0 and `kiln plugin test` "ok library"; it makes a subfolder named as the argument]. We keep `main.rs`, the test layout and the CI file. We replace `generate.rs`. Size: about 3,000 lines of Rust [estimate: 40% of the 7,348 lines of Link's plugin `src`, measured]. Each Rust file stays under 200 lines (the firmware repository gets a line-count check like Link's [checked by scout: lk:plugin/check_line_count.sh]). `plugin/` is a library with a binary: the module that reads and checks `firmware.yaml` is also used by `tool/` (`fw check`, `fw build`) through a path dependency, so there is one reader of the file.

**D2. kiln-abi at kiln's version.** The crate has the same version as kiln [checked: kiln docs/plugins.md:810-812]. Installed kiln is 0.3.0 [measured: kiln --version]. The repository of kiln is at 0.4.5, tag v0.4.5 [measured: git describe]. The skeleton of the installed kiln pins `kiln-abi = "0.3.0"` [measured by scout]. The cargo registry on this computer has kiln-abi 0.1.2, 0.3.0 and 0.4.4, not 0.4.5 [measured: ls]. This means:

- Today the plugin pins 0.3.0, and `compat.yaml` says `kiln: 0.3.0`. It builds offline here.
- A plugin made by the repository's kiln would pin 0.4.5 and could not be built here offline.
- What 0.4.5 adds for plugin authors is `minimum_kiln` in the options, the Context from stdin (`kiln --emit=plugin-context -`) and ranges per file [checked by scout: kiln docs/plugins.md:407, 111-120, 62-77]. This plugin uses none of them, and it does not read the kiln Context at all (D3). So a plugin built with 0.3.0 and run under kiln 0.4.5 is expected to work [assumed: not run; kiln 0.4.5 is not installed here].
- The move is one commit when kiln 0.4.5 is installed on the build machines: `Cargo.toml`, the `kiln:` line of `compat.yaml`, the CI, and `minimum_kiln` set so that an older kiln refuses by name.

**D3. Inputs, and nothing else.**

1. The request: the descriptors of the files and their options. `g.files()`, `g.raw()` and `g.params()` exist [checked: kiln-abi-0.3.0 src/plugin/mod.rs:112-144]. Options that the typed descriptors do not show (`buf.validate` ranges, `google.api.resource`) are read from the raw bytes, as Link's plugin does with its own small reader. **Open:** whether kiln-abi's descriptor types keep unknown option fields was not tried. `raw()` makes it a small cost, not a block.
2. Link's contract JSON, from `contract=`. It reads ids, kinds, directions, channels, payload names and sizes from it. It **never computes an id, a hash, a digest or a size again**. A size appears in generated code as the name of Link's constant (`blink::v1::link::kLedMaxSize` [measured: G1]). It refuses a contract that lacks a key it needs and names the key. Link's JSON has no format number (14.1), so this is the only guard. The keys used are those of [checked by scout: lk:plugin/tests/cases/starter/golden/acme/thermo/v1/thermo.link.json]: `entries`, `services` with `items` (`channel`, `direction`, `id`, `idempotent`, `input` and `output` with `max_size`), `max_message`, `channels_needed`.
3. `firmware.yaml` and the board's pin table, from `wiring=` and `runtime=`.

It does not use kiln facts. **Why:** the three tools then work the same and kiln need not be installed under protoc and buf. If a later rule needs a fact (for example the AIP class of a method), it is read from kiln only under kiln. That is not designed.

JSON and YAML readers: `serde_json` 1.0.157 and `serde-saphyr` 3.2.0 are in the local registry [measured: ls]. `serde_yaml` 0.9.34 is there but its version string says "deprecated" [measured]. Which one: **Open**, not built.

**D4. In the first build.** The plugin is written right after first light, the first time the LED of the first board blinks. Its golden files are the hand-written files of the sketches: `would-generate/blink.app.hpp` and `blink.codec.hpp` move to `plugin/testdata/blink/golden/`, and the plugin must write the same bytes. So the test is: what the plugin writes is what compiled and passed 7 tests [checked: SK:test/blink_test.cpp; shape.md part 5]. The codec file changes first, because Link's adapter replaces the hand-written template. It is rewritten by hand once, compiled and run, and then becomes the golden file. Not tried: Link's adapter with the Blink sketch. The parking sensor is the second case in `testdata`.

**Rejected.** A generator after the first build: hand-written bases for the first products, a plugin later.

**Why.**
- Hand-written bases drift. The sketch has two already, and they differ: the parking stand-in has parts as members `level_a`, `level_b` and Blink has `parts.led` [checked: shape.md part 5, "What it does not prove"].
- The four "No" rows of goal 3's table in part 5 (the glue, the member of `Parts`, the binding, the options) cannot be passed without a generator; the options row is Link's now. Without it, the new-sensor test fails by hand for every sensor.
- The files that would be the goldens exist today and have passed their tests. After a second and a third product they would no longer be one example.
- The pin check of part 9 needs a reader of `firmware.yaml` before the first user wires a pin.
- The cost of the plugin is the same now or later. What is lost by waiting is the golden file, and a copy of each base per product that is thrown away.

---

## Open, in one place

**Decided since the first draft** (rulings of 27 December): `link.yaml`, `parts/` and `test/` in a project; the nanopb files of the standard protos are committed in `runtime-cpp/firmware/gen/`; the key `fw:`; the pair file `compat.yaml` and the API number `TPP_FW_API`; the plugin parameters `wiring=`, `contract=` and `runtime=`; the layer rules file `firmware/layers.txt`.

1. **The pin of runtime-cpp's link lags link by 5 commits** and nothing fails on it (14.1, row 4; LINK-NEEDS entry 10).
2. **kiln-abi:** 0.3.0 today; a plugin built with it under kiln 0.4.5 was not run.
3. **Descriptor options:** unknown fields not tried; the YAML crate not chosen.
4. **Estimates:** all of `gen/firmware/`, the library and the build files in 14.2.
5. **Link's docs:** generator.md:12 against :13 and :2454 on who owns the nanopb options and whether the adapter exists [checked by scout]; the adapter exists. Not ours to fix; listed in LINK-NEEDS, "Seen while reading".
6. **What the nanopb path still leaves by hand** (the alias namespace; nothing reads `kMaxSize`): the plugin writes it (14.3) and Link is asked to (LINK-NEEDS entry 9).

## Not checked

- Nothing ran on a board. The plugin, `fw`, `layers.txt`, `check_needs.sh`, `compat.yaml` and the library do not exist. G1 and G2 are runs of Link's plugin, nanopb, and a probe that only reads a file.
- G1 was a run on the device role only. The role=host pass and the output of the whole set were not compiled. The Link output of G1 was not built into a program.
- Bazel was not run for any input of 14.3.
- kiln 0.4.5 and buf with a module that has remote dependencies were not run. The buf run used a local workspace with copies of the two include folders.
- The line counts of Link are the files that the ESP32-S3 component lists plus the whole `drivers` folder (the memory driver and the posix files are in it), so the count is a little high. It is source lines, not code in the image.
- `check_needs.sh` and the CMake order of members were read, not run.
- The first-hour time of the second fetch was not measured.
