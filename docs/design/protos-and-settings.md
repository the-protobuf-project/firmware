# Firmware: design, parts 7 and 8

**Status:** draft, step 3 (Depth). Part 7 (the standard protos) and part 8 (configuration). Design only. Nothing is built, and nothing in this file has run on a board. "Compiled" is not "tested". "Ran on this computer" is not "ran on a board".

**What was read.** [shape.md](shape.md) parts 1 to 6 (part 6 in full); the index is [design.md](../design.md). The first draft was changed to agree with the lead's rulings of 27 December (settings defaults in `firmware.yaml`, `settings_allowed`, identity, the device id, the parking defaults, the refusals). The real protos: `proto/` (README.md, link.yaml, link.lock, `tpp/firmware/v1/*.proto`) and `examples/parking/proto/`. `design/prefix/README.md` and `design/commands/README.md` (section "Sizes: Link's number and nanopb's"). `design/parking/README.md` (deep sleep: the settings copy in the retained block) and [power.md](power.md) decision 4. [pico-store.md](pico-store.md). [updates-and-security.md](updates-and-security.md) parts 12 and 13. [safety-and-faults.md](safety-and-faults.md) (its rows on the store and on Safe). Link as two read-only snapshots: link at `60d1346` and runtime-cpp at `ae96e81`. Two vendor pages (ESP-IDF NVS, arduino-esp32 Preferences) were read through a summarising fetch tool, so a quote from them is the tool's reading.

**What was run for this file.** Every run was on this computer, in scratch copies; nothing in the repository was written. Marks of the form [measured: R4] point to this table. PLUGIN is `protoc-gen-link` built offline from link `60d1346`. NB is the nanopb 0.4.9.3 folder. INC stands for the include folders that hold `buf/validate`, `google/api` and `google/rpc`.

| # | what was run | result |
|---|---|---|
| R1 | `kiln -D warnings -I .` in a copy of `proto/` (kiln 0.3.0) | exit 0, no output |
| R2 | the same in a copy of `examples/parking/proto/` | exit 0, no output |
| R3 | the same in one tree that holds both (what a product has) | exit 0, no output |
| R4 | `protoc --plugin=protoc-gen-link=$PLUGIN -I . $INC --link_out=OUT --link_opt=target=cpp+nanopb,config=link.yaml,lock=link.lock,lock_mode=check,api=service,role=device tpp/firmware/v1/*.proto` in a copy of `proto/` | exit 0. The lock is not stale. Link's bounds: request 132, response 240, event 60, `kMaxMessage` 240 |
| R5 | the same with `target=contract` | exit 0. Row 32: channel 2, acknowledged, deadline 5000 ms. Row 33: channel 1, best effort, device to host |
| R6 | nanopb on the same files, the `_size` macros of the generated headers | `ExecuteCommandRequest` 168, `ExecuteCommandResponse` 240, `PublishEventRequest` 65 |
| R7 | for every request member (17), reply member (18) and event member (5): a message with every field at its limit, written as text, encoded by `protoc --encode`, decoded by nanopb with the real generated structs, encoded again by nanopb into a buffer of 244 bytes | 40 of 40 give the same bytes. The largest is 240. A buffer of 240 takes it, a buffer of 239 fails with "stream full" |
| R8 | a product run (`parking` and `tpp` together), with no lock, with `proto/link.lock`, and in check mode against `proto/link.lock` | see 7.1 |
| R9 | one change at a time in a scratch copy, then R1 | see 7.4 |
| R10 | a member 18 (`health_again`) added to the request oneof, then R4 | exit 0: the lock is not stale. Names digest the same, schema digest changed |
| R11 | nanopb decodes the bytes `92 01 00` (member 18, empty) and `82 01 00` (member 16) with the real structs | decode ok in both. `which_command` is 0 and 16 |
| R12 | one change at a time in the bounds of a scratch copy, then R4: a `string` or a `repeated` without a bound; `bytes_value` at 17 and at 20 bytes; the range of `PinSetupCommand.pin` removed; the range of `SettingWriteCommand.number` removed | see 7.3 |
| R13 | SHA-256 of the text `id\|kind\|name\|input\|output` of the two rows, first 4 bytes | `3cf95e58` and `8c48e44f`: the two hashes of `link.lock` |
| R14 | a search of both proto sets for "disable", "api-linter" and "kiln:", and a search for `kiln.yaml` and `buf.yaml` | no match, no file |
| R15 | `protoc --encode=parking.v1.Settings` with every field at its largest value | 15 bytes |

R1 to R3 passed because no rule is turned off (7.4).

Short names (the others are those of design.md):

| short | place |
|---|---|
| D | docs/design/shape.md (parts 1 to 6) |
| PR | `proto/`: README.md, link.yaml, link.lock, `tpp/firmware/v1/*.proto` |
| PK | `examples/parking/proto/` |
| PFX, CM | `design/prefix/README.md` and `design/commands/README.md` |
| PS, US, SF | pico-store.md, updates-and-security.md, safety-and-faults.md |
| A1 | the note "where Link stands" of this step (Link 60d1346, runtime-cpp ae96e81) |
| lk:, rt: | link at 60d1346 and runtime-cpp at ae96e81 |
| IDF NVS | https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32s3/api-reference/storage/nvs_flash.html |
| ARD | https://docs.espressif.com/projects/arduino-esp32/en/latest/api/preferences.html |

---

## 7. Protos

### Decision

1. **One standard service, two rows, for ever.** `tpp.firmware.v1.Device` has the call `ExecuteCommand` and the device-to-host topic `PublishEvent`. They are the first two rows of every product's `link.lock`, ids 32 and 33. A third method is never added [checked: PR README.md:3-14; PR tpp/firmware/v1/device.proto:20-24].
2. **It grows only by members of a oneof.** The four oneofs are `command` (request), `reply` (response), `event` and `BatchStep.command` [checked: PR README.md:12-14]. `BatchResult.reply` follows `BatchStep.command`. A reply member has the number of the command it answers. A number is never reused.
3. **A product run starts from `proto/link.lock`.** The product's own rows are appended after the two standard rows.
4. **Every field that can grow has a bound,** and the largest message of the service is 240 bytes. `max_message` is 244.
5. **The event topic is best effort.** Nothing depends on an event arriving. Every fact an event carries is also readable by a command.
6. **Sensor data is the product's.** Link has no sensor model today. A product defines its own messages and its own service, and its rows come after the standard two.
7. **Update commands are reserved, not defined.** Numbers 20 to 23, in the request and in the response. Part 12 defines them.

### 7.1 The two rows

| id | kind | method | input | output | hash | Link's data of the row |
|---|---|---|---|---|---|---|
| 32 | call | `ExecuteCommand` | `ExecuteCommandRequest`, at most 132 bytes | `ExecuteCommandResponse`, at most 240 | `3cf95e58` | channel 2, acknowledged, deadline 5000 ms |
| 33 | topic, device to host | `PublishEvent` | `PublishEventRequest`, at most 60 | `PublishEventResponse`, no fields, 0 | `8c48e44f` | channel 1, best effort |

[checked: PR link.lock:4-17; measured: R4, R5.]

**What the hash covers.** The first four bytes of SHA-256 of the text `id|kind|name|input|output` [checked: A1 `3; lk:plugin/src/digest.rs:13-16; measured: R13, the text of both rows gives the two hashes of the lock]. It does not cover direction, channel, deadline, delivery, sizes or the fields inside a message [checked: A1 `3]. So:

