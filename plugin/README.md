# protoc-gen-firmware

A plugin for [kiln](https://github.com/the-protobuf-project/kiln), in Rust. It
is an ordinary `protoc` plugin, so kiln, `protoc` and `buf generate` all run
it:

```console
$ kiln --emit=firmware=gen
$ protoc --firmware_out=gen api.proto
```

It reads `firmware.yaml`, checks the wiring and writes the wiring table. With `contract=` it also reads kiln's API graph and writes the codec lines, the application base and the two entries: five files in all. kiln sends the request. The plugin
reads the graph only for those four; the rest of the pipeline
(`protoc` and `buf` users, too) runs kiln for that, so kiln must be installed
there, or `KILN` must name it.

### Under protoc and buf

There each run of the plugin runs kiln once more, on the request's files: it
compiles and lints them again to make the graph and the facts, which takes
tens of milliseconds even for a small API, and `buf generate` with
`strategy: directory` runs the plugin once for each directory.
`kiln --emit=firmware=gen` compiles once and sends the graph with the request, so
it has no such cost.

The plugin keeps what kiln made in a cache, `kiln/plugin-context` in the
user's cache directory (`~/.cache` or `~/Library/Caches`), under the
request's files, the kiln program and `kiln.yaml`, so a run on the same files
does not run kiln again. The cache holds at most 256 MiB; the entries used
longest ago go first. `KILN_PLUGIN_CACHE=off` turns it off, and
`KILN_PLUGIN_CACHE=DIR` keeps it in DIR.

<p align="center">
  <img src="../docs/assets/plugin.svg" alt="protoc-gen-firmware reads firmware.yaml, the proto's API graph, Link's contract and the runtime-cpp checkout, and writes five files under gen/firmware/." width="900">
</p>

It reads four inputs and writes five files; the wiring table needs only `firmware.yaml`.

## What it does

`protoc-gen-firmware` is the generator of the firmware layer. It reads the
project's `firmware.yaml`, checks the wiring, and writes files under
`gen/firmware/`.

**Real now** (written and tested on this computer; on a board only what the entries of `examples/build-light`, `parts` and `parts-c` use):

- The parameters `wiring=PATH` (firmware.yaml), `contract=PATH` (Link's
  contract JSON, which switches on the four files that follow), `runtime=PATH` (the runtime-cpp checkout) and
  `release=true`. A file that is missing or unreadable is an error that names
  the parameter and the path.
- A strict reader for the subset of YAML that `firmware.yaml` uses (maps by
  indentation, scalars, quoted strings, flow lists, comments). Tabs, anchors,
  tags, block scalars, block lists, flow maps and several documents are
  errors with line and column.
- The wiring checks, each with the file, the line and the key: an unknown key
  (with the nearest known one), a pin that is missing or `unknown`, a pin used
  twice, an output with no `safe`, `needs_link` without `max_hold_ms` or
  `external_pull`, an `external_pull` that is not the safe level, a board that
  `runtime=` has no folder for, and a development switch (`dev_open_radio`,
  `dev_identity`, `pins: open`, the memory transport) with `release=true`.
- `gen/firmware/NAME.wiring.hpp`: a constexpr table of the wired pins (part,
  pin, role, active level, safe level, `needs_link`, `max_hold_ms`) in namespace `NAME`.
  It includes `<tpp/firmware/wiring.hpp>`, where the device library defines
  the row type.
- `max_hold_ms: N` (1 or more, for an output): the device puts the output at its safe level when the application has not written it for
  N ms, with a link or without one. A repeated write of the same value starts the time again. It is required with `needs_link: true` and allowed without it.

- With `contract=`, four more files in `gen/firmware/`: `NAME.codec.hpp` (the
  codec lines), `NAME.app.hpp` (the application base), `NAME.main.cpp` (the entry
  for a computer) and the entry for the board: `NAME.app_main.cpp` for ESP-IDF, or `NAME.ino` for Arduino.
- `framework:` is `esp-idf`, `arduino` (board `esp32s3` only) or `host` (a build for the computer, no entry for a board). Another word is an error that names these.
  With `arduino` a part, a project or the first word of the proto package cannot be a name that `Arduino.h` takes (`Serial`, `LED_BUILTIN`, `delay`, `system`, ...).
  The list is in `src/arduino_names.rs` and was measured with arduino-esp32 4.0.0; the headers of your own `libraries:` may take more.
- `libraries: [NAME, ...]` at the top of `firmware.yaml`: the Arduino libraries of the project, for `framework: arduino` only. The plugin checks the names;
  `fw build` finds the libraries ([../tool/README.md](../tool/README.md)).
- With `language: c` in `firmware.yaml` (the default is `cpp`), two more:
  `NAME.app.h` (C11: the parts and the table of handlers that the owner's C file
  fills) and `app.hpp` (the App that calls that table). Every part works in C: LEDs, buttons, analog
  sensors and dimmers; the table has `NAME_pressed` and `NAME_released` for each button. The settings are
  handles by name in `app->settings`, and the table has `settings_changed` (`settings_allowed` is for C++ only). The code is in
  `src/emit_c.rs` and `src/emit_c_parts.rs`; a method whose C name is that of a button's event is an error.

- The claim, off by default: the line `claim: BUTTON` at the top of
  `firmware.yaml` names a wired button. A new device then waits, outputs safe,
  until a host sends the command `claim`; holding the button gives the claim up. That is a factory reset: the settings, their secrets and the remembered values are erased first.
  The store keeps room for the claim and the settings: an application's own keys are refused before it is used (on NVS that is likely, not guaranteed).
  Without the line the output is unchanged. **The claim is a flag and no
  protection: it has no secret.**

- `device_service: true` in `firmware.yaml` (default false): the application base also holds the standard
  device service. One more file, `NAME.device.hpp`, has the description of the device, whether its transports are
  a radio, and the pin table of the board as sets (the pins it has, those that are refused, those with an ADC or a PWM), read from `firmware/boards/BOARD/pins.yaml` of `runtime=`
  (required then). With this key `proto:` may be left out: the project has the standard service only
  (`examples/bench`), and no `NAME.codec.hpp`.

- The transport: `transports: [bluetooth]` (ESP32-S3 with ESP-IDF only, and alone in the list, as `usb` is) writes an entry that starts Bluetooth
  through Link. The name in the air is `find: name:`, else the name of the project. The connection is not encrypted, unless the next block is there: anyone in range can use the service.

- `gateway: true` in `firmware.yaml` (default false): two Rust files, `gen/gateway/src/table.rs` (the digests and a row for each method, from Link's contract) and `src/handlers.rs`. `fw` makes the rest of
  that program ([../tool/README.md](../tool/README.md)). It is refused without a proto, without a cable in `transports:`, and for a topic or a call that the device makes. Streams are carried.

- Encryption, off by default: the block `encryption:` with `key_id: N` (0 to 255) turns on Link's own protection with a pre-shared key. The entries then set `Limits::secure` and `Config::security`, and one more file,
  `gen/firmware/encryption.cmake`, tells the build. In a project with `config/`, `config/encryption.ini` says it instead and the output is the same for both values. The key is never in `firmware.yaml` or `gen/`: `fw key new` makes it ([../tool/README.md](../tool/README.md)). Not with `framework: arduino`.
  The one place that decides is `src/encryption.rs`. What it protects and what it does not: runtime-cpp, `firmware/README.md`, "Encryption".

- The settings: with `device_service: true`, each field of a message `Settings` in the project's proto is a setting that a host reads and
  writes by field number. One more file, `NAME.settings.hpp`, has their table; the range comes from `buf.validate`, the default from the block
  `settings:` of `firmware.yaml` (every field needs one but `bytes`, which start empty), and `INPUT_ONLY` makes a setting a secret. The application base gets the
  member `settings` and calls `settings_changed()` of the owner's class, if it has one, after a change. It is called with no link too, and not in Safe or before
  `started()`. A field of another type, a rule the
  device cannot check (`cel`, `required`, `ignore`, a rule of another type, any rule of a bool, `buf.validate.message`), a name with an upper-case letter or of a C macro, a missing or wrong default, and more than 63 settings or 234 bytes are errors. With `claim:` the hold time of the button is a
  setting too, also in a project with no `Settings`. 
  If the owner's class has `bool settings_allowed(const NAME::Settings& next) const`, it is asked before a write is kept, and a "no" refuses the
  change. It must allow the defaults, because a reset is not asked about, and two settings that depend on each other must be written in an order that it allows; `NAME::Settings` is a generated struct with every setting by name. This is for C++ only: `language: c` has no such function.
  A `settings:` block without `device_service: true` is refused with its line. A message `Settings` in the proto without the service is no error, because
  the product may use that name for a message of its own: no setting is made, and `NAME.app.hpp` says so in the comment of the base.

- What the device remembers over a power cut: each field of a top-level message `Remembered` in the project's proto, a value of its own. The message is found by its name, as `Settings` is, so
  no option and no import is needed, and a field can be renamed freely. One more file, `NAME.remembered.hpp`, has the values with their store keys (1000 + the field number); the application base gets
  the member `remembered` and loads it before `started()`. With `claim:` they belong to the owner: a factory reset and a claim erase them, those of fields that are gone too. In C++: `remembered.color.get(v)`, `.keep(v)`, `.forget()`; in C: `NAME_remembered_color_get(app, &v)`, `_keep`, `_forget`.
  A field is a number, a bool, an enum, a message, or a string with `max_bytes` (a `char` array in both languages). A message with strings, bytes or lists in it must be one that a method carries, because only those have
  bounds. Not taken: lists, maps, `oneof` members, a field of type `bytes`, types of another file, field numbers above 999, and more than 4 fields, the room that the smallest store has. The shape number of a value
  covers its types, field numbers, rules and enum numbers: when one of them changes, the stored value is ignored after the update. No method carries the message, so Link's ids and the digest stay as they are.

- The command-line client: `gen/host/NAME.ctl.cpp`, with one command for each method, streams too, and one flag for each field. It is a table and a `main()`; the code is the library `firmware/ctl` of
  runtime-cpp. The comments of the proto are its help. The name of a singleton (`"led"`) is filled in. The host build of a new project makes it; a project with its own CMake files adds it as
  `examples/kinds/CMakeLists.txt` does. It is C++ because Link's runtime for a computer is. A project with only the standard device service gets none.

**Comes next:** the build check of the wired pins against the board's pin table (refused and
strapping pins, wake pins; today only the device checks, for commands), and the build files of each framework.

```console
$ kiln --emit=firmware=out -C firmware.wiring=firmware.yaml proto
$ protoc --firmware_out=out --firmware_opt=wiring=firmware.yaml -I proto proto/blink/v1/blink.proto
```

The paths are relative to where the tool runs. kiln joins the values of one
plugin with commas, so give each parameter as its own `-C`. With `buf`, write
`opt: wiring=firmware.yaml` in `buf.gen.yaml`.

## Layout

```text
src/main.rs         the entry point and the header of the generated files
src/generate.rs     the parameters, the loading and the wiring table
src/yaml*.rs        the YAML reader (lines, scalars, lists, tree)
src/model.rs        the typed wiring: build, parts, settings, switches
src/read*.rs        firmware.yaml into the model, with the shape errors
src/settings*.rs    the message Settings into rows, with their ranges and defaults; emit_settings.rs writes them
src/emit_ctl.rs     the command-line client
src/remembered*.rs  the message Remembered into values, with their shape numbers; emit_remembered.rs and emit_c_remembered.rs write them
src/emit_gateway.rs the table and the handlers of the gateway
src/pin_table.rs    the pin table of a board, for the device service
src/emit*.rs        the application base, the codec lines, the entries; emit_device.rs the device service
src/config*.rs      the folder config/: ini.rs reads a file, config_topics.rs is the table of the keys, config_check.rs compares them with firmware.yaml
src/emit_switch.rs  the entry of a project with config/: the wire, Bluetooth, or a choice between them
src/encryption.rs   the block encryption:, the one place that decides it, and what it adds to the output
src/framework.rs    the known frameworks, libraries:; arduino_names.rs has the names that Arduino takes; emit_sketch.rs writes NAME.ino
src/check.rs        the build checks of safety-and-faults.md, part 9
src/error*.rs       the one error type and its words
src/keys.rs         the known keys and the nearest-key help
src/tests.rs        runs each case of testdata as kiln would
src/*_tests.rs      unit tests: the reader, the shape, the checks, the parameters
testdata/NAME/      a case: proto/ the protos, params the parameter, golden/ the output
```

The case `blink` is the proto of the Blink example with a `firmware.yaml` that
has a test pin. A case that must fail cannot be a case of the test runner (it
compares output and treats an error as a failure), so the failing wirings are
Rust unit tests. Commit `Cargo.lock`, as for any program.

## Testing

```console
$ kiln plugin test                 # build, run each case, compare with golden/
$ kiln plugin test --update        # rewrite golden/ from the output
$ cargo test                       # the same cases, as a Rust test
$ KILN_UPDATE=1 cargo test         # rewrite golden/ from cargo test
```

`kiln plugin test` also runs each case twice and fails when the two runs
differ, and runs it as `protoc` would, where the plugin runs kiln itself, and
fails when that output differs. Under `protoc` the graph has no spans, the
facts have no `at`, and files that are only imported have no comments, so the
output must not depend on them.

See [the plugin contract](https://github.com/the-protobuf-project/kiln/blob/main/docs/plugins.md).
