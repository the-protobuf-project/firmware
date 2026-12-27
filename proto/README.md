# The standard device protos (tpp.firmware.v1)

Every device has one service, `Device`, with two rows in its Link table. The rows are the same in every
product, for ever. A tool that knows only this service has a table that is a prefix of every product's table
(see design/prefix), so its ids work with every device.

| Id | Kind | Method | Input | Output |
| --- | --- | --- | --- | --- |
| 32 | call | `ExecuteCommand` | `ExecuteCommandRequest` | `ExecuteCommandResponse` |
| 33 | topic, device to host | `PublishEvent` | `PublishEventRequest` | `PublishEventResponse` |

The hash of a row covers the id, the kind, the name, the input and the output. So the two method names and
the four message names never change, and no method is ever added. The service grows only by members of the
four oneofs (`command`, `reply`, `event`, and `BatchStep.command`).

<p align="center">
  <img src="../docs/assets/device-service.svg" alt="The standard device service has two rows: ExecuteCommand, a call whose command is one of five groups, and PublishEvent, a topic from the device to the host that carries events." width="900">
</p>

The first row carries the commands in five groups; the second carries the events.

## Files

| File | Holds |
| --- | --- |
| `tpp/firmware/v1/device.proto` | the service and its four messages |
| `info.proto`, `pins.proto`, `analog.proto`, `settings.proto`, `control.proto` | a command message and a reply message for each command (control: health, log, restart) |
| `batch.proto` | `BatchCommand`, `BatchStep`, `BatchReply`, `BatchResult` |
| `claim.proto` | `ClaimCommand`, `ClaimReply` |
| `events.proto` | the event messages |
| `types.proto` | enums, `SettingValue`, `LogLine`, `ResetCounts` |
| `link.yaml` | the rule that makes `PublishEvent` a topic, and `max_message: 244` |
| `link.lock` | the two rows. A product run starts from this file. |

## The commands

| Number | Member | What it does |
| --- | --- | --- |
| 1 | `describe` | board, chip, framework, build, firmware version, reset reason, life state, uptime, device id (at most 16 bytes, empty when the device has no identity) |
| 2 | `supported` | one flag for each command the device handles |
| 3 to 8 | `pin_setup`, `pin_write` (with an optional hold), `pin_read`, `pin_watch`, `analog_read`, `pwm_write` | pins |
| 9 to 12 | `setting_list`, `setting_read`, `setting_write`, `settings_reset` | settings, by field number |
| 13 | `health` | counters and the crash record |
| 14, 15 | `log_read`, `log_level` | log |
| 16 | `restart` | restart after an optional delay |
| 17 | `batch` | up to four steps, a result for each |
| 18 | `claim` | makes the device owned, when its program uses the claim (`claim.proto`) |
| 20 to 23 | reserved | update_begin, update_chunk, update_finish, update_confirm: not defined yet |
| 30 | `unknown` (reply only) | the answer to a command the device does not know |

Every reply message starts with `status` (a `google.rpc.Code`, the numbers Link uses in a REPLY) and `text`
(at most 24 bytes, for a person). A member that the device does not know decodes as "no member set": the
device answers with `unknown` and status UNIMPLEMENTED. It cannot say which number came.

Events: `pin_changed`, `log_line`, `started`, `fault`, `setting_changed`.

## The claim

A device that nobody has claimed answers only `claim`, and every other command with FAILED_PRECONDITION; a claimed one answers it with ALREADY_EXISTS.
In the safe mode after crashes this is the same: the claim is taken, and the device stays in the safe mode. A device whose program does not use the claim
answers UNIMPLEMENTED. `claim` cannot be a batch step. **The claim is a flag and no protection: it has no secret.** Whoever reaches the link first can
claim the device, and the device does not check afterwards who calls.

A device whose owner was written by a newer firmware answers `claim` with FAILED_PRECONDITION, "owner of newer firmware", and besides it only `describe`, `supported`, `health` and `log_read`;
nothing is erased, and holding the button gives the device up. A device that could not read its store at the start looks for its owner again by itself, after 5 s and then more rarely (at most
every 10 minutes). Until then it answers as an unclaimed one, and a claim looks first.

## Settings

A setting is named by its field number in the product's `Settings` message. The member of `SettingValue`
follows the proto type of that field: `bool` is `flag`, `int32` or an enum is `signed_value`, `int64`
(0 to 4294967295) is `unsigned_value`, `bytes` (at most 16) is `bytes_value`. Unsigned types are not used
because the lint rule core::0141::forbidden-types refuses them.