- The two method names and the four message names never change, and no method is added. A renamed message is a new row, and the table of every old device diverges from the new one.
- A new member of a oneof changes no row and no names digest. It does change the **schema digest**, because the digest covers every field number and type of every message reached [measured: R10: schema digest `0xfa2cd68b` became `0xb1b304ed`, names digest stayed `0x811e0bebu`, check mode accepted the old lock].
- The channel, the delivery and the deadline of the two rows are **fixed as well**. No digest sees a change of them, so the handshake would not tell a device and a tool apart [decision, from A1 `3].

**Why a product run must start from `proto/link.lock`.** Link orders the rows of a first run by full method name, not by service [checked: A1 `3; lk:plugin/src/lock/assign.rs:62-63]. `parking.v1` sorts before `tpp.firmware.v1`. What the run gave:

| run | rows | result |
|---|---|---|
| no lock | 32 `parking.v1.Parking.GetBay`, 33 `ReportBay`, 34 `tpp...ExecuteCommand`, 35 `PublishEvent` | the standard rows have the hashes `a72c17cd` and `28baa0a1`, because the id is part of the hashed text. A tool with the two standard rows diverges in its first row: agreed count 0, every id refused on both sides [measured: R8; checked: PFX test 3; lk:docs/spec.md:789, 795] |
| `lock=link.lock` (the standard lock), `lock_mode=update` | 32 and 33 unchanged, 34 `GetBay`, 35 `ReportBay` | the result equals `examples/parking/proto/link.lock` byte for byte [measured: R8, diff empty] |
| the same lock, `lock_mode=check`, for a product | refused: "link.lock is stale: entry 34 parking.v1.Parking.GetBay would be added" | the first product run is an update run. Later runs check against the product's own lock [measured: R8] |

A product also copies the lines of `proto/link.yaml` into its own `link.yaml`, because a link has one [checked: PK link.yaml:1-2].

**What a tool sees.** A general tool (the control tool, a phone application) is built from the standard protos alone and has two rows. A parking sensor has four.

| | the tool | the parking sensor |
|---|---|---|
| names digests d(1), d(2) | `0x6acb1595`, `0x811e0bebu` | the same two, then `0xf435b5a8`, `0x46aa9207` [measured: R8] |
| schema digest | `0xfa2cd68b` | `0x8317527e`: it covers the parking messages too [measured: R8] |
| agreed count | min(2, 4) = 2: ids 32 and 33 work [checked: lk:docs/spec.md:789] | 2 |
| what the application is told | `SchemasDiffer`, then `Open` with 2 | `SchemasDiffer`, then `Open` with 2 [checked: PFX test 1, which ran with a stand-in general proto of the same shape, not with these protos] |

- **`SchemasDiffer` comes every time.** The schema digest covers all messages of the run, so a tool with fewer messages differs from every product, and a device with one more member differs from a tool built before it (R10). The application of the tool and of the device ignores `SchemasDiffer` for the standard service. Only `NamesDiffer` or an agreed count of 0 is a failure [checked: A1 `3].
- The tool cannot see how many rows the device has. Link tells a side only the agreed count; the device sees its own longer table [checked: PFX "Findings"; A1 `3]. Both points are asked of Link (LINK-NEEDS entry 3); meanwhile the tool ignores `SchemasDiffer` for the standard service.

**What an old device does with a member it does not know.** The wire is fine: protobuf skips a field it does not know. nanopb decodes the request and sets no member: for the bytes of an empty member 18 the decode succeeded and `which_command` was 0, and for member 16 it was 16 [measured: R11]. The standard code of the runner (not written) then answers with the reply member `unknown` (30), status UNIMPLEMENTED, and the number is lost [checked: PR README.md:43-45; PR tpp/firmware/v1/info.proto, `UnknownReply`]. The host knows what it sent. A host avoids the question: it sends `supported` (member 2) first. Its reply has one flag for each command, with the number of the command, so a new member is a new flag [checked: PR tpp/firmware/v1/info.proto, `SupportedCommands`]. The other direction is the same: an old host that gets a reply or an event member it does not know sees no member set and ignores it.

### 7.2 Every member

Sizes are the largest encoded size of the member's own message (every field at its limit), without the 2 to 4 bytes of the oneof's tag and length [measured: R7]. Every reply message starts with `status` (a `google.rpc.Code`) and `text` (at most 24 bytes, for a person) [checked: PR README.md:43-44].

**Commands** (`ExecuteCommandRequest.command` and the reply with the same number):

| # | member | what it does | reply (bytes) | request (bytes) | in a batch | over a radio, by 13.3 |
|---|---|---|---|---|---|---|
| 1 | `describe` | board, chip, framework, build, firmware version, reset reason, life state, uptime, device id | `DescribeReply` 180 | 0 | no | read: allowed |
| 2 | `supported` | one flag for each command the device handles | `SupportedReply` 66 | 0 | no | read: allowed |
| 3 | `pin_setup` | mode, safe level, PWM frequency of a pin | `PinSetupReply` 28 | 11 | yes | refused |
| 4 | `pin_write` | drives an output pin, optional hold of at most 1 hour | `PinWriteReply` 28 | 15 | yes | refused |
| 5 | `pin_read` | the level of a digital pin | `PinReadReply` 30 (adds `level`) | 2 | yes | read: allowed |
| 6 | `pin_watch` | starts or stops `pin_changed` events for a pin | `PinWatchReply` 28 | 4 | yes | refused |
| 7 | `analog_read` | millivolts of an analog input, 0 to 65535 | `AnalogReadReply` 32 | 2 | yes | read: allowed |
| 8 | `pwm_write` | the ratio of a PWM output, 0 to 1000 per mille | `PwmWriteReply` 28 | 5 | yes | refused |
| 9 | `setting_list` | four settings of a page, from the number after `last_number`; `next_number` 0 ends the list | `SettingListReply` 146 | 6 | no | read: allowed |
| 10 | `setting_read` | one setting by field number | `SettingReadReply` 48 (adds `value`) | 6 | yes | read: allowed |
| 11 | `setting_write` | one setting by field number | `SettingWriteReply` 28 | 26 | yes | refused |
| 12 | `settings_reset` | every setting to its default | `SettingsResetReply` 28 | 0 | yes | refused |
| 13 | `health` | counters, crash record, faulty parts, battery | `HealthReply` 146 | 0 | no | read: allowed |
| 14 | `log_read` | up to 3 log lines after a sequence number | `LogReadReply` 208 | 8 | no | read: allowed |
| 15 | `log_level` | how much the device logs | `LogLevelReply` 28 | 2 | yes | refused |
| 16 | `restart` | restarts after at most 60 s; the reply comes first | `RestartReply` 28 | 10 | yes | refused |
| 17 | `batch` | one to four steps; every step runs; a result for each | `BatchReply` 236 | 120 | not in itself | refused whole when a step writes |
| 20 to 23 | reserved | update commands (7.7) | | | | refused (13.3) |
| 30 | `unknown`, reply only | the device does not know the command, or does not allow it in a batch | `UnknownReply` 28 | | | |

[checked: PR tpp/firmware/v1/device.proto:49-130, batch.proto:31-105; US 13.3; measured: R7 for every size.] `pin_setup`, `pin_watch` and `log_level` are refused over a radio because they count as writing (13.3).

**Events** (`PublishEventRequest.event`, on the topic):

| # | member | when | bytes | the same fact by command |
|---|---|---|---|---|
| 1 | `pin_changed` | a watched input pin changed its level | 4 | `pin_read` gives the level now. A pulse shorter than the loss is not recoverable |
| 2 | `log_line` | the device wrote a log line | 58 | `log_read`: the lines have sequence numbers, so a gap shows |
| 3 | `started` | the device started: reset reason, firmware version, life state, start count | 28 | `describe` and `health`. `start_count` shows a missed start |
| 4 | `fault` | kind (part, store, battery, overload), part name, text | 42 | `health`: `faulty_parts`, `store_failures`, `dropped_posts`; `describe`: the life state |
| 5 | `setting_changed` | a setting changed, by a host or by the device | 26 | `setting_read` |

[checked: PR tpp/firmware/v1/device.proto:135-147, events.proto; measured: R7.]

**Not a member of the standard service:** sensor values (7.5), and everything a product's own service has.

### 7.3 Bounds and the largest message

**The rule.** Every `string` has `max_bytes`, every `bytes` has `max_len`, every `repeated` has `max_items`, every number has a range, every `Duration` has an upper limit [checked: PR README.md:66-67]. The fields that can grow:

| field | bound |
|---|---|
| `text` of every reply, `FaultEvent.text` | 24 bytes |
| `DescribeReply`: `board`, `chip`, `framework`, `build`, `firmware_version`, `device_id` | 24, 16, 16, 24, 16, 16 bytes |
| `LogLine.text` | 48 bytes |
| `FaultEvent.part`, each name in `HealthReply.faulty_parts` | 12 bytes; at most 4 names |
| `SettingValue.bytes_value` | 16 bytes |
| `SettingListReply.entries`, `LogReadReply.lines` (and `max_lines` 1 to 3) | at most 4, at most 3 |
| `BatchCommand.steps`, `BatchReply.results` | 1 to 4, at most 4 |