A field with `INPUT_ONLY` (`google.api.field_behavior`) is a secret: `setting_write` takes it, `setting_read` answers PERMISSION_DENIED,
`setting_list` gives its number with no value, and no event tells it. **Taking `INPUT_ONLY` off in an update makes the stored secret readable.** To
open such a field, give it a new number and reserve the old one.

The library has one setting of its own: **number 19000**, the time that the button of the claim must be held to give the claim up, in
milliseconds (`unsigned_value`, 1000 to 60000, default 5000). It is there when the device has a claim. Protobuf keeps the
numbers 19000 to 19999 for itself, so no field of a `Settings` can have it. Whether a device is claimed is no setting.

Giving the claim up is a factory reset: the held button erases the settings, secrets and the hold time included, and then the owner. `settings_reset`
erases the settings and leaves the owner. A claim erases them too, before the owner is written: a device can lose its owner in other ways, and the next one starts clean. When
that is not possible, `claim` answers INTERNAL, "old settings not erased", and the device stays unclaimed. While the claim is not in the flash ("not kept: store failed"), the settings have their defaults, and
`setting_write` and `settings_reset` answer FAILED_PRECONDITION, "the claim is not kept".

`setting_write` answers OK when the value is in the flash. NOT_FOUND: no such number. INVALID_ARGUMENT: no value, or the wrong member. OUT_OF_RANGE:
outside the range. FAILED_PRECONDITION: the application does not allow it together with the other settings, or
the store has settings of a newer firmware, which only `settings_reset` replaces (a read then gives the default with the same status). RESOURCE_EXHAUSTED: the store is full,
or too many writes ("wait: one write a minute"): a device takes 16 at once and then one a minute, to spare its flash. INTERNAL: the store failed. In each of these the old value holds, but for INTERNAL with
"maybe done: store failed": then the device could not find out, and the flash has the old value or the new one. Read the setting again. A write that changed nothing in the flash is not counted, and
`settings_reset` counts as one. It always works: the application is not asked. Two settings that depend on each other may need an order, so that each step is allowed. A read answers
DATA_LOSS with the default when the stored values are damaged; the next write or `settings_reset` repairs them.

## Sizes: what a new member may cost

The largest message is `ExecuteCommandResponse` with a batch of four results: 240 bytes in Link and 240 in
nanopb, so it fits the 244 bytes of one Bluetooth LE packet. Rules for the next member:

- A reply that can be a batch result has a Link bound of at most 48 bytes (`SettingReadReply`: 48).
- Another reply has a bound of at most 240 bytes. Another command, the same.
- In the oneofs of the largest messages use bool, enum, string, bytes with a bound, or a message. A ranged
  `int32` is counted tighter by Link than by nanopb (nanopb counts 10 bytes); only the largest member of a
  oneof counts, so keep a ranged number out of the member that is the largest.
- Every string, bytes and repeated field has a `buf.validate` bound. Link's plugin refuses an unbounded string,
  bytes or repeated field. Nothing checks the range of a number: a range is a rule of this API, kept by hand.
- `DescribeReply` (the largest reply that is not a batch result) is 180 bytes in Link and 180 in nanopb
  (162 before `device_id`). It is a member of the `reply` oneof, so it is below the 240 of the largest message.

## Use in a product

1. Copy `link.lock` to the product as its lock. Run protoc-gen-link with `lock_mode=update`: the product
   rows are appended after the two standard rows. Without this lock the rows are ordered by name and the
   standard rows may not come first (the package `parking.v1` sorts before `tpp.firmware.v1`).
2. Put the lines of `link.yaml` into the product's `link.yaml`. A link has one.
3. Check: `kiln -D warnings -I .` in this folder.
4. Generate: `protoc --plugin=protoc-gen-link=$PLUGIN -I . -I $GOOGLE_API -I $BUF_VALIDATE --link_out=$OUT
   --link_opt=target=cpp+nanopb,config=link.yaml,lock=link.lock,lock_mode=check,api=service,role=device
   tpp/firmware/v1/*.proto`, then nanopb with `--nanopb_opt=-I$OUT` so that it reads the `.options` files.
   (A product uses its own `link.yaml`, its own lock and `lock_mode=update` the first time.)