[checked: PR tpp/firmware/v1/*.proto.]

**What enforces it.** Link, at generation. A `string` with no bound: "string has no bound; add (buf.validate.field).string.max_len". A `repeated` with no bound: "repeated has no bound; add (buf.validate.field).repeated.max_items". A message that can exceed `max_message`: with `bytes_value` at 20 bytes the plugin said "ExecuteCommandResponse: needs at most 256 bytes, max_message is 244"; at 17 bytes it accepted (244) [measured: R12]. A `bytes` without a bound was not tried [assumed: the same refusal]. **A number without a range is accepted:** with the range of `PinSetupCommand.pin` removed the plugin exited 0 [measured: R12]. Link reads a range to tighten the count of a number: with the range of `SettingWriteCommand.number` removed, the bound of the request rose from 132 to 144 [measured: R12]. nanopb counts an `int32` at 10 bytes whatever the range [checked: CM "Field by field"]. So "every number has a range" is a rule of this design that **nothing checks** (Open 1).

**The largest messages.**

| message | Link's bound | nanopb `_size` | the largest valid message built |
|---|---|---|---|
| `ExecuteCommandRequest` | 132 | 168 | 123: a batch of four `setting_write` with 16-byte values |
| `ExecuteCommandResponse` | **240** | **240** | **240**: a batch of four `setting_read`, each with a 24-byte text and a 16-byte value |
| `PublishEventRequest` | 60 | 65 | 60: a `log_line` with 48 bytes of text |

[measured: R4, R6, R7.] nanopb's number is never below Link's (the build rule of CM: the build fails when a nanopb struct is smaller than Link's bound), and here it is not [checked: CM "The build keeps the rule"; measured: R4, R6]. The generated glue that would hold this check is not written.

**Why 240.** A `BatchResult` holding a `setting_read` is 50 bytes. Four of them with their tags and lengths are 4 x 52 = 208. The `status` and `text` of the `BatchReply` are 28. That is 236. The member `batch` is number 17, so its tag has 2 bytes, and 236 bytes need a 2-byte length: 240 [estimate: arithmetic; equal to the measured 240].

**What was run again** (`proto/README.md` says 240 in Link and 240 in nanopb, and gives no command). R4: Link's plugin accepts the lock and says 240. R6: nanopb's macro says 240. R7: the 40 messages with every field at its limit were encoded by `protoc`, decoded and encoded again by nanopb into a buffer of 244 bytes, and the bytes were the same in all 40. The largest was the batch, 240 bytes. A buffer of 240 took it; a buffer of 239 failed with "stream full". `protoc --decode` of those 240 bytes shows four `setting_read` results.

**What this does not prove.** It covers messages that obey the ranges. nanopb writes a negative number in 10 bytes and checks no range when it encodes, so a message that breaks a range can be longer. In form B of CM it was 281 to 377 bytes [checked: CM "A message that breaks the buf.validate rules"; not repeated here]. What stops it: the handler checks every request value, and the buffer has Link's size, so an encode that is too long fails and writes nothing past the buffer [checked: CM, same section]. **Rules for the next member** [checked: PR README.md:56-67]: a reply that can be a batch result is at most 48 bytes in Link's count; any other reply or command at most 240; in the oneof of the largest messages no ranged number in the member that is the largest.

### 7.4 Where a lint rule forced a shape

No rule is off. A search of both proto sets for "disable", "api-linter" and "kiln:" found no match, and neither set has a `kiln.yaml` or a `buf.yaml` [measured: R14]. The run is `kiln -D warnings`, so every warning is an error, and it exits 0 on the standard protos, on the parking protos and on both together [measured: R1 to R3].

How the table was made: one change at a time in a scratch copy, then `kiln -D warnings -I .` [measured: R9]. The rule is the one kiln printed.

| rule | shape it forced | the change that fired it |
|---|---|---|
| `core::0127::http-annotation` | both methods carry `google.api.http`, also the topic | the annotation removed from `PublishEvent` |
| `core::0136::http-body` | `post` with `body: "*"` | the body removed; a `get` with a body |
| `core::0136::http-uri-suffix` | the path ends in `:executeCommand` and `:publishEvent` | `/publishEvent` with a slash |
| `core::0136::request-message-name` | the inputs are `ExecuteCommandRequest` and `PublishEventRequest` | `ExecuteCommandArgs` |
| `core::0136::response-message-name` | `PublishEventResponse` is an empty message of its own, not `google.protobuf.Empty` | `Empty` as the output |
| `core::0141::forbidden-types` | no unsigned type: `SettingValue.unsigned_value` is `int64` with the range 0 to 4294967295; a setting of the parking sensor is `int32` | `uint32` in `types.proto` and in `Settings` |
| `core::0142::time-field-type` | times are `google.protobuf.Duration` (`uptime`, `hold`, `delay`, `state_age`). A number named `*_ms` or `*_seconds` is refused; a setting in seconds is named `*_s` | `delay_ms`, `measure_interval_ms`, `measure_interval_seconds` fired; `measure_interval_s` and `measure_interval` passed |
| `core::0126::unspecified` | every enum starts with `*_UNSPECIFIED = 0`, so a field that must be set has `not_in: [0]` | `LEVEL_NONE = 0` |
| `core::0203::field-behavior-required` | every field of a message that a method reaches has `google.api.field_behavior` | `pin` without it |
| `core::0192::has-comments` | every field has a comment | a field without one |
| `core::0123::resource-annotation`, `core::0203::resource-identifier-only` | `Bay` has a `google.api.resource` annotation and an IDENTIFIER `name` | the annotation removed |
| `core::0131::request-unknown-fields` | `GetBayRequest` holds only `name` | a field `x` added |
| `core::0131::request-name-required`, `core::0132::request-parent-required`, `core::0132::request-required-fields`, `core::0158::request-page-size-field`, `core::0134::request-mask-required` | **a name is the shape:** a message named `Get...Request`, `List...Request` or `Update...Request` is read as the request of a standard method. So the command messages are `*Command` and the replies `*Reply` | `GetSettingRequest`, `ListSettingsRequest`, `UpdateSettingRequest` fired these |

Not forced today, kept anyway: a rename of every `*Command` to `*Request` and every `*Reply` to `*Response` **passes** [measured: R9]. The names stay so that a future member such as a command `GetFoo` cannot fall into the rows above. Not forced either: the prefix of an enum value in the parking sensor (`FREE` for `STATE_FREE` passed).

**A blind spot.** kiln checks the messages that a method reaches. `parking.v1.Settings` is reached by none. A `uint32` there fires `core::0141::forbidden-types` (a type rule applies to every message), but removing `field_behavior` or a range from a field of `Settings` passes [measured: R9]. Nothing today checks that `Settings` is flat, has only the four allowed types, or has a range for each field (8.4, Open b1).

### 7.5 Sensor data

Link has no sensor model. Its spec lists "Sensor data model" under room for later work, and the runtime and the plugin have no sensor message except the starter's example `acme.thermo.v1` [checked: A1 `2; lk:docs/spec.md:1006]. So a product defines its own. The parking sensor does [checked: PK parking/v1/parking.proto:22-36, 37-120]:

| | |
|---|---|
| service | `Parking`: `GetBay` (call, id 34) and `ReportBay` (topic, device to host, id 35) |
| the bay | `Bay` (`name` "bay", `upper`, `lower`); `BayLevel`: `state` (unknown, free, occupied), `distance_mm` 0 to 10000, `state_age` |
| the report | `ReportBayRequest`: the `Bay`, a `reason` (change, heartbeat, start), a `sequence` from 1 that wraps from 2147483647 to 1 |
| Link's bounds | `GetBayRequest` 10, `Bay` 72, `ReportBayRequest` 82 [measured: R8] |

The sensor report is **not** an event of the standard service. It has its own topic with a `sequence` and a `reason`, so the standard service has no member for any sensor and never needs one. A model that Link may define later would be a service appended to the product's table, not a third standard row.

### 7.6 The event topic is best effort

**What Link does.** `PublishEvent` has the delivery `best_effort`, the default of a topic [measured: R5; checked: lk:docs/generator.md:94]. A best-effort message arrives zero or one time. A lost packet loses the message. A lost fragment loses the message. The sender gets no completion, so nothing tells the device it was lost [checked: lk:docs/spec.md:25, 479-480, 758]. While the link is not Open a send is refused on the spot and nothing is kept [checked: lk:docs/spec.md:473]. A receiver that has no handler drops it [checked: lk:docs/spec.md:516].

**What can be lost.**

- Every event that is raised while the link is not Open: in LinkWait, in LinkLost, in Updating, and in Safe when no peer is connected.
- An event whose packet is lost on the transport (UDP, Bluetooth), or whose fragment is lost.
- An event that the device itself drops because its queue of posts is full. That is counted: `dropped_posts` in `health`, and a `fault` event of kind overload (which can be lost too).

**What the design does.**

1. **Nothing depends on an event.** No fact lives only in an event. The last column of the table in 7.2 names the command that gives each one.
2. **After every Open the host reads, and does not wait for events:** `describe`, `health`, and the product's own reads (for the parking sensor `GetBay` and the settings). This is the rule for a host that was away, for one that just connected, and for one that sees a gap [decision].
3. **A gap is visible where it matters.** `LogLine.sequence`, `StartedEvent.start_count` and the parking `ReportBayRequest.sequence` count. The standard events `pin_changed`, `fault` and `setting_changed` have no number: a host that needs them exactly reads `pin_read`, `health` and `setting_read`, after Open and from time to time. No field is added for this now [decision].
4. **A slow loss is visible by a heartbeat.** The parking sensor reports every 900 s when nothing changed (default of `heartbeat_s`), so a silent sensor is a missing report [checked: PK parking/v1/parking.proto:143-148].
5. A product that needs acknowledged delivery for its own topic can say `delivery: acknowledged` for that method in its `link.yaml` [checked: lk:docs/generator.md:111]. The standard `PublishEvent` stays best effort [decision].

### 7.7 Update commands

The numbers 20 to 23 are `reserved` in `ExecuteCommandRequest` and in `ExecuteCommandResponse`: `update_begin` (20), `update_chunk` (21), `update_finish` (22), `update_confirm` (23) [checked: PR tpp/firmware/v1/device.proto:45-48, 86, 130]. No message is defined. `SupportedCommands` has no flag for them. `BatchStep` does not allow them: a command may be a step only if its reply fits in a result [checked: PR tpp/firmware/v1/batch.proto:27-30]. Part 12 defines them. A device that lacks them answers `unknown` (7.1), and the host sees the same from `supported`. Until then protoc refuses any other use of these numbers.

### Rejected

**One service for each area, each with its own methods** (a `Settings` service with `Read` and `Write`, a `Pins` service, an `Update` service).

### Why

- **The table of every older product would diverge.** All services of one application share one table and one lock. A new standard service is appended at the end of each product's lock, at a different position in each product. A tool with the new row then differs from every product that added it at another place, and a diverged table disables every id [checked: D part 6, "The rule that decides"; lk:docs/spec.md:789, 795; measured: R8, the standard rows after the product's rows have other hashes]. A new method in an existing standard service does the same.
- **A member of a oneof costs no row** and no names digest (7.1). So a tool with two rows works with every device for ever, and the general commands can still grow.
- **The measured cost of many methods is real.** In CM, form C (a method for each command) was 14% larger in code on the Cortex-M33 than form B (9,824 B against 8,644 B), and its dispatch was 2.5 times larger (2,207 B against 880 B) [checked: design/commands/README.md:44, 65 and 92; D part 6, "The measured table": the B column after the fix of step 3; the table of step 2 had 8,544 B and 806 B].
- **What it costs us:** kiln sees two methods, and the member names are not checked by the rules for methods (7.4). The check of a member is the size build (7.3) and review.

### Decided since the first draft (part 7)

- **The device id in `describe`.** `DescribeReply` has the field: `bytes device_id = 11`, at most 16 bytes, empty when the device has no identity. The reply is 180 bytes in Link and in nanopb (162 before the field), below the 240 of the largest message, and it is not a batch step [checked: proto/README.md:68-69; proto/tpp/firmware/v1/info.proto:60-64].
- **`pin_setup`, `pin_watch` and `log_level`** count as writing: over a radio they are refused, with the rest, unless `dev_open_radio` is on (13.3).
- **The parking defaults** of a battery product are 30 s, 900 s, 600 mm, 900 mm and 3, with `measure_interval_s` (1 to 3600) and `heartbeat_s` (10 to 86400); the unit is forced by 7.4. The comments of `parking.proto` say so [checked: examples/parking/proto/parking/v1/parking.proto:135-168]. The sketch [`design/parking`](../../design/parking/README.md) runs on them.

### Open

1. **Numbers have no check.** `proto/README.md` line 66 says Link refuses a proto without a range for every number. It refuses a string, bytes or repeated without a bound; a number without a range is accepted, and counted wider [measured: R12]. Nothing else checks it. The README should say so, and the generator of part 14 (the plugin, written in the first build) checks it.
2. **"Fits the 244 bytes of one Bluetooth packet" is not true for every message.** `proto/README.md` line 59 and `link.yaml` line 4 say so. A packet of 244 bytes holds a PUBLISH with 4 bytes of header, so 240 bytes of event fit. A REPLY has 6 bytes of header, so 238 bytes fit; a REQUEST with a deadline of 5000 ms has 8, so 236 [estimate: arithmetic on lk:docs/spec.md:1546-1566, with a unit of 244 bytes from the 247-byte packet of a Bluetooth LE link; not measured]. Only a batch of four `setting_read` at the limit reaches 239 or 240 in a reply; the next largest reply is 211 bytes with its wrapper. Link fragments a longer message, so nothing breaks; the second packet costs time. With Link's encryption a sealed packet adds 21 bytes, and at a unit of 244 the inner packet holds 223 [checked: lk:docs/spec.md:1570]. Whether `max_message` should be lower is for the owner.
3. **`BatchStep` and `BatchResult` do not reserve 20 to 23.** A later member could take them. Proposal: add `reserved 20 to 23;` to both.

---

## 8. Configuration

### Decision

Three kinds of configuration, kept apart in three places, with three sets of rules. The word "settings" is only for the third.

1. **Fixed when building** (`firmware.yaml`: board, wiring, names, transports, safe values). It is in the image.
2. **Set once per device** ("identity": device id, keys, calibration). It has its own storage area that neither an update nor a settings reset erases. It is written over a cable before the device is sealed and is read-only after. Keys never go over Link. A damaged identity puts the device in **Safe**, and the device says so. A damaged calibration gives **defaults and a fault flag**. Fuses are never burned, so identity is readable by anyone who holds the board.
3. **Changed over Link** ("settings"): **one flat message `Settings`** in the product's proto, scalars only, each with a range. The general commands `setting_list`, `setting_read`, `setting_write` and `settings_reset` name a setting by its field number, so a tool that knows only the standard service can change any product's settings. Generated glue checks the range, asks the application's `settings_allowed(next)` when it has one, stores the message (a version and a CRC around the encoded bytes) and then calls the application's `settings_changed()`. A setting that is damaged, or out of range after an update, takes **its default**. Settings are **kept across an update** and **written only on change**. A device that sleeps deep keeps a copy of the decoded message in the retained block, so a wake reads no flash; a damaged block, and the first Boot after an update, read the store again (8.4).
4. **Over a radio a settings write is refused** until Link has encryption, unless the development switch is on (13.3). For the parking sensor that means the interval is not changed over Bluetooth (8.4).

### 8.1 Three kinds in one table

| | **1. Fixed when building** | **2. Identity** (once per device) | **3. Settings** (over Link) |
|---|---|---|---|
| **what is in it** | board, wiring (pins, part names), transports, safe values, build switches (`dev_open_radio`, `libraries`); the defaults of settings and of calibration (8.2) | device id; keys; calibration | the message `Settings`: scalars, each with a range and a default. Parking: 5 fields |
| **where it is stored** | in the image: the app partitions on ESP-IDF and arduino-esp32, the image slot on the Pico. Never in the store | its own area, apart from the store and from the app slots. ESP-IDF: the NVS partition `ident`. Arduino: the same partition when the sketch's partition table has it. Pico: not designed | ESP-IDF and arduino-esp32: NVS, partition `nvs`, namespace `tpp`, one key. Pico: the Pico store, one key (pico-store.md). A device that sleeps deep also keeps a copy in the retained block (8.4) |
| **who may change it, and how** | the owner, by editing `firmware.yaml` and building. It arrives by an update or by a cable. Nobody over Link | whoever holds a cable, before sealing, with a tool of ours (not written). After that no Link command and no firmware function writes it. Keys are never read or written over Link | any host over Link with `setting_write` by field number, if the transport allows (cable, memory: yes; radio: refused until Link has encryption, unless `dev_open_radio`). The application, through the glue |
| **when it is damaged** | it cannot be damaged apart from the image. A damaged image fails the image check (part 12) and the boot loader goes back to the other slot | **identity** (id, keys): **Safe**, and the device says so. **Calibration**: defaults and a fault flag | the record fails its CRC or has an unknown version: every field takes its default. A field out of range, or of the wrong type: that field takes its default |
| **what an update does** | replaces it with the new image | nothing. The update writes only the other slot [checked: US 12.5] | nothing: kept. A new field has its default. A removed field is dropped. A narrowed range puts the field to its default. The copy in the retained block is not trusted after an update: the store is read (8.4) |
| **what a reset to defaults does** | nothing. There is nothing to reset | nothing. `settings_reset` writes none of it | erases the stored message: every field takes the default of the running image |

[Rows 4 to 6 for identity: US 12.5, D part 4 (Check, Safe), 13.5.]

### 8.2 Fixed when building

`firmware.yaml` holds what the owner knows when the image is built: the board, the wiring (which part is on which pin, with the safe value of each output), the Link transports, the build switches. It becomes constants and tables in the image [checked: D part 5, "What is generated, and by what"]. Nothing reads `firmware.yaml` today [checked: D "Blink", "What ran and what did not"].

- **Damaged:** the file is checked at build (D part 2 has the first check: wake pins of one level). At run time the values are code, so they are as damaged as the image is. The image check of part 12 covers them.
- **An update replaces them** with the image. A new wiring needs a new image.
- **A reset changes none.**

**The defaults live here (decided).** The comments of `parking.proto` give each default for a person. A generator cannot read a comment. So `firmware.yaml` has a block `settings:` (field name, default) and a block `calibration:`. The build (`fw check`, part 15) checks that every field has a default and that the default is in the range of the proto. The comment of the proto repeats the default for people, and the build checks that the two agree where it can. The default is the value of a device that nobody has written to.

### 8.3 Identity

**Decision.** Identity is two records in its own area: `identity` (device id and keys) and `calibration`. Each record is a version byte, a length, the bytes, and a CRC-32 over the three. Calibration is a product message of the same shape as `Settings` (flat, scalars, a range and a default for each field), written over the cable, not changed over Link.

**Why two records.** The answers to damage differ (below), and a bad calibration must not make the device id unreadable.

**Read-only by construction.** Part 2's hw table has `tpp_hw_store_get`, `put` and `erase` [checked: D part 2, storage rows]. A store function can write, so identity does not live in the store. It gets **one** hw function, `tpp_hw_ident_get(key, buffer, *len)`, with no put and no erase (decided; part 2's table gets this row). No code of the firmware can write identity, because no function exists for it.

**Written over a cable, then sealed.** A tool of ours (not written) builds the image of the area from a file and writes it with the framework's flash tool: on ESP-IDF to the offset of the partition `ident`, on the Pico with picotool to its sector [assumed: the tool names for ESP-IDF were not read; picotool is on this computer]. A device is **sealed** when both records read back with a good CRC. A device is not sealed again by software.

**Keys never go over Link.** No command reads or writes a key. A key is never a setting: `setting_list` and `setting_read` return every value of `Settings`, and Link has no encryption today [checked: US 13.1]. No check enforces this yet; until the generator exists it is a rule for the reviewer (Open b1).

**Fuses are never burned, so the area is readable and writable with the board in hand** [checked: US 13.5]. The area is read-only against the firmware's own mistakes and Link's commands. It is no protection against a person with a cable, and a copy of the flash is a clone of the device. Part 13 says the same.

| damage | what it is | what happens |
|---|---|---|
| **identity damaged** | no record, an unknown version, a wrong length, a bad CRC, or a value out of its range | **Check goes to Safe** [checked: D part 4: Check goes to Safe when storage is broken]. All pins are safe, the application and the parts do not start. A device with a wrong id or a wrong key must not talk as if it were right |
| the device says so | | `describe` shows `life_state` SAFE. One `fault` event of kind `STORE` with the text "identity" is sent (best effort, 7.6). `health.store_failures` counts it. The beacon's health byte shows Safe [checked: SF, "In Safe the transports are open and the beacon runs with the health byte"] |
| nothing repairs it in the field | | A restart, an update and `settings_reset` do not write identity. After `safe_retry` the device tries Boot again and Check fails again. Only a cable repairs it |
| **calibration damaged** | the same list, for the calibration record | the part runs with the **default** calibration of `firmware.yaml` (8.2), and a **fault flag** is raised: the part's name is in `health.faulty_parts` and one `fault` event of kind `STORE` names the part. The device goes on [proposal; the proto has no dedicated flag: Open b8] |

**The device id is shown by `describe`** (decided; the field is `device_id = 11` of `DescribeReply`, `bytes`, at most 16: 7.2, b2). Calibration is read by a method of the product, if it wants one. Nothing here designs it.

**A board for development has no identity.** The development switch `dev_identity` in `firmware.yaml` (beside `dev_open_radio`) is decided. The device id is then the chip's own unique id, there are no keys, calibration takes its defaults, the build prints a warning and `describe` says so. Without it a bench board would stay in Safe.

### 8.4 Settings

#### The shape

**One message named `Settings` in the product's proto, flat.** The field number is the setting's id. A setting has one of four types, and the type decides the member of `SettingValue` that carries it [checked: PR README.md:49-54; PR tpp/firmware/v1/types.proto:13-35]:

| proto type of the field | member of `SettingValue` | range |
|---|---|---|
| `bool` | `flag` | no range needed |
| `int32`, or an enum | `signed_value` | `buf.validate` range; an enum has `defined_only` |
| `int64` used as an unsigned 32-bit number | `unsigned_value` | 0 to 4294967295 (no unsigned type, `core::0141::forbidden-types`) |
| `bytes` | `bytes_value` | at most 16 bytes |

Nothing else: no string, no float (use a scaled integer: millimetres, not metres), no nested message, no `repeated`, no `oneof`, no map. Flat keeps the number of a field its whole address, and the reply of `setting_read` at 48 bytes, so that it can be a step of a batch (7.3).

Rules for the proto of a product:

- Each field has a range and a default, and a comment that says both (the parking sensor does).
- **A range that includes 0 needs `optional`.** An unset field decodes as 0, and 0 would be taken as "set" [decision]. The parking ranges all start above 0, so none needs it.
- A number is **never reused**, and its type is never changed. A removed field is `reserved`. kiln's breaking-change check (`--against`) is the tool [checked: kiln --help; that it flags a changed type of a `Settings` field was not run].
- The largest encoding of `Settings` must be at most **234 bytes**: the Pico store holds a value of 240 bytes [checked: PS, Decision 4] and the record adds 6 (below). The glue refuses a larger one at build [decision; the glue is not written].

Nothing checks these rules today. kiln does not reach `Settings` (7.4), and Link does not carry it. The checks are a job of the generator of part 14 (Open b1).

#### The parking sensor's settings

[checked: PK parking/v1/parking.proto:135-168.] All five are `int32`, so each travels as `signed_value`. The shipped defaults are those of a battery product: measure interval 30 s, heartbeat 900 s, occupied below 600 mm, free above 900 mm, confirm count 3. The comments of `parking.proto` say the same [checked: examples/parking/proto/parking/v1/parking.proto:135-168].

| # | field | range | default |
|---|---|---|---|
| 1 | `measure_interval_s` | 1 to 3600 | 30 |
| 2 | `heartbeat_s` | 10 to 86400 | 900 |
| 3 | `occupied_below_mm` | 50 to 4000 | 600 |
| 4 | `free_above_mm` | 100 to 4000 | 900; must be larger than `occupied_below_mm` |
| 5 | `confirm_count` | 1 to 10 | 3 |

The largest encoded message is 15 bytes [measured: R15]. `setting_list` returns it in two pages: numbers 1 to 4 with `next_number` 4, then number 5 with `next_number` 0.

#### What a tool that knows only the standard service can do

It lists, reads and writes any setting by number. It sees numbers and values, not names, ranges or meanings: they are not on the wire. A person or a tool that has the product's proto knows them. The device answers with a status of the reply [checked: PR tpp/firmware/v1/settings.proto]:

| case | status of the reply |
|---|---|
| the number is not in `Settings` | NOT_FOUND (5) |
| the member of the value does not match the type of the field | INVALID_ARGUMENT (3) |
| the value is outside the range | OUT_OF_RANGE (11) |
| `settings_allowed` says no (below) | FAILED_PRECONDITION (9), with a `text` [proposal: the status; the refusal is decided] |
| the write arrives over a radio | no reply message: the call ends with PERMISSION_DENIED (7) [checked: US 13.3] |

#### The write path (generated glue; nothing is written)

1. The radio rule of 13.3 first. A write over a radio is refused whole, in a batch too.
2. The number must be in `Settings`. The member must match the type. The value must be in the range.
3. A value equal to the current one: reply OK, **no callback, no write**. Settings are written only on change.
4. The glue builds the new `Settings`. If the application has a function **`settings_allowed(const Settings& next)`**, the glue calls it, and a "no" refuses the write: nothing is kept and the reply is FAILED_PRECONDITION. The parking sensor has one: `free_above_mm` must be larger than `occupied_below_mm`, and a range cannot say that [checked: PK parking.proto:155]. An application with no such function accepts every combination that is in range.
5. The glue keeps the new message (next two blocks), replies OK, calls **`settings_changed(const Settings&)`**, which runs after the write is stored (the glue's own copy and the copy in the retained block are the new ones from this point; the flash write may follow within a minute, below), and sends `setting_changed` (best effort, 7.6).

At start the glue loads the record, checks every field, and calls `settings_changed()` once, so the application starts with checked values. The application may also change a setting through the glue; the checks and the event are the same (`SettingChangedEvent` says "by a host or by the device itself" [checked: PR tpp/firmware/v1/events.proto]). Its call names are not designed.

#### How it is stored

One record, in **one store key** (key 1) [decision; the Pico store has 8 keys of 240 bytes (pico-store.md)]:

| bytes | what |
|---|---|
| 1 | format version of the record (1). A version the firmware does not know is a damaged record |
| 1 | length of the next field, 0 to 234 |
| 0 to 234 | the `Settings` message, protobuf bytes from the payload code |
| 4 | CRC-32 over the three fields above |

The store has a CRC of its own (the Pico's record has one; NVS has one for each entry [checked: PS "The formats"; IDF NVS]). It guards against a cut or a torn page. Ours is the same check on every framework and on the computer, and it also covers the version.

**Only the fields that a writer set are in the message.** A field nobody set is absent, and its value is the default of the **running** image. So a default changed by an update reaches every device that never wrote that field. A field that was written keeps its value, even when it equals the old default. `settings_reset` is then **one erase of the key**, followed by one `settings_changed()` call.

**As built** (`tpp/firmware/settings.hpp`): `setting_write` answers OK only when the value is in the flash, so a power cut never loses a change that was answered. The next paragraph is replaced by an allowance: 16 writes at once, then one more each minute, counted in the retained block together with the part of the minute that has passed, so that a restart gives nothing back and takes little away. A reset costs one write, and what did not touch the flash costs none. A change with no write left is refused with RESOURCE_EXHAUSTED and is not applied. Writing the value that is stored already is free; writing a default for the first time is a write, because from then on an update cannot change it. The claim and its button need no write of the allowance. `settings_allowed(next)` is built as step 4 says, for C++ applications: `next` is the generated struct `NAME::Settings` (not `NAME::v1::Settings`), and it must allow the defaults: `settings_reset` always works and does not ask. At the start a refused combination gives every field its default; the clean record is not written back, the next write replaces it. `settings_changed()` has no argument and is not called at the start. A record of a newer format is kept, not replaced: reads and writes answer FAILED_PRECONDITION until a `settings_reset`. Giving the claim up erases the settings before the owner flag, and so does a claim before it writes the flag; until the flag is in the store the settings have their defaults and cannot be changed. After an error of the chip the store is read again; when that fails too, the answer is INTERNAL, "maybe done: store failed". The copy for deep sleep is not built.

**One flash write a minute at most** [assumed]. The store does not write an equal value (PS "Put", point 2). A change that arrives less than a minute after the last write is applied at once, and written when the minute ends (the latest value wins), or before a restart or a deep sleep, whichever comes first. PS shows why: a write once a minute lasts about 5 years of sector wear on the Pico, once in 10 seconds under 1 year, and a flash write stops the processor for up to about 0.5 s [checked: PS "Wear", "What stops, and for how long"; the numbers there are estimates from a summary of a datasheet]. A host cannot wear the flash out faster. **What it costs:** a power cut inside that minute loses the last change, and the reply OK of `setting_write` means "applied", not "stored".

#### The copy in the retained block (a device that sleeps deep)

A deep sleep ends in Boot, and a wake must not read flash ([power.md](power.md), decision 4). So the settings have a second place:

- **Where it is stored.** The settings live in the store (flash), as above. A copy of the decoded `Settings` is one piece of the retained block, which is at most 512 bytes in all. In the sketch the copy is 20 bytes of a 32-byte place [measured: [`design/parking`](../../design/parking/README.md), test `Retained.BlockIsPlainAndSmall`, on this computer]; a product with more settings needs a larger place, and the static_assert of the generated code fails the build when the pieces of the block do not fit.
- **When it is read.** The store is read at power on and when the block fails its check. At a wake whose block is good the glue puts the copy back before `started()`: no flash is read.
- **When it is written.** A `setting_write` writes the store (within the one write a minute above) and the copy at once. A power cut between the two writes is seen at the next power on, when the store is read.
- **When it is damaged.** The copy has no check of its own: it is covered by the check value of the block. A block that fails its check is a power-on start, so the store is read again and the copy is made from it; nothing is lost but one flash read. A store record that is damaged itself follows the table below.
- **After an update.** The block is not trusted after an update: the new image may lay it out otherwise, and the check value does not see a change of meaning at the same size [checked: design/parking/README.md, "What they do not show"]. Boot reads the store, and the settings are kept across the update as in 8.1 ([updates-and-security.md](updates-and-security.md), 12.1).
- **Not in the sketch.** The store is not simulated there: at power on and after a damaged block the sketch gives the defaults of its constructor, where the design reads the store [checked: design/parking/README.md, R20 (h) row].

#### When it is damaged

| case | what happens |
|---|---|
| no record | every field takes its default. Normal on a new device |
| the CRC is wrong, the version is unknown, the length is wrong, or the bytes do not decode | the record cannot be trusted at all, so **each field takes its own default**. One `fault` event of kind `STORE` and one count in `health.store_failures`. The next write replaces the bad record |
| a field is out of range after an update (the range was narrowed) or has the wrong wire type | **that field takes its default.** The other fields keep their values. One log line at level warn for each field |
| a field number that `Settings` no longer has | ignored; dropped at the next write |
| `settings_allowed` refuses the loaded values at start (the cross-field rule) | every field takes its default |
| the retained block fails its check at a wake (a device that sleeps deep) | a power-on start: the store is read again and the copy is made from it. Nothing is lost but one flash read |
| the first Boot after an update | the block is not trusted; the store is read ([updates-and-security.md](updates-and-security.md), 12.1) |

The glue writes the clean message back **at most once a boot**, and only if it differs [decision]. A flash that fails every time would otherwise wear itself.

#### Over a radio

[Checked: US 13.3, 13.9.] While Link has no encryption, a build with a radio transport serves **reading** over it and refuses `setting_write`, `settings_reset` and a batch with such a step, with the call status PERMISSION_DENIED (7). `setting_list` and `setting_read` are served. The switch `dev_open_radio` in `firmware.yaml` lifts the refusal on every radio transport of the build, prints a warning at build, and is shown in the device information. It is off by default and is not a release setting. When Link has encryption, the rule becomes "allow over a protected session"; the commands do not change.

**For the parking sensor.** The gateway, over Bluetooth, can read the bay (`GetBay`), the device information and every setting, including `measure_interval_s`. It **cannot change the interval**, or any other setting. The interval can be changed:

- over the **cable**, at the bench before the sensor is installed; the value is stored and kept;
- over the memory transport in a test;
- over Bluetooth only with `dev_open_radio` on, and then **anyone in range** can change it, with the one-write-a-minute limit as the only brake on the flash;
- over Bluetooth once Link has encryption.

So a sealed, installed sensor measures at the interval it left the bench with: the default (30 s, 8.4), or what was written over the cable. That default is the shipped value for the whole life of the device, so it comes from the battery budget of the product (part 10), not from a development guess. A change of the default by an update reaches only devices that never wrote the field. The interval is a setting and nothing else: it is written with the general command `setting_write`, and the standard table has no method for it. Over Bluetooth that write is refused until Link has encryption, unless `dev_open_radio` is on; whether a sealed sensor should be reachable only by cable for its interval is an owner decision. Where a write is allowed, a sensor that sleeps deep has a session only when it has a report to send: the gateway sends the write it has ready in the quiet window of that session (`link_quiet_ms`, 300 ms [assumed]; [power.md](power.md)), and a write that comes later waits for the next session, at worst one heartbeat (900 s). The new interval then holds across deep sleeps, because the copy in the retained block is saved with it (above).

### 8.5 Where each lives

| | ESP-IDF | Arduino (arduino-esp32) | Arduino (arduino-pico) and the Pico SDK with FreeRTOS |
|---|---|---|---|
| **1. Fixed when building** | in the app partitions `ota_0` and `ota_1` | the same | the image slot (part 12) |
| **2. Identity** | **NVS partition `ident`**, read-only: `nvs_flash_init_partition("ident")`, then `nvs_open_from_partition("ident", "id", NVS_READONLY, ...)`. A partition flagged read-only in the partition table can be 4 KiB, not the usual 12 KiB minimum [checked: IDF NVS, through a summarising tool] | `Preferences::begin("id", true, "ident")` when the sketch's partition table has `ident` [checked: ARD: `begin(name, readOnly, partition_label)`]. Without it, namespace `id` in `nvs`: weaker, see below | **one 4096-byte sector, the area `identity` of the board's flash map** (`0x3F8000` to `0x3F9000` on the Pico 2 W, just below the store; part 15), written by picotool and read through the flash mapping. `fw check` refuses an overlap of areas |
| **3. Settings** | **NVS partition `nvs`, namespace `tpp`**, key `k1` (store key 1) | `Preferences`, namespace `tpp` in `nvs`, key `k1` | **the Pico store**: key 1 of up to 8, value at most 240 bytes, four sectors ending at `0x3FD000` on the Pico 2 W, below BTstack's bank [checked: PS Decision 1-4]. arduino-pico's EEPROM is not power-safe, so the store is ours [assumed in D part 2] |
| what erases it by accident | the recovery of NVS: `nvs_flash_erase()` erases the whole partition [checked: IDF NVS]. Settings and counters go; identity does not | the same. In the weaker layout the NVS recovery and the Arduino IDE's erase-all-flash option take identity too [assumed: the option's name and effect from memory] | the store's first-use erase of its 4 sectors (PS "Mount"); identity is outside them |

NVS keys and namespaces have at most 15 characters, and a power cut at any point loses only the pair that was being written [checked: IDF NVS]. The hw implementation turns the store's number key into the text `k<number>` [decision]. A blob of 240 bytes is far below NVS's limit (the lower of 508,000 bytes and 97.6% of the partition less 4,000) [checked: IDF NVS].

**The weaker Arduino layout.** The default partition tables of arduino-esp32 have no second NVS partition. A project that wants the safe layout gives a custom partition table. A project that does not keeps identity in a namespace of `nvs`: an update and `settings_reset` still do not touch it (`settings_reset` erases one key), but the NVS recovery and a full erase of the flash do [assumed: the default tables were not read this step].

**The update never touches any of these.** It writes only the other app slot, never a data partition [checked: US 12.5].

### 8.6 What is not designed

- The tool that writes identity and the sealing step.
- The check at link time that the Pico image ends below the identity sector, and everything of Zephyr: its settings or NVS subsystem, a devicetree partition.
- The generator (`protoc-gen-firmware`, part 14): the glue, the checks of 8.4, the reader of `firmware.yaml`, the blocks `settings:` and `calibration:`. It belongs to the first build.
- The application's names for reading and writing a setting.
- The shape of calibration beyond "the same rules as `Settings`", and how a product reads it.
- **State that is not configuration:** the owner flag of the claim, bonding keys, the Wi-Fi password, the crash count, the last crash, the start count [checked: US 13.5; SF; D part 4]. They are written by the device itself. They are none of the three kinds. Which of them goes in the store, which in the stack's own storage, and the numbers of their keys belong to parts 4, 11 and 13. The sum of keys is not made: the Pico store has 8 (Open b10).
- A framework with no store (an Arduino API-only core): store functions answer UNSUPPORTED [checked: D part 2]. Settings would live in RAM and be lost at restart; identity is not possible. Such a build is for development.
- NVS wear under many writes: not computed.
- The rate limit of 8.4 as a number a product may change: it is one write a minute for all.

### Rejected

**One key-value store for all three kinds** (one NVS partition, or one Pico store, with the keys of identity, settings and counters side by side).

### Why

- **The erase has a different reach.** The recovery of NVS erases the whole partition, and the Pico store erases all four sectors when it finds no valid header (PS "Mount"). In one store a torn page of settings could cost the device its id and keys. With separate areas the worst loss is the settings.
- **The writer differs.** Settings and counters are written by firmware. Identity must have no write function at all. A separate area read through one function makes a firmware bug unable to write it (8.3).
- **The answer to damage differs:** Safe, defaults with a flag, a default for each field (8.1). One store would need a table of "what to do for which key" and would still lose the three-way difference of reach.
- **Wear and rate differ.** Settings can be written by any host that is allowed to, so they need a rate limit and the flash's wear rules. Identity is written once.
- **A dump cannot show a key.** `setting_list` walks the settings. If identity were beside them in one key space, one bug in the glue would put a key in a reply. Link has no encryption today (13.1).
- **The cost:** three paths in the hw layer (store, identity, image), one more partition on ESP-IDF, one more sector on the Pico.

### Decided since the first draft

- **b2. The device id.** `describe` shows it. `DescribeReply` has `bytes device_id = 11`, at most 16 bytes; the reply is 180 bytes (162 before the field) [checked: proto/README.md:68-69], under the 240 limit, and it is not a batch step. The proto is changed [checked: proto/tpp/firmware/v1/info.proto:60-64].
- **b3. The defaults** live in `firmware.yaml` (8.2).
- **b4. The cross-field refusal** is the application's `settings_allowed(next)`; `settings_changed()` runs after the write is stored (8.4).
- **b5. One flash write a minute** [assumed]. `setting_write` answers OK when the value is applied, not when it is in flash (8.4). **Built otherwise:** OK means in the flash, with an allowance of 16 writes and one more a minute (8.4, "As built").
- **b6. `tpp_hw_ident_get`** is in part 2's hw table, without a write function (8.3).
- **b7. `dev_identity`** is a development switch (8.3).
- **b9. The shipped default of `measure_interval_s`** is 30 s, with the other parking defaults (8.4). The interval is a setting; it has no method of its own (8.4).
- **b11 (Pico part). The Pico identity sector** is an area of the flash map: `0x3F8000` to `0x3F9000` (8.5, part 15).

### Open

- **b1. Nothing checks `Settings`.** Not kiln (7.4), not Link. The generator of part 14 (the plugin, in the first build) must check: the message is flat; the four types; a range for each number; a default for each field (8.2); a range that includes 0 means `optional`; the largest encoding is at most 234 bytes; no key in a `bytes` setting.
- **b8. The fault flag of a damaged calibration.** The proto has no dedicated flag. Proposal: `health.faulty_parts` and a `fault` event of kind `STORE`.
- **b10. The keys of the store.** (Built: the settings, the owner flag and the hold time take keys 1 to 3, and the store keeps room for them.) Settings take one. The crash count, the last crash, the start count and the owner flag take more. The Pico has 8. A list of keys is not made.
- **b11 (Zephyr part).** Everything of Zephyr: its settings or NVS subsystem, a devicetree partition (8.6).
- **b12. Where the owner flag, bonding keys and Wi-Fi password go** (8.6). They are state, not one of the three kinds.
- **The owner's decision on the interval over Bluetooth** (8.4): a sealed sensor changes its interval only by cable, with `dev_open_radio`, or when Link has encryption.
