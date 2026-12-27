# The parking sensor, worked out

**Status:** draft, step 3 (Depth), 27 December 2026. This file works the parking sensor out from the proto to the battery, and tests goal 3 with it. The index is [design.md](../design.md).

**Nothing here ran on a board.** The sketch `design/parking` ran on this computer only, over Link's memory wire, with a simulated chip and a clock that each test moves. "Compiled" is not "tested". "Ran on this computer" is not "ran on a board". Every battery number is an estimate of [power.md](power.md): no current, boot time or wake time was measured.

**What was read.** [design.md](../design.md) ("Goals", "Names", "How to read the marks"); [shape.md](shape.md) parts 3, 4 and 5 and the Blink walk; [power.md](power.md); [protos-and-settings.md](protos-and-settings.md) 7 and 8; [updates-and-security.md](updates-and-security.md) 13; [safety-and-faults.md](safety-and-faults.md) (the wiring row, the health byte); [generated.md](generated.md) 14.2 and 14.3; [folders-build-flash.md](folders-build-flash.md) C and D; [../../LINK-NEEDS.md](../../LINK-NEEDS.md); the rulings of the lead of 27 December 2026 (R1 to R22, quoted as R-numbers); the proto, `link.yaml` and `link.lock` of `examples/parking/proto`; `examples/blink/firmware.yaml`; the sketch `design/parking`; Link's spec and API text at the read-only snapshots link `60d1346` and runtime-cpp `ae96e81`.

| short | place |
|---|---|
| PK | `examples/parking/proto/`: `parking/v1/parking.proto`, `link.yaml`, `link.lock` |
| SKP | the sketch `design/parking/` (README, `app/`, `fw/`, `would-generate/`, `test/`, `gen/`) |
| SH, PW, PS, US, SF, GN, FB | [shape.md](shape.md), [power.md](power.md), [protos-and-settings.md](protos-and-settings.md), [updates-and-security.md](updates-and-security.md), [safety-and-faults.md](safety-and-faults.md), [generated.md](generated.md), [folders-build-flash.md](folders-build-flash.md) |
| LN | `LINK-NEEDS.md` |
| lk:, rt: | link at `60d1346`, runtime-cpp at `ae96e81` (read-only snapshots) |
| R1 to R22 | the rulings of the lead, 27 December 2026, with the additions to R20 (c, f, h), R21 and R22 |

Words are those of the Names table of the index. A "part" is the code for one thing wired to the chip. The sensor is **open**: the product asks for "a part that gives distances", and no chip is chosen.

## 1. The product and what is assumed

**The product.** One device watches one bay. The bay has two levels, an upper and a lower, and each level has its own distance part.

- It **measures** both levels on an alarm (default every 30 s).
- It **decides** for each level: occupied (below 600 mm), free (above 900 mm), or unknown. A change needs 3 equal readings in a row.
- It **reports only on a change**, at a slow **heartbeat** (default 900 s) and once at start. A silent device is a missing heartbeat.
- It **takes a new interval** from the host. The interval is a setting, not a method (section 2 below).
- It **runs on a battery** and sleeps deep between wakes. No Link session is kept between reports (PW, "The parking sensor: no standing session").
- It is a **Bluetooth beacon**: a short advertisement carries the state of both levels.

| assumed | value | mark |
|---|---|---|
| The receiver | A mains-powered gateway, in range of the sensor, scanning, with Bluetooth. It is the Link host. | settled by the owner |
| The battery | A year at least | settled by the owner |
| The chip, framework | ESP32-S3 on ESP-IDF. The exact board is not known. No pin is known. | settled by the owner (R17) |
| The hardware | A module on a board made for the product, with a regulator, not a dev board. A dev board's regulator and USB chip would give 23 days. | [estimate: PW, "The estimate", "What a dev board adds"] |
| The battery pack | Two AA lithium cells in series, 3000 mAh (choice A of PW). | [estimate: PW, "Batteries"] |
| Changes | 40 a day (20 cars arrive and leave). | [estimate: PW parameter `changes_per_day`] |
| The sensor's current | 2.2 mA for 40 ms for each measurement (an ultrasonic class). A time-of-flight class (20 mA for 50 ms) gives 264 days on the S3 in the every-wake case. | [estimate: PW, "The sensor is open"] |
| One gateway at a time | One Bluetooth connection at a time. | [checked: lk:docs/api.md:1709] |
| Security | While Link has no encryption, a radio serves reading only. The beacon is public and can be forged. | [checked: US 13.1, 13.3, 13.6] |

**Decision.** The parking sensor is a worked example of one product, not a framework. Nothing in it is special-cased in the library: the decider and the settings table are shared code that any "near and far" product can use (section 9).

**Rejected.** A device that keeps a Bluetooth connection open to the gateway. It gives a proof of life without a handshake. By the estimate of PW it lasts 61 to 69 days.

**Why.** The year is settled by the owner. The standing connection cannot reach it [estimate: PW, "Rejected"].

## 2. The proto

**Decision.** The product has one service, `parking.v1.Parking`, with two methods, and one flat `Settings` message. It sits beside the standard service `tpp.firmware.v1.Device`. A device with both has four rows in its Link table.

### The rows of the table

[checked: PK link.lock:1-31; PK link.yaml:1-11; PS 7.1]

| id | kind | method | input, at most | output, at most | Link's data of the row |
|---|---|---|---|---|---|
| 32 | call | `Device.ExecuteCommand` | `ExecuteCommandRequest`, 132 bytes | `ExecuteCommandResponse`, 240 | channel 2, acknowledged, deadline 5000 ms (standard, frozen) |
| 33 | topic, device to host | `Device.PublishEvent` | `PublishEventRequest`, 60 | none | channel 1, best effort (standard, frozen) |
| 34 | call | `Parking.GetBay` | `GetBayRequest`, 10 | `Bay`, 72 | reads the bay now |
| 35 | topic, device to host | `Parking.ReportBay` | `ReportBayRequest`, 82 | `ReportBayResponse`, none | **best effort**: `link.yaml` has no `delivery:` for it |

The sizes of 34 and 35 are Link's bounds [measured: PS, R8]. `max_message` is 244 [checked: PK link.yaml:4]. The two standard rows are first and are never changed (PS 7.1). A product run starts from the standard `link.lock`, so the product's rows are appended as 34 and 35 [checked: PK link.lock:19-31].

### The messages

[checked: PK parking/v1/parking.proto:36-167]

| message | fields | what it is |
|---|---|---|
| `Bay` | `name` = "bay" (1, at most 8 bytes), `upper` (2), `lower` (3) | A singleton resource. The pattern is `bay`. |
| `BayLevel` | `state` (1), `distance_mm` (2, 0 to 10000), `state_age` (3, a Duration, at most 10 years) | One level. `State` is UNKNOWN, FREE or OCCUPIED (the value 0 is never sent). 0 mm means "none measured yet". |
| `GetBayRequest` | `name` (1, "bay") | The request of the call. |
| `ReportBayRequest` | `bay` (1), `reason` (2), `sequence` (3, 1 to 2147483647, wraps to 1) | The report. `Reason` is CHANGE, HEARTBEAT or START. The sequence lets a host see a report that it missed. |
| `ReportBayResponse` | none | A topic has no reply on the wire. |
| `Settings` | five `int32` fields, below | Changed with the general commands, by field number. Not a payload of a Link row. |

**The settings.** [checked: PK parking.proto:136-167; defaults of R12; largest encoded message 15 bytes, measured: PS, R15]

| # | field | range | default |
|---|---|---|---|
| 1 | `measure_interval_s` | 1 to 3600 | 30 |
| 2 | `heartbeat_s` | 10 to 86400 | 900 |
| 3 | `occupied_below_mm` | 50 to 4000 | 600 |
| 4 | `free_above_mm` | 100 to 4000, larger than `occupied_below_mm` | 900 |
| 5 | `confirm_count` | 1 to 10 | 3 |

The defaults live in `firmware.yaml` (section 3, R10). The comment of each field in the proto repeats them for people. The range does not say that field 4 must be larger than field 3. The application says it, in `settings_allowed(next)` (section 4).

The proto file is 167 lines, 101 of them code (no blank line, no comment line) [measured: `grep -cvE '^[[:space:]]*(//.*|#.*)?$' PK parking.proto`]. It passes kiln 0.3.0 with no rule off [checked: PS, R2].

### Why the interval is a setting (R13)

**Decision.** The measure interval is field 1 of `Settings`. The host writes it with the general command `setting_write` (the number 1 and `signed_value`). The standard table has no method for it. There is no `SetInterval`.

What the generated glue does with a write [checked: PS 8.4, "The write path"]:

1. A write over a radio is refused whole with PERMISSION_DENIED (7), unless `dev_open_radio` is on (section 7).
2. The number must exist, the type must match, the value must be in the range (else OUT_OF_RANGE).
3. A value equal to the current one answers OK, with no callback and no flash write.
4. `settings_allowed(next)` may refuse a combination (FAILED_PRECONDITION).
5. The record is stored (one key, at most one flash write a minute [assumed]), the reply is OK, then `settings_changed()` runs and the application sets its alarms again.

**Rejected.** A method `SetInterval` of the product's service.

**Why.**
- It would be a fifth row, for ever, in the table of every device and every tool.
- It would repeat the range, the default, the store, the event and the radio rule that the settings glue already has.
- A tool that knows only the standard service could not set it. It can set a setting by number (PS 8.4).
- The heartbeat, the two distances and the confirm count are values of the same kind. Each would need its own method.

**Open (R13).** Over Bluetooth the write is refused until Link has encryption, unless `dev_open_radio` is on. So a sealed sensor keeps the interval it left the bench with, or the one that was written over a cable. This is the owner's decision (section 10).

**A report can be lost, and the next one repairs it (R22 b).** Sent is not delivered. The row is best effort, because `link.yaml` gives no `delivery:`: a report on a topic arrives zero or one time, and the device hears nothing. When the session closes before the report left, the report is lost and its number is used. The rule: **every report carries both levels in full**, so the next report repairs a lost one at the latest one heartbeat later (900 s), and the host sees the gap in `sequence`. This is not hidden: it is in the "Open" of section 10. A topic with an acknowledgement is asked of Link (LINK-NEEDS 12): `delivery: acknowledged` in `link.yaml` (PS 7.6, point 5; [checked: lk:docs/generator.md:111]). It would cost one more packet in a session (about 0.2 mA*s of the 4.74 mA*s [estimate: arithmetic on PW]). The estimate of PW counts "the state message and its acknowledgement" in a session (PW, "What one reconnect costs", step 4), so the estimate already pays for it. The sketch ran with the default only, and no test makes a report get lost after it was sent.

## 3. `examples/parking/firmware.yaml`

**Decision.** One file holds the board, the framework, the transport, the two parts, the defaults of the settings, the power values, the beacon and the development switches. The pins and the sensor kind are "unknown". The file is a skeleton by design: it says what is known and nothing else.

The file as written (it is also at `examples/parking/firmware.yaml`, `ruby -ryaml` loads it, see "Checks"):

```yaml
# The parking sensor, as the owner writes it: one device, one bay, two levels (upper and lower).
# The generator reads this and the proto; the owner writes app/parking.hpp. Nothing reads this file today: no generator and no fw exist.
# NOTHING OF THIS HAS RUN ON A BOARD. "PROPOSAL" marks a key that no part of the design defines yet; docs/design/parking.md, section 3, lists them.
firmware: v1                  # no fw: line yet: fw writes it (docs/design/folders-build-flash.md, D)
name: parking
proto: proto/parking/v1/parking.proto
build:
  board: esp32s3              # the name of Link's board folder. The exact board (module or dev board) is NOT KNOWN
  framework: esp-idf
  transports: [bluetooth]     # Link's Bluetooth transport; no cable in the product. A bench cable is a second build (not in this file)
wiring:
  upper:                      # the sensor of the upper level
    part: distance            # PROPOSAL: the part type "a part that gives distances" (class tpp::fw::Distance in the sketch)
    kind: unknown             # PROPOSAL: the sensor is OPEN. Set it to the chip's part when it is chosen. fw check refuses "unknown"
    pin: unknown              # NOT KNOWN: the board is not known. A kind that sits on a bus or needs two pins will define more keys
  lower:                      # the sensor of the lower level
    part: distance            # PROPOSAL
    kind: unknown             # PROPOSAL
    pin: unknown              # NOT KNOWN
  # No output is wired, so no safe level, no needs_link and no hold time. No pin watch is wired, so only the clock wakes the device.
  # A load switch for the sensors (the estimate of power.md has one) is the business of the part of the chosen kind, not a row here.
settings:                     # the defaults of the Settings message (R10); fw check tests them against the ranges of the proto
  measure_interval_s: 30      # range 1 to 3600
  heartbeat_s: 900            # range 10 to 86400
  occupied_below_mm: 600      # range 50 to 4000
  free_above_mm: 900          # range 100 to 4000; settings_allowed() keeps it above occupied_below_mm
  confirm_count: 3            # range 1 to 10. No range includes 0, so no field is "optional"
                              # No calibration block: the product has no calibration message
power:                        # PROPOSAL for the place of these keys: power.md names the values, folders-build-flash.md leaves the place open
  deepest: deep               # the highest depth the build may use: none | light | deep. "none" is for bring-up
  deep_sleep_min_ms: 27000    # [estimate: power.md, S3 on ESP-IDF] a build value for each chip; a measurement replaces it
  bound_ms: 0                 # 0 = a real wake from Link (LINK-NEEDS 1). 50 is the development bound and is never for this product
beacon:                       # PROPOSAL: the whole block. Link's own advertising carries no bay state (LINK-NEEDS 4)
  when: on_change             # OWNER'S CHOICE, not settled (R5): every_wake = 299 days, on_change = 445 days of battery [estimate: power.md]
  bursts: 3                   # [estimate: power.md]
  interval_ms: 20             # between two bursts [estimate: power.md]
  format: 1                   # byte 0 of the payload; the layout is in parking.md, section 7
link:                         # PROPOSAL: the place of these build values (docs/design/folders-build-flash.md, A.3, puts the same keys in the power: block: the place is open)
  mode: on_demand             # PROPOSAL, R22 e: the transports do not start at Boot; the application asks with want_link(). The ruling spells it "link: on_demand"; a key cannot be a scalar and a block at once, so it is "mode:" here. The default for a mains device is "standing"
  idle_close_s: 30            # a session with no accepted call for this long is closed by the device (R9) [assumed]
  link_wait_s: 5              # R21 b: at most this long awake while waiting for a session to open after want_link() [assumed]
  link_quiet_ms: 300          # R21 d: the session ends this long after the application's last send; the host's setting_write fits in it [assumed]
  link_backoff_s: 60          # PROPOSAL, R22 a: after a wait that ended with no session, the next ask is not before this long; it doubles at each failed wait [assumed]. Designed, not shown by the sketch
  link_backoff_max_s: 900     # PROPOSAL, R22 a: the doubling stops here: the default heartbeat (the cap follows the heartbeat setting) [assumed]. Designed, not shown by the sketch
dev_open_radio: false         # development switch, off. On: anyone in range can write settings. A release build refuses it
dev_identity: false           # development switch, off. On: the chip's own unique id, no keys, calibration defaults
pins: wired                   # development value would be "open". A release build refuses "open"
```

### Where each key comes from

| key | defined by | state |
|---|---|---|
| `firmware`, `name`, `proto`, `build.board`, `build.framework`, `build.transports` | the Blink file [checked: examples/blink/firmware.yaml:2-8] | defined. `board` is the name of Link's board folder; `esp32s3` has the NimBLE stack for Bluetooth [checked: rt:link/platforms/README.md:33] |
| `wiring.NAME.part`, `wiring.NAME.pin` | the Blink file [checked: examples/blink/firmware.yaml:10-12] | the keys are defined; the value `distance` for `part` is a proposal (only `output` is named so far) |
| `settings:` | R10; PS 8.2 | defined: field name and default |
| `dev_open_radio`, `dev_identity` | R2; US 13.3; PS 8.3 | defined. Both are off. A release build refuses them when on |
| `pins:` | SF part 9; FB C | defined: `wired` or `open`. `open` is development only. [checked: SF, "What a refusal looks like", the row "not wired, and `pins: wired`"] |
| `link.mode` | R22 e; PW | proposal. R22 e writes the key "link: on_demand". A key cannot be a scalar and a block at once, and the block `link:` holds the other build values, so it is spelled `mode: on_demand` inside the block. `mode: standing` is the default (a mains device). Blink has no `link:` block, so it is standing. [folders-build-flash.md](folders-build-flash.md) A.3 writes the same choice as the key `link` of a block `power:`; the place is open |
| `fw:` | R2; FB D | not written: `fw` writes it. Blink's file has none either |

### Keys that are proposals

No part of the design defines these. They are listed here and in the report to the lead.

| proposed key | why | what it costs |
|---|---|---|
| `wiring.NAME.part: distance` | The product asks for "a part that gives distances". The library has the interface `tpp::fw::Distance` [checked: SKP, `design/blink/fw/distance.hpp`]. The wiring needs a name for it. | One word. A generator needs a table from part names to classes (GN 14.3). |
| `wiring.NAME.kind` | The sensor is open. `kind` names the code for one chip. `unknown` stands until the chip is chosen. | `fw check` should refuse `kind: unknown` as it refuses `pin: unknown`. How `kind` finds a class in `parts/` is not designed (section 8 below). |
| `power:` with `deepest`, `deep_sleep_min_ms`, `bound_ms` | PW names the three values (decision 3, and the parameter `bound_ms`). FB says where they are written is not decided [checked: FB:642]. | The place only. `27000` is [estimate: PW, S3 on ESP-IDF]. |
| `beacon:` with `when`, `bursts`, `interval_ms`, `format` | PW has the numbers (`beacon_bursts`, `beacon_interval_ms`). No file says how a project asks for a beacon. | A new block. The owner's choice of `when` is R5 and is open (section 7). |
| `link:` with `mode`, `idle_close_s`, `link_wait_s`, `link_quiet_ms`, `link_backoff_s`, `link_backoff_max_s` | `idle_close_s`, `link_wait_s` and `link_quiet_ms` are build values named by R9 (30 s) and R21 (5 s and 300 ms, all [assumed]). `mode` is R22 e. The two back-off values are R22 a: the first wait of 60 s and the cap of 900 s (the default heartbeat), both [assumed] and both **proposals as keys**. The sketch does not use them. No file says where a build value is written: [folders-build-flash.md](folders-build-flash.md) A.3 puts `link`, `link_wait_s`, `link_quiet_ms`, `link_backoff_s` and `link_backoff_max_s` in a block `power:`, this file in a block `link:`. | The place only. A cap of 900 does not follow a heartbeat that the host changes: `fw check` would test it against the `heartbeat_s` default. |

### What the file says about the defaults

- Every default is in the range of the proto, and 900 is larger than 600 [checked: arithmetic against PK parking.proto:136-167]. `fw check` would test this (FB C, row "settings").
- The defaults agree with the comments of the proto: 30, 900, 600, 900, 3 [checked: PK parking.proto:137-165].
- No range includes 0, so no field is `optional` (R10).
- The kept failure limit of R12 (ten failed readings) is **not** a setting. It is a constant of the application (section 4). Whether it should be a setting is an owner decision (section 10).

### What is not in the file, and why

- **No output.** A level is measured, not driven. So no `safe`, `needs_link`, `max_hold_ms` or `external_pull`, and no PING (SH part 4 sends it only while an output needs the link).
- **No pin watch, no wake pin.** Only the clock wakes the device. A sensor that wakes the device by an interrupt (a magnetic switch) would need wake pins at one level (SH part 2).
- **No claim option and no calibration.** The device has no owner flag in this design. A battery device in Unclaimed would sleep and come back through Boot (SH part 4). Whether a parking sensor needs a claim is not decided.
- **No cable transport.** The product has only the radio. A bench build with a cable (`transports: [serial]`) is a second build that can write a setting without `dev_open_radio`. Its file is not written here.
- **No `libraries:`.** The product uses no Arduino library, so it keeps goal 2.

### Checks

| check | result |
|---|---|
| `ruby -ryaml -e 'YAML.load_file("firmware.yaml")'` in `examples/parking` | exit 0: the file loads; 12 top-level keys; the block `link:` has six keys; the five settings are integers |
| `fw check` | not run: `fw` does not exist. It would **refuse** this file on three counts: `pin: unknown` twice, and `kind: unknown` if the proposal is taken. That is intended (R17). |
| the keys against what reads them | nothing reads the file today [checked: SH, "What is generated, and by what"] |

**Rejected.** A guessed pin for each sensor, for a convenient first build. R17 forbids it: no text gives a pin number as a fact.

**Why.** A wrong pin can drive a wrong pad. A file that cannot build until the owner reads the schematic is the safe failure.

## 4. The application code

**Decision.** The owner's application is one file, `app/parking.hpp`, with one struct `App` that derives from the generated base `ParkingApp<App>`. The base gives it the two parts (`parts.upper`, `parts.lower`), the settings (`settings.NAME`), the binding of `GetBay`, `ExecuteCommand` and `ReportBay`, and the registering of `kept` with the runner. The owner writes the hooks and the private functions below. Nothing else.

**Rejected.** A time check inside the measuring alarm for the heartbeat (compare "now minus the last report" at each measuring). **Why.** The heartbeat (10 s to 86400 s) may be shorter than the measure interval (1 s to 3600 s), so the measuring alarm could not carry it. A separate alarm has its own due time, and R20 (c) gives it its row in the retained table.

**This is a copy of the file on disk, taken on 27 December 2026, 14:53:59 (IST) as the last act of writing this part.** The sketch `design/parking` was still being changed by another worker for R20 and R21 while this part was written. The file may differ from this copy later. The comments in it are the file's own.

**The count, by the README's command** `cat app/*.hpp | grep -cvE '^[[:space:]]*(//.*)?$'` for the code lines and `cat app/*.hpp | wc -l` for all lines, in `design/parking` at the time of the copy: **127 code lines, 169 lines in all** [measured; `app/` holds 1 file: `parking.hpp`]. The command counts the `#pragma` and `#include` lines as code, and a closing brace on its own line as code. Blink's `app.hpp` is 14 code lines [checked: SH, "What the owner wrote, in numbers"].

```cpp
// parking.hpp: ALL the code the owner writes for the parking sensor.
#pragma once

#include <algorithm>
#include <cstdint>
#include <cstring>

#include "fw/decider.hpp"
#include "parking.app.hpp"

/// The owner's application: it measures both levels on an alarm, decides, reports a change, and answers GetBay. A report it cannot send waits in "kept" (R21 c).
struct App : parking::v1::ParkingApp<App> {
  static constexpr std::uint32_t kFailLimit = 10;  ///< Failed readings in a row after which a level is Unknown (a decision of the design, not a setting).

  /// What must survive a deep sleep (R20): all zero at power on. Everything else of the App is lost at a wake. Plain data: it is saved as bytes.
  struct Kept {
    tpp::fw::Decider upper, lower;  ///< The two levels.
    std::int32_t sequence = 0;      ///< The number of the last report that was sent.
    bool began = false;             ///< The levels have been made (not at a wake).
    parking::v1::Reason owed = parking::v1::kReasonNone;  ///< The reason of the report that is owed and not sent yet (R21 c); unspecified: none.
  };
  Kept kept;

  /// The device started, at power on or at a wake: the two alarms are armed, always the same two in the same order (a wake gives them their due times back).
  /// Only at power on are both levels Unknown from now, and the start report is owed. A report that is owed from before the sleep is tried again now.
  void started() {
    if (!kept.began) {
      kept = Kept{tpp::fw::Decider(runner().now()), tpp::fw::Decider(runner().now()), 0, true, parking::v1::kReasonStart};
    }
    arm_measure();
    arm_heartbeat();
    send_owed();
  }

  /// The link opened: the report that is owed goes out (the start report at power on, or what a wake found), once.
  void link_up() { send_owed(); }

  /// A setting was written and stored: both alarms follow the new values.
  void settings_changed() {
    arm_measure();
    arm_heartbeat();
  }

  /// Asked before a setting is stored: the far distance must stay larger than the near one.
  bool settings_allowed(const parking::v1::Settings& next) const { return next.free_above_mm > next.occupied_below_mm; }

  /// Answers GetBay: the bay as it is now.
  tpp::link::Rpc GetBay(const parking::v1::GetBayRequest&, parking::v1::Bay& bay) {
    fill(bay, runner().now());
    return tpp::link::Rpc::Ok;
  }

 private:
  /// The measuring alarm: reads both parts, decides each level, and reports when one of them changed.
  /// One failed reading changes nothing; kFailLimit in a row make the level Unknown, which is a change.
  void measure(std::uint64_t now) {
    const tpp::fw::Thresholds limits = thresholds();
    const bool upper_changed = kept.upper.feed(parts.upper.read_mm(), limits, now);
    const bool lower_changed = kept.lower.feed(parts.lower.read_mm(), limits, now);
    if (upper_changed || lower_changed) {
      owe(parking::v1::kReasonChange);
    }
    send_owed();
  }

  /// Owes a report. One reason wins over another by rank: start, then change, then heartbeat. The report carries the state of that time, so one report pays all debts.
  void owe(parking::v1::Reason reason) {
    if (rank(reason) > rank(kept.owed)) {
      kept.owed = reason;
    }
  }

  /// How much a reason weighs when two are owed: start 3, change 2, heartbeat 1, none 0.
  static int rank(parking::v1::Reason reason) {
    switch (reason) {
      case parking::v1::kReasonStart: return 3;
      case parking::v1::kReasonChange: return 2;
      case parking::v1::kReasonHeartbeat: return 1;
      default: break;
    }
    return 0;
  }

  /// Sends what is owed, if anything: at once when the session is open, else it asks for the link and tries again at the next wake or alarm (R21 b, c).
  void send_owed() {
    if (kept.owed == parking::v1::kReasonNone) {
      return;
    }
    if (report(kept.owed).ok()) {
      kept.owed = parking::v1::kReasonNone;
    } else {
      runner().want_link();
    }
  }

  /// The two distances and the confirm count of the settings, and the limit of failures, as the decider takes them.
  tpp::fw::Thresholds thresholds() const {
    return {static_cast<std::uint32_t>(settings.occupied_below_mm),
            static_cast<std::uint32_t>(settings.free_above_mm),
            static_cast<std::uint32_t>(settings.confirm_count), kFailLimit};
  }

  /// Sends the bay with its reason and the next number. The number is taken, and the count to the heartbeat restarted, only when the report is really sent.
  tpp::link::Status report(parking::v1::Reason reason) {
    parking::v1::ReportBayRequest request = parking_v1_ReportBayRequest_init_zero;
    request.has_bay = true;
    fill(request.bay, runner().now());
    request.reason = reason;
    request.sequence = (kept.sequence == INT32_MAX) ? 1 : kept.sequence + 1;
    const tpp::link::Status sent = ReportBay(request);
    if (sent.ok()) {
      kept.sequence = request.sequence;
      arm_heartbeat();
    }
    return sent;
  }

  /// Sets the measuring alarm to the interval of the settings, in place of the old one.
  void arm_measure() {
    runner().cancel(measure_alarm_);  // NotFound when there is none yet: nothing to do
    const std::uint64_t period_ms = 1000ull * static_cast<std::uint64_t>(settings.measure_interval_s);
    measure_alarm_ = runner().every(period_ms, [this](std::uint64_t now) { measure(now); }).value_or(0);
  }

  /// Sets the heartbeat alarm to one heartbeat after now, in place of the old one.
  void arm_heartbeat() {
    runner().cancel(heartbeat_alarm_);
    const std::uint64_t when = runner().now() + 1000ull * static_cast<std::uint64_t>(settings.heartbeat_s);
    const auto beat = [this](std::uint64_t) {
      arm_heartbeat();  // armed again in its own step: it keeps its row
      owe(parking::v1::kReasonHeartbeat);
      send_owed();
    };
    heartbeat_alarm_ = runner().once(when, beat).value_or(0);
  }

  /// Writes the bay, both levels, as of time now.
  void fill(parking::v1::Bay& bay, std::uint64_t now) const {
    std::memcpy(bay.name, parking::v1::kBayName, sizeof parking::v1::kBayName);
    bay.has_upper = true;
    bay.has_lower = true;
    fill(bay.upper, kept.upper, now);
    fill(bay.lower, kept.lower, now);
  }

  /// Writes one level, as of time now.
  static void fill(parking::v1::BayLevel& level, const tpp::fw::Decider& decider, std::uint64_t now) {
    const std::uint64_t age_ms = now - decider.since();
    level.state = state_of(decider.state());
    const std::uint32_t mm = std::min<std::uint32_t>(decider.last_mm(), 10000);  // parking.proto: 0 to 10000
    level.distance_mm = static_cast<std::int32_t>(mm);
    level.has_state_age = true;
    level.state_age.seconds = static_cast<std::int64_t>(age_ms / 1000);
    level.state_age.nanos = static_cast<std::int32_t>(age_ms % 1000 * 1000000);
  }

  /// The state of the proto for the state of the decider.
  static parking::v1::State state_of(tpp::fw::LevelState state) {
    switch (state) {
      case tpp::fw::LevelState::Free: return parking::v1::kStateFree;
      case tpp::fw::LevelState::Occupied: return parking::v1::kStateOccupied;
      case tpp::fw::LevelState::Unknown: break;
    }
    return parking::v1::kStateUnknown;
  }

  tpp::fw::AlarmId measure_alarm_ = 0;     ///< The measuring alarm.
  tpp::fw::AlarmId heartbeat_alarm_ = 0;   ///< The heartbeat alarm.
};
```

### What each member does

| member | called when | what it does |
|---|---|---|
| `started()` | every Boot (R20 b) | At power on (`kept.began` false): makes both deciders Unknown from now and owes the START report. Always: arms the measure alarm (row 0) and the heartbeat alarm (row 1), then `send_owed()`. Does not reset `kept` at a wake. |
| `link_up()` | the session opens | `send_owed()`: the report that is owed goes out. |
| `settings_changed()` | after a setting was stored | Arms both alarms again with the new values. |
| `settings_allowed(next)` | before a setting is stored | `free_above_mm` must be above `occupied_below_mm`. A range cannot say it. |
| `GetBay(request, bay)` | the call of row 34 | Writes the bay, both levels, as of now. The base checks the name. |
| `measure(now)` | the measure alarm | Reads the upper part, then the lower. Feeds each decider. A change is owed as CHANGE. Then `send_owed()`. |
| `owe(reason)`, `rank` | | One debt wins over another: start, then change, then heartbeat. One report pays all. |
| `send_owed()` | | Sends the report that is owed. If the link takes it, nothing is owed. If not, `runner().want_link()` (R21 b). |
| `report(reason)` | | Builds `ReportBayRequest`. The number is taken and the heartbeat is armed again **only when the report is sent**. |
| `arm_measure()`, `arm_heartbeat()` | | Cancel and set the alarm. The heartbeat arms itself again in its own step: it keeps its row (R20 c). |
| `thresholds()` | | The settings and `kFailLimit` as the decider takes them. |
| `fill`, `state_of` | | The proto's `Bay` from the two deciders. |

**What `kept` holds.** The two deciders, `sequence`, `began` and `owed`. Everything else of `App` is lost at a wake: the two alarm ids (set again in `started()`), the parts, the settings (the base puts the copy back: R20 h).

**What the owner's file does not name.** The transport, Link's `Connection`, the codec, the pins, the retained block, the sleep. It names three things of the library: `runner()` (alarms, `want_link()`), `tpp::fw::Decider`, and Link's `Status` and `Rpc`. The proto's `Reason` has a value `kReasonNone` in the sketch's generated names for "nothing is owed" (the proto's value 0 is "unspecified": it is never sent).

## 5. From power-on to the first message, and one ordinary wake

![One wake of the parking sensor](../assets/wake.svg)

**Decision.** The walk follows the life states of SH part 4 and the cycle of PW. The application is written once for every chip. Deep sleep ends in Boot, so the application object is built again at every wake. What must survive is one plain struct `Kept` (R20). The rest of the object is lost. The device keeps no session between reports: it asks for one when it owes a report (R21).

### The rules of R20 and R21, as they apply here

| rule | what it says | in the parking sensor |
|---|---|---|
| R20 (a) | An application that must remember something through a deep sleep declares one plain struct `Kept` and a member `kept`. The generated base saves it in the retained block before a deep sleep and puts it back before `started()`. At power on, and when the block fails its check, it is all zero. It must be trivially copyable and at most 128 bytes (a `static_assert` in the generated base). | `Kept` holds the two deciders (state, run of equal readings, failures in a row, last distance, time of the state), the number of the last report sent, a flag `began`, and `owed`: the reason of the report that is owed and not sent. On this Mac, with the sketch's `Kept` (two deciders of 24 bytes each, a 4-byte sequence, a flag, and a 4-byte reason): **64 of the 128 bytes**, trivially copyable; `Settings` is 20 bytes [measured: a 4-line program with `g++ -std=c++20` over the sketch's headers, 64-bit; the S3 was not compiled]. The limit is 128. |
| R20 (b) | `started()` runs at every Boot. It arms the alarms, always the same ones in the same order, and does not reset `kept`. | Two alarms, in this order: row 0 the measure alarm (every `measure_interval_s`), row 1 the heartbeat alarm (once, `heartbeat_s` after the last report that was sent). `began` false is the sign of a power on: only then are both levels made Unknown and the start report owed. |
| R20 (c) | The runner keeps the alarm table (due time and period, in the order of arming) in the retained block. At a wake an alarm armed in `started()` takes the due time of the row with the same order number. A due alarm fires right after `started()`. **Added:** an alarm cancelled and armed again in the same step keeps its row. **R22 d:** the table holds every alarm that is alive at the sleep, whenever it was armed. | "Every 30 s" keeps its beat through restarts. The added rule is needed here: the heartbeat is armed again by every report, and both alarms by every setting. **Open:** the sketch has the older rule: a row only for an alarm armed in `started()` or in the step of a cancel (its test `Retained.AnAlarmArmedOnItsOwnLaterIsNotKept`). The sketch was not changed for R22 d. |
| R20 (d), (e) | The clock goes on through a deep sleep. A chip that keeps RAM restores nothing. | Times in `kept` and `state_age` stay right. The same source runs on both. |
| R20 (f) | The retained block is at most 512 bytes: a check value, the clock offset, the alarm table, `kept` (at most 128), the settings copy, the crash record and the fault counters. A `static_assert` fails the build when a product's pieces do not fit. | **240 of 512 bytes** in the sketch, without the clock offset, the crash record and the counters [checked: SKP README, "Deep sleep"; test `Retained.BlockIsPlainAndSmall`]. With those (about 8, 32 and 32 bytes [estimate]) it is about 312 of 512. The earlier conflict is settled: part 10 now says 512 too [checked: power.md]. |
| R20 (g) | The Link session does not survive. | A new session is opened only when the application asks (R21). |
| R20 (h) | The settings live in the store (flash). A copy of the decoded `Settings` is in the retained block, so a wake reads no flash. The store is read at power on and when the block fails its check. A `setting_write` writes the store and the copy. | The five settings are 20 bytes in memory (15 encoded). The sketch has no store: its settings are the defaults at power on [checked: SKP README, "What they do not show"]. |
| R21 (a) | At a wake the transports are not started. Nothing is sent and no radio is on unless the application asks. | A wake that measures and finds nothing runs no radio. |
| R21 (b) | The application asks with `runner().want_link()`. The runner starts the transport (Bluetooth: connectable advertising), holds a keep awake for at most `link_wait_s` (5 s [assumed]), and calls `link_up()` when the session opens. With no session in that time the device may sleep. **R22 a:** after a wait that ended with no session the next ask is not before a back-off that starts at 60 s and doubles up to the heartbeat [assumed values]. | `send_owed()` calls it when a report cannot go. The back-off is designed, not shown: the sketch asks at every wake. |
| R21 (c) | A report made with no open session is not sent. The application keeps what it owes in `kept` and sends it in `link_up()`, or at once when a session is open. The report number is taken only when a report is sent. | `owed` is one reason. Start wins over change, change over heartbeat. One report pays every debt, because it carries both levels as they are when it goes. |
| R21 (d) | The session ends when the host closes it, or when nothing has arrived for `link_quiet_ms` (300 ms [assumed]) after the application's last send or served request (R22 c). That window is where the host sends a `setting_write` it has ready. One that comes later waits for the next session, at worst one heartbeat. | A report sent and a request served keep the session up. |
| R21 (e) | On a chip that keeps RAM and holds a session open, `want_link()` does nothing and the same source works. | Same source. |

**Rejected.** Keeping the whole application object in the retained block. **Why.** It could hold pointers, lambdas and alarm ids, which mean nothing after a restart. A plain struct of at most 128 bytes can be saved as bytes and checked by a `static_assert`.

### Power on to the first message

Each step has the life state, what happens, and the test that shows it. "Not shown" means no test shows it. The tests ran on this computer, on Link's memory wire, with a clock that each test moves and a simulated gateway; none ran on a board (section 6).

| # | state | what happens | shown by |
|---|---|---|---|
| 1 | **Boot** | Power on. The first act is to put every wired pin at its safe value; the parking sensor wires none. The runner starts the two distance parts: each `start()` puts its chip in a safe state. The reset reason is "power on". The retained block fails its check, so `kept` is all zero, the alarm table is empty and the clock offset is 0. | `Retained.PowerOnMakesKeptZero`. The rest is not shown: the sketch has no Boot. |
| 2 | **Check** | Storage is readable. The store is read for the settings: a new device has no record, so every field takes its default from `firmware.yaml` (30, 900, 600, 900, 3). The checked copy goes in the retained block (R20 h). Each part answers; a part that fails is marked faulty and the device goes on. There is no claim option, so the device does not enter Unclaimed. | The defaults: `SettingOutOfRangeIsRefusedAndNothingChanges` reads 30, 900, 600, 900, 3. The store and the faulty-part mark are not in the sketch; `DamagedBlockGivesTheDefaultsHereAndTheStoreWouldGiveTheWrittenValue` shows the gap. |
| 3 | on leaving Check | `started()` runs. `kept.began` is false, so both deciders are made Unknown at the time now and the start report is owed. The two alarms are armed: row 0 the measure alarm, row 1 the heartbeat alarm. Then `send_owed()` tries to send the start report. No session is open, so it calls `want_link()`. | `StartReportGoesOutOnceWhenTheLinkOpens` (number 1, START, both levels Unknown); `Link.NoGatewayTheWaitEndsAndTheReportIsStillOwed`. |
| 4 | **LinkWait** | The runner starts the Bluetooth transport: connectable advertising, with the beacon first (section 7). It keeps the chip awake for at most `link_wait_s`, 5 s. No gateway in that time: the radio goes off, the device sleeps, and the start report is still owed. It is asked for again at the next wake. | `Link.NoGatewayTheWaitEndsAndTheReportIsStillOwed`: awake exactly 5000 ms, the report goes once, as number 1, when the gateway comes back. The radio itself is not in the sketch. |
| 5 | **Running** | The gateway connects. Link's handshake ends in Open [estimate: five dependent packets, 150 ms: PW]. `link_up()` runs and calls `send_owed()`: the start report goes out (number 1, reason START). The number is taken, `owed` is cleared and the heartbeat is armed again, 900 s later. | `StartReportGoesOutOnceWhenTheLinkOpens`; `StartReportIsNotSentAgainWhenTheLinkReopens` (no second START after a new session). |
| 6 | **Running** | The host reads: the device information, `GetBay`, the settings (PS 7.6). A `setting_write` that it has ready is served in the same session, and its answer keeps the session 300 ms more. | `GetBayAnswersTheSameState`; `NewIntervalTakesEffect`; `Sleep.SettingWriteIsTakenWithAReportAndHoldsAfterTheNextSleep`. |
| 7 | **Running** | `link_quiet_ms` after the last traffic the runner closes the session. A local close raises no Lost (SH part 4). Nothing is due for 30 s. | `Link.ChangeFoundAtAWakeIsReportedWhenTheSessionOpens` (the session ends by the quiet time). A close by the host or by the device's own idle rule: not shown. |
| 8 | sleep | The runner chooses the depth: no hold, no open session, the next due time (30 s) is above `deep_sleep_min_ms` (27 s [estimate]). It saves `kept`, the settings copy, the alarm table and the clock offset in the retained block and starts a deep sleep that ends by time. | The save and the restart are simulated by `SleepRig`: it deletes the application, the runner and the device's link, and builds them again. A real deep sleep is not shown. |
| 9 | wake | 30 s later: the walk below. The first measuring is one interval after the start, so the first change report comes after `confirm_count` equal readings, 90 s after the start [checked: SKP README, "Open"]. | `ChangeIsReportedOnce`: the report comes at the third equal reading, not the second. |

### One ordinary wake

The wake that measures and finds nothing new. It is the case of about 2,740 of the 2,880 wakes a day [estimate: PW, 136 sessions a day].

| # | state | what happens | shown by |
|---|---|---|---|
| 1 | wake | The clock ends the deep sleep. The chip restarts. The alarm is a little late (100 ms in the rig). | `Sleep.MeasuringAlarmKeepsItsBeatOverTenSleeps`: ten sleeps, each planned for 1000 + k x 30000 ms exactly, no drift. |
| 2 | **Boot** | Every wired pin is put at its safe value (none are wired). The reset reason is "wake from deep sleep". The check value of the retained block is right, so Boot trusts it: it adds the clock offset to the clock, loads the alarm table, and puts `kept` and the settings copy back. No flash is read (PW decision 4; R20 h). The transport is not started (R21 a). | `Retained.SettingsCopyComesBack`; `Retained.AlarmsTakeTheDueTimesOfTheirOrderNumbers`. |
| 3 | **Check** | Short: no store read. The two parts start again. | Not shown. |
| 4 | on leaving Check | `started()` runs. `kept.began` is true, so `kept` is not touched. The same two alarms are armed in the same order. Each takes the due time of the row with its number. Nothing is owed, so `send_owed()` does nothing. | `Sleep.NothingIsReportedOverManyWakesWithoutAChange`. |
| 5 | **Running**, no session | The measure alarm is due and fires: `measure(now)` reads the upper part, then the lower, and feeds each decider. One failed reading changes nothing; ten in a row make the level Unknown. No level changed, so nothing is owed and nothing asks for the link. About 40 ms [estimate: PW]. | `NothingIsReportedWithoutAChange`; `Link.RadioStaysOffWithoutAChangeUntilTheHeartbeat`: 25 wakes, the radio time and the packets of the link do not move. |
| 6 | sleep | The same decision as step 8 above. The heartbeat is not due. The wake lasted about 0.25 s of 30 s [estimate: PW]. | `HeartbeatFires`; `Sleep.HeartbeatFiresAcrossSleepsOnce`: 900 s after the last report that was sent. |

**A wake with a change.** At step 5 the third equal reading changes a level. `measure()` owes a CHANGE report and calls `send_owed()`. No session is open, so `want_link()` runs. The runner sends the beacon (section 7), advertises as connectable, and keeps the chip awake for at most 5 s. The gateway connects, Link opens, `link_up()` sends the report (the number is taken now), the host may write a setting, the quiet time of 300 ms ends the session, and the sleep follows. The heartbeat and the tenth failed reading take the same path; two debts at once are one report. `Link.ChangeFoundAtAWakeIsReportedWhenTheSessionOpens`, `Link.TwoDebtsAreOneReportWithTheHigherReason` and `TenFailedReadingsInTenWakesMakeTheLevelUnknownOnce` show it on the memory wire.

**What the walk does not show.** A real deep sleep, a real clock offset, a real radio, and the store. The rig lets the gateway connect 100 ms after the device asks, and the handshake takes about 400 ms there, so a report is heard about 500 ms after the ask [checked: SKP README, "What they do not show"].

## 6. What the tests on the computer show

**What ran.** One program of 53 tests, built from `design/parking` with the real Link headers (runtime-cpp `ae96e81`, link `60d1346`), Link's nanopb adapter, nanopb 0.4.9.3, two simulated distance parts, a simulated gateway (the "host") on Link's memory wire, and a clock that each test moves. A copy of the folder, made on 27 December 2026, 14:49 (IST), was built in a scratch folder with `cmake` (debug) and run: **53 of 53 passed** [measured: `parking_test`, exit 0]. The sketch's README says the same 53 passed in four builds: debug, release, with the address and undefined-behaviour sanitizers, and with plain asserts [checked: SKP README, "Tests"]. Those other three were not run again here.

**Ran on this computer, never on a board.** A deep sleep is simulated: the rig `SleepRig` saves the retained block, **deletes** the application, the runner and the device's link, and builds them again from the block (R20). The clock goes on, and the host and the distances are the outside world.

### The tests, by name

| group | tests | what they show |
|---|---|---|
| **Reports** (6) | `ChangeIsReportedOnce`, `NothingIsReportedWithoutAChange`, `HeartbeatFires`, `HeartbeatCountsFromTheLastReport`, `StartReportGoesOutOnceWhenTheLinkOpens`, `StartReportIsNotSentAgainWhenTheLinkReopens` | A change is reported at the third equal reading, not the second, and once. 25 readings inside one state report nothing. The heartbeat comes 900 s after the last report, and a report moves it. The start report is number 1, reason START, both levels Unknown, once. |
| **Deciding** (4) | `FailedReadingDoesNotFlipTheState`, `ReadingBetweenTheTwoDistancesDoesNotFlipIt`, `ConfirmCountHoldsASingleOutlierBack`, `GetBayAnswersTheSameState` | A failed reading never flips a state. 700 mm keeps Free, 800 mm keeps Occupied. One or two outliers change nothing. `GetBay` gives the same states and distances as the report. |
| **A part that fails** (7, R12) | `NineFailuresChangeNothing`, `TenthFailureReportsUnknownOnce`, `GoodReadingEndsTheRunOfFailures`, `RecoveryNeedsTheConfirmCountAgain`, `Decider.FailureLimitCountsInARowAndReportsOnce`, `Decider.FailureLimitDropsTheRunOfEqualReadings`, `Decider.FailureLimitZeroMeansNever` | Nine failures change nothing. The tenth reports Unknown as a change, once. A good reading ends the run. Recovery needs the confirm count again. The decider alone does the same. |
| **Settings** (4) | `NewIntervalTakesEffect`, `SettingOutOfRangeIsRefusedAndNothingChanges`, `SettingThatBreaksTheOrderIsRefused`, `OtherMembersOfTheStandardServiceAnswerUnknown` | A write of 5 makes the part be read 5 s apart (30 s before). Every field below and above its range is OUT_OF_RANGE. `free_above_mm` not above `occupied_below_mm` is FAILED_PRECONDITION. The other members of the standard service answer `unknown`. The defaults are 30, 900, 600, 900, 3. |
| **Deep sleep** (11, R20) | `Sleep.MeasuringAlarmKeepsItsBeatOverTenSleeps`, `NothingIsReportedOverManyWakesWithoutAChange`, `HeartbeatFiresAcrossSleepsOnce`, `ChangeIsFoundWhenEachReadingIsInAnotherWake`, `ADifferentReadingInAnotherWakeBreaksTheRun`, `ReportNumberGoesOnAndTheStartReportIsNotSentAgain`, `TenFailedReadingsInTenWakesMakeTheLevelUnknownOnce`, `AGoodReadingInAnotherWakeEndsTheRunOfFailures`, `DamagedBlockIsACleanStart`, `DamagedBlockAfterSettlingForgetsTheLevels`, `TheSameScenarioWithoutSleepGivesTheSameReports` | Ten sleeps keep the 30 s beat with no drift. Three readings in three wakes give a change. The heartbeat keeps its due time across sleeps. The report number goes on. A bit changed in any of the 240 bytes of the block is a clean start. One scenario on a chip that restarts at every alarm (108 boots) and on a chip that never sleeps gives the same 8 reports. |
| **Session on demand** (7, R21) | `Link.ChangeFoundAtAWakeIsReportedWhenTheSessionOpens`, `RadioStaysOffWithoutAChangeUntilTheHeartbeat`, `NoGatewayTheWaitEndsAndTheReportIsStillOwed`, `TwoDebtsAreOneReportWithTheHigherReason`, `ASecondSessionInTheSameWake`, `WantLinkDoesNothingWhereTheSessionStands`, `WaitEndsWhenNoSessionOpens` | A change found before a session exists is reported once, with no gap in the numbers. 25 wakes with no change ask for no radio. With no gateway the wait ends at exactly 5000 ms and the report is still owed, then goes once as number 1. Two debts are one report. A chip with a standing session asks for nothing. |
| **Settings across sleep** (5, R20 h) | `Sleep.SettingWriteIsTakenWithAReportAndHoldsAfterTheNextSleep`, `RefusedSettingWriteChangesNothingAfterTheSleep`, `DamagedBlockGivesTheDefaultsHereAndTheStoreWouldGiveTheWrittenValue`, `Retained.SettingsCopyComesBack`, `KeepSettingsRefusesABadSize` | A write the host has ready is served in the session of a report and holds after the next sleep. A refused write changes nothing. A damaged block gives the defaults here, where the design would read the store. |
| **The retained block** (9) | `Retained.BlockIsPlainAndSmall`, `EveryByteOfTheBlockIsChecked`, `AlarmsTakeTheDueTimesOfTheirOrderNumbers`, `AnAlarmArmedAgainInTheSameStepKeepsItsPlace`, `AnAlarmThatRanOnceAndArmsItselfAgainKeepsItsPlace`, `AnAlarmArmedOnItsOwnLaterIsNotKept`, `KeptOfAnotherSizeIsACleanStart`, `KeepRefusesABadSize`, `PowerOnMakesKeptZero` | The block is 240 bytes of 512, `Kept` 64 of 128, `Settings` 20 of 32. An alarm armed in `started()` takes the saved due time. A re-armed alarm keeps its row. |

**Can they fail?** The README reports deliberate breaks of the code, each in a copy outside the folder: 17 in the first round (16 made a test fail), 10 more in the second, and 10 for the deep sleep (each made at least one test fail) [checked: SKP README, "Tests"]. They were not run again here.

### What they show for the product

- The application decides, reports on a change, at the heartbeat and at start, and takes a new interval, on the real protos, Link's real C++ headers and nanopb.
- It keeps its beat and its levels through a restart that destroys the application object, with one plain struct, 64 of the 128 bytes allowed.
- It asks for a radio only when it owes a report. A quiet wake runs no radio.
- The rules of R12 hold: one failed reading never flips a state, and ten in a row give Unknown, once.

### What they do not show

- **A real chip.** No `esp_deep_sleep_start`, no RTC memory (the block is a struct in the test), no wake by pin, no crash record, nothing measured on a board.
- **The store.** The sketch has none. Its settings are the defaults at power on and after a damaged block.
- **A real radio.** No Bluetooth, no advertising, no beacon. The gateway of the tests connects 100 ms after the device asks, the handshake takes about 400 ms, and a report is heard about 500 ms after the ask [checked: SKP README, "Deep sleep"]. The simulated radio is on about 800 ms for each report [measured: `link_ms` of the rig; it is the rig's clock, not a measurement of a radio]. 5 s and 300 ms are values of the sketch [assumed].
- **A real clock.** The rig adds a fixed 100 ms to each wake and the clock never goes back. A clock offset that is wrong, and the time of a real boot, are not tried.
- **A real distance part.** The two parts are simulated. The sensor kind is open.
- **A session that the device or the transport loses.** The tests end a session by the host or by the quiet time only.
- **A cut write of the block**, a block of older firmware with the same size of `Kept`, and a second restart before the first wake ends.
- **Power.** The tests do not measure whether 5 s (the rig) or 27 s (PW, S3 on ESP-IDF [estimate]) is where deep sleep pays.
- **A gateway that connects after the 5 s wait** while the device sleeps; and a gateway that is away for days, where the sketch tries at every wake (section 7).

## 7. What the beacon and the Link connection cost each other

**Decision.** The beacon and the Link session share one radio and are **never on the air together**. The beacon goes first: a run of non-connectable bursts that carry the state. Then, only when a session is wanted, Link's connectable advertising follows. Both end before the deep sleep.

**Rejected.** The state carried inside Link's connectable advertisement, so that the first 100 ms of the session's own advertising is the beacon (the "on change" case of PW as it is written there).

**Why.** Nobody has run an application's own advertising data beside Link's service on a radio (LN 4). It saves 3 bursts a session, 1.2 uA, about 3 days of 445 [estimate: PW]. That does not pay for a thing nobody ran. If LN 4 is answered "yes" on a radio, the saving can be taken later.

### 7.1 One radio, two kinds of advertising

| | the beacon | Link's service |
|---|---|---|
| kind | non-connectable advertising, 3 bursts [estimate: PW] | connectable advertising, restarted when a connection ends [checked: lk:docs/api.md:1803-1804] |
| data | the state, 4 bytes of payload (below) | Flags and the 128-bit service UUID, 21 bytes of 31, and the name in the scan response [checked: lk:docs/api.md:1786-1792, 1803] |
| who owns it | the firmware, through `bluetooth::Use` | `bluetooth::Connect` owns it; `Use` leaves it to the application, with no call and no example for it [checked: LN 4] |
| who asks for it | the application, with a call that does not exist yet (proposal below) | the application, with `runner().want_link()` (R21 b) |
| when | on a wake that owes a report (or on every wake: R5) | only when the device owes a report |
| how long | 3 bursts, 20 ms apart, 2 ms each [estimate: PW] | until the gateway connects: 100 ms [estimate: PW], and at most `link_wait_s`, 5 s [assumed] (R21 b) |

**The payload of the beacon** (a proposal; the beacon's own owner decides, SF part 11). Bluetooth legacy advertising holds 31 bytes [checked: lk:docs/api.md:1786]. The beacon is manufacturer-specific data: 2 bytes of header, 2 bytes of company number, then the payload. The company number is not decided.

| byte | what |
|---|---|
| 0 | format, 1 |
| 1 | bits 0 and 1: the upper level; bits 2 and 3: the lower level (0 unknown, 1 free, 2 occupied) |
| 2 | the health byte of SF part 11: life state, crash seen, part faulty, store failed, output forced safe |
| 3 | the low byte of the report sequence, so a gateway sees a missed report |

**The call for the beacon (proposal).** R21 gives the application `want_link()` and nothing for a beacon. A proposal, not decided: `runner().beacon(payload)`. The runner starts the radio, sends the bursts and stops it. It is a separate call, so that a beacon never opens a session. Without it the every-wake case has no way to send.

The distances are not in the beacon. `GetBay` gives them. If the same bytes shared the connectable advertisement, 10 bytes are left after the 21 of Link, so 6 bytes of payload would fit [arithmetic: 31 - 21 - 4]. The health byte is part of a decision that depends on LN 4 (SF part 11, "Open").

### 7.2 Energy: both choices of R5

[estimate: every number is from PW; the S3 module on ESP-IDF, battery A (3000 mAh), a real wake from Link, 30 s interval, 40 changes a day, 900 s heartbeat. Nothing was measured.]

| | **every wake** | **on change, beacon separate** | **on change, beacon in the session's advertising** |
|---|---|---|---|
| beacon sent | on each of 2,880 wakes a day | before each of 136 sessions (40 changes and 96 heartbeats) | none; the connectable advertising carries it |
| radio starts a day | 2,880 | 136 | 136 |
| average current | 334.5 uA | about 226 uA | 224.8 uA |
| battery life | **299 days** (0.82 years) | **about 442 days** (1.21 years) | **445 days** (1.22 years) |
| one year? | no | yes, by the estimate | yes, by the estimate |
| what the gateway hears | the state every 30 s | the state on a change, and every 900 s | the same |
| a lost sensor is noticed | within about 30 s | within about 900 s | the same |

The middle column is arithmetic on PW: 136 beacons of 0.654 mA*s add 1.2 uA, which takes 445 to 442 days. The quiet time of 300 ms (R21 d) adds about 2.5 uA more: 180 ms beyond PW's call and close (120 ms), at 7.6 mA, 136 times a day. That takes the on-change cases to about 438 days (beacon separate) and 440 days (beacon in the session's advertising) [estimate: arithmetic on PW].

What the numbers rest on:

- The on-change case keeps a year while the boot (`wake_ms`) stays under about 130 ms. The guess is 100 ms. At 200 ms it falls to 262 days [estimate: PW]. It keeps a year down to a 24 s interval.
- Other batteries, on change: 407 days (battery B), 224 days (battery C). The every-wake case: 274 and 150 days. A CR123A cell does not reach a year in either choice [estimate: PW].
- Open (PW): if Bluetooth keeps the power-management hold `ESP_PM_NO_LIGHT_SLEEP`, the waits inside a wake cost more: 299 falls to 250 and 445 to 407 days.
- A heartbeat of 60 s gives 237 days (every wake) and 284 days (on change) [estimate: PW].

**Cost of the choice.** The first choice gives a proof of life every wake. The second gives silence between heartbeats. The year is settled by the owner, and only the second reaches it by the estimate. The file `firmware.yaml` shows `when: on_change` for that reason. It is **not** the owner's decision (section 10).

### 7.3 Energy: when the gateway is away, and what a stranger costs

**A gateway that does not answer.** A device that owes a report advertises for at most 5 s (R21 b). With no gateway it sleeps and the debt stays in `kept`. **Without a back-off**, which is what the sketch does, it asks again at the next wake, so every 30 s: the wake runs `started()`, which calls `send_owed()` [checked: SKP `app/parking.hpp`; test `Link.NoGatewayTheWaitEndsAndTheReportIsStillOwed`]. At the mean current of PW's step 1 (10.9 mA for the advertising) one attempt of 5 s costs 54.5 mA*s, 15 uAh at the load and about 18 uAh at the battery [estimate: arithmetic on PW]. One attempt at every wake is about 51 mAh a day against the 5.4 mAh of a normal day. That is 2% of the usable battery each day. With the gateway away for good the battery lasts about 42 days [estimate]. A gateway that is down for 10 days costs about 94 days of life [estimate]. **That is what happens without the back-off. A battery cannot pay it, and the design does not do it.**

**The back-off (R22 a).** After a wait that ended with no session, the device does not ask again at once. The next ask is not before a back-off that starts at 60 s and doubles up to the heartbeat (900 s by default) [assumed values; build keys `link_backoff_s` and `link_backoff_max_s` in the proposal of section 3]. The waits are 60, 120, 240 and 480 s, then 900 s. At the cap that is 96 asks a day, about 1.7 mAh a day against the 51 of an ask at every wake [estimate: arithmetic, 96 asks of about 18 uAh each at the battery]. **Designed, not shown:** the sketch has no back-off and asks at every wake [measured: `link_ms` of the rig is 5000 for each ask, test `Link.NoGatewayTheWaitEndsAndTheReportIsStillOwed`]. The cost of the back-off: a report that is owed waits for it, so a gateway that comes back is heard within the back-off, at most one heartbeat. Open (section 10): whether a new change cuts the back-off short, and who keeps it (the runner or `kept`).

**A stranger.** A session that nobody closes is closed by the device after `idle_close_s` (30 s [assumed]; R9). A stranger who connects and says nothing holds the sensor awake: 30 s at 7.6 mA is 63 uAh, about 48 times the 1.3 uAh of a normal session [estimate: PW's mean session current]. It is about 1% of the 5.4 mAh that the sensor uses in a day. Connectable advertising is on the air about 136 times a day, 100 ms each time [estimate]. Anyone in range can connect in that window, and the gateway cannot, while the one connection is held (US 13.7).

### 7.4 The cost in time: a new interval waits

**What happens.** The device keeps no standing session. The host can reach it only when the device opens a session. The device opens one for the start report, for a change, and for the heartbeat. Nothing else: `want_link()` is called only for an owed report. So a new interval waits for the next change or the next heartbeat.

| case | when the host can write |
|---|---|
| default heartbeat, nothing changes | within 900 s of the last report: **the worst wait is the heartbeat, 900 s** |
| a car arrives or leaves | at the report, 60 to 90 s after the car moved (the third equal reading) |
| the heartbeat set to 86400 s (its largest value) | up to a day |
| the heartbeat set to 10 s (its smallest) | up to 10 s, and the battery falls with it |
| the device is out of the gateway's range | never; the heartbeat is missing and the gateway can say so |

After the write is accepted, `settings_changed()` arms the alarms again, so the new interval starts at once: the next measuring is one new interval after the write (`NewIntervalTakesEffect`: the part is read 5 s apart after a write of 5, 30 s before). The worst wait for the new interval to take effect is then the heartbeat plus about 1 s, the length of one session [estimate: PW, 0.58 s].

**What the host must do.**

1. Keep the write ready: one pending `setting_write` for each device, queued until it is accepted.
2. Send it as the first call after Link's Open, without waiting for the device's report. The session ends `link_quiet_ms` (300 ms [assumed]) after the application's last send. A request that the device serves keeps it 300 ms more, so a write that arrives in that window is answered in the same session (R21 d) [checked: SKP README, R21 d].
3. Read the setting back (`setting_read`) to see that it was applied. A repeat is safe: a value equal to the current one answers OK with no callback and no flash write (PS 8.4).
4. Expect PERMISSION_DENIED (7) over Bluetooth, unless `dev_open_radio` is on or Link has encryption (R13). The wait above applies only after that.
5. Treat a missing heartbeat, 900 s plus a margin, as a lost sensor.

**Rejected.** A listen window on every wake, so that the host could write at once. **Why.** It needs the radio started on every wake and a receive window of, say, 20 ms at 93 mA [published: DS3 p.67 Table 5-8, via PW]. That adds the 84 uA of the every-wake radio start and about 73 uA of listening to the on-change case: 445 falls to about 260 days [estimate: arithmetic on PW]. The year is lost to save a wait that a sealed sensor already has by design.

### 7.5 What each costs the other, in short

| the beacon costs the session | the session costs the beacon |
|---|---|
| About 40 ms of the radio before a session (3 bursts, 20 ms apart) and 1.2 uA, 3 days of 445 [estimate]. | Link restarts connectable advertising when a connection ends [checked: lk:docs/api.md:1803-1804]. So the runner must stop the transport when the wish for a session is over (R21 b), and the sleep must follow, or the radio keeps advertising. `Connect` starts, owns and stops the stack [checked: lk:docs/api.md:1803]. |
| A beacon can be forged. A gateway can trust a session more than a beacon, once Link has keys (US 13.6). | One connection at a time [checked: lk:docs/api.md:1709]: by the decision above no beacon is sent while a session is open. A device with two things to say says them one after the other. |
| It needs `Use` and an advertising call that does not exist yet (LN 4). | In the every-wake case a session pays no second radio start, because the beacon started the radio on that wake [estimate: PW counts one radio start for each wake]. |

## 8. Goal 3's test: what a new kind of sensor needs

**The test.** Goal 3 of the index: "About 80% of device code comes from the proto, the plugins and the shared library. Test: a new sensor = a proto change + a wiring change + one function." The brief of this part words it as "a change in the proto, a change in the board file, and one hand-written function". The "board file" is read here as the wiring of `firmware.yaml`, which names the board and the parts. The board folder of Link, and `boards/NAME/pins.yaml` of the library, change only for a new board or a pin that its table refuses (SF part 9).

**Method.** Two changes are worked out on the files of this sensor. Each is a list of files with lines. Lines of C++, YAML and proto that someone writes are counted. Generated files are named and not counted. Every line count of a change is an [estimate]: nothing was written. The base counts are [measured]: `app/parking.hpp`, `fw/decider.hpp` (92 lines, 62 of code) and `parking.proto` (167 lines, 101 of code).

### (a) Another model of distance sensor

The same quantity, another chip: say a time-of-flight chip on a bus where the first sensor was an ultrasonic module.

| file | what changes | lines |
|---|---|---|
| `proto/parking/v1/parking.proto` | nothing. The proto says `distance_mm`, not a chip | 0 |
| `link.yaml`, `link.lock` | nothing | 0 |
| `firmware.yaml`, `wiring` | for the two rows: `kind` (the new chip) and the pins or the bus and address that the kind needs, in place of `pin` | 4 to 8 changed [estimate] |
| board file (`boards/esp32s3/pins.yaml` of the library, Link's `esp32s3` folder) | nothing, unless a pin of the new wiring is refused by the table, and then `fw check` says which | 0 |
| `parts/<chip>.hpp`, **new, hand-written** | one class derived from `tpp::fw::Distance` with two members: `start()` (put the chip in a safe state) and `read_mm()` (a Result: the distance, or why there is none). It uses `tpp_hw_i2c_transfer` (or SPI, ADC, a pin) | 30 to 60 [estimate] |
| `test/` | a test of that part with a simulated bus. The part is not run on a computer without one | 30 to 60 [estimate] |
| `app/parking.hpp` | nothing. It knows only `parts.upper.read_mm()` | 0 |
| generated files | the base names the new class for `parts.upper` and `parts.lower`. The generator is not written | 0 by hand |
| the battery estimate | `sensor_ma`, `measure_ms` and the load switch change, so the year must be checked again (a 20 mA, 50 ms sensor gives 264 days on the S3 in the every-wake case [estimate: PW]) | not code |

**Verdict.** Yes, and with less than the test asks. There is **no proto change**, because the proto never names a sensor. The wiring change is the `kind` and its pins. The one hand-written function is the part: one class, two members. The owner's application does not change.

**Where it is not true.**

1. **The chip may need an hw function that does not exist.** The hw has pins, an ADC, I2C and SPI [checked: SH part 2, "The functions"]. It has **no microsecond timing and no pulse measuring**. An ultrasonic module with a trigger pin and an echo pin needs the width of the echo. `tpp_hw_pin_watch` posts a record with a time, which is Link's clock in milliseconds [checked: SH part 3, "From an interrupt to the application: post"; assumed: the unit of the record's time]. One millisecond of echo is 171 mm of distance [arithmetic: 343 m/s, there and back]. The two thresholds of this product are 300 mm apart (600 and 900). So such a part needs a new hw function (a pulse width in microseconds) and one implementation of it per framework. That is the library, not one function. [proposal: `tpp_hw_pulse_us`; not designed]
2. **A chip with a UART needs the second UART.** The second UART is not decided (SH part 2).
3. **How the wiring finds the class is not designed.** `kind` and `parts/` exist as names only (FB A.3). The generator needs a rule that turns `kind: X` into a header and a class. Until then a person writes one line in the base.
4. **The year.** A hungrier sensor costs battery. That is a number to recompute, not code.

### (b) A sensor of another quantity

A magnetic sensor that gives a field in microtesla, not a distance. A car changes the field near the bay.

| file | what changes | lines |
|---|---|---|
| `proto/parking/v1/parking.proto` | `BayLevel` gets a field for the reading (`field_ut`, number 4) with its range. `Settings` gets the two thresholds of the field (numbers 6 and 7) with ranges, and the comments with their defaults. The words "distance" in the comments stay for the other product, or change | 20 to 28 added [estimate] |
| `link.lock` | no new row (the hash covers names, not fields) [checked: PS 7.1]. The schema digest changes, so `SchemasDiffer` fires for an old tool [checked: PS 7.1] | 0 |
| generated files | Link's bounds of `Bay` and `ReportBayRequest` grow; the nanopb structs and the options are written again | not by hand |
| `firmware.yaml` | the `wiring` rows (`part: magnetic`, `kind`, bus or pins); two more defaults in `settings:`; if the sensor's interrupt is the wake source, a wake pin on an RTC pad | 8 to 12 changed [estimate] |
| board file | nothing, except that a wake pin must be an RTC pad of one level (SF part 9, check 6) | 0 |
| `parts/<chip>.hpp`, **new** | the part of the chip: `read_ut()` and `start()` | 30 to 60 [estimate] |
| the part interface (library, **new**) | a class `MagneticField` with `read_ut()`. `Distance` returns an unsigned millimetre value and cannot carry it | about 10 [estimate] |
| the decider (library, **new**) | The decider of this product turns two distances and a count into a level, "below is occupied". A field has a sign, a baseline that drifts with temperature, and "above the baseline is occupied". That is a new rule, not a new unit | 60 to 90 [estimate; `Decider` is 62 code lines] |
| `app/parking.hpp` | `measure()` calls `read_ut()` and the new decider, `thresholds()` reads the new settings, `fill()` writes `field_ut`, `Kept` changes if the decider has a baseline | 10 to 15 changed [estimate] |
| `test/` | a simulated magnetic part, and tests of the new decider | 100 to 150 [estimate] |
| generator table | `magnetic` is a new part type name for the base | about 5 [estimate] |

**Verdict.** **No.** It is a change in the proto (several fields and two settings), a change in the wiring and in the settings defaults, and **three** pieces of hand-written C++, not one: the part of the chip, a part interface, and a decider. It also changes three members of the owner's application. The one function of the test is the first piece only.

**Where it is not true, and why.**

- **The library and the application are written against a distance.** The interface `Distance`, the `Decider` and the field `distance_mm` all say it. A sensor of another quantity is a new column through every layer.
- **The rule of the decision is new.** For a distance, "near and far with two thresholds" is the whole rule. A field needs a baseline. That is design work, not typing.
- **The proto has to grow in two messages.** A new product that sends only a field would write its own proto instead of adding to this one. That is cleaner, and it changes every file of the list above except the part of the chip.

**What would make (b) pass.** Make the part interface a reading with a unit (`Reading`: a signed value and a unit code), and make the decider work on a signed value with a direction and, later, a baseline. Then the wiring says which quantity, the proto says its unit, and a new quantity whose rule is "near and far with a hysteresis" is again proto, wiring and one function. A decider with a drifting baseline stays a library piece. The change costs a template parameter or a direction flag in the library [estimate: about 10 lines]. It is not designed and not decided. It is an owner decision (section 10).

**Rejected.** Feeding the field to the existing `Decider` as if it were a distance. **Why.** It lies about the unit, the proto would still say "distance", the thresholds could not be given in microtesla, and a baseline cannot be added to it.

### The verdict of goal 3 for this product

| | the test says | (a) another model | (b) another quantity |
|---|---|---|---|
| a change in the proto | yes | **none needed** | yes, and bigger than "a change" |
| a change in the board file (the wiring) | yes | yes | yes, with defaults of settings |
| one hand-written function | yes | yes: a class of two members | **no**: a part, an interface and a decider, and edits to the application |
| holds | | **yes**, except where the hw lacks a function (pulse timing, the second UART) | **no** |

The goal holds for a sensor of the same quantity, where the proto, the library and the application already agree. It does not hold for a new quantity until the part interface and the decider are made general (above).

## 9. The count

**Method.** The method of GN 14.2. Every file of the finished project is in one of four classes: **generated** (a tool wrote it, it is never edited), **shared runtime** (it lives in a runtime repository and is compiled in), **framework** (not ours, not counted), **hand-written** (the owner wrote it; the proto and the YAML files too, though they are not device code). Measured lines come from `design/parking` and `examples/parking`. A line with [estimate] has no file yet.

### Every file

| file | class | made by, or lives in | lines | mark |
|---|---|---|---|---|
| `firmware.yaml` | hand-written | the owner | 47 (41 code) | [measured: `wc -l`; code = no blank, no comment line] |
| `link.yaml` | hand-written | `fw new` writes it, the owner keeps it | 11 (9 code) | [measured] |
| `proto/parking/v1/parking.proto` | hand-written | the owner | 167 (101 are code) | [measured] |
| `app/parking.hpp` | hand-written | the owner | **169** (**127** code lines by the README's command) | [measured: SKP; section 4] |
| `parts/<chip>.hpp` | hand-written | the owner | about 60 | [estimate: section 8, case (a), 30 to 60]. Not written: the sensor kind is open |
| `test/` of the owner (the `*_test.cpp` files) | hand-written | the owner | undefined in the sketch, 53 tests | [measured]; not in the device image |
| `link.lock` | generated | protoc-gen-link, then committed | 31 | [measured]; it is the same file as `examples/parking/proto/link.lock` |
| `gen/link/`: `link.table.hpp`, `Parking.service.hpp`, `Parking.link.hpp` | generated | protoc-gen-link | 142 | [measured: SKP `gen/device`] |
| `gen/link/`: `Device.service.hpp`, `Device.link.hpp` | generated | protoc-gen-link (needs the project's table) | 110 | [measured] |
| `gen/link/` `.options`: `parking.options`, nine standard | generated | protoc-gen-link `target=nanopb` | 5 + 62 | [measured]; the nine are used only to make the shared nanopb files |
| `gen/nanopb/parking/v1/parking.pb.{c,h}` | generated | nanopb 0.4.9.3 | 261 | [measured] |
| `gen/nanopb/tpp/firmware/v1/*.pb.{c,h}`, 18 files; `google/`, 4 files | shared runtime | nanopb, committed in runtime-cpp `firmware/gen/` (R14) | 2,233 + 315 | [measured]; the same for every project |
| `gen/firmware/`: the base `parking.app.hpp`, `commands.hpp`, `settings.hpp`, `codecs.hpp`, `types.hpp` | generated, **not written**: protoc-gen-firmware would write them | by hand in the sketch, `would-generate/` | 309 | [measured]. What a generator would write is [estimate]: it may differ. `commands.hpp` (the glue of the standard service) may belong to the shared library instead |
| `gen/esp-idf/` build files and `main` | generated, not written | protoc-gen-firmware | about 60 | [estimate: GN 14.2]; not device code |
| `gen/host/`, `gen/test/` | generated | protoc-gen-link role=host; protoc-gen-firmware | 319 (host) | [measured]; not in the device image |
| the firmware library, the sketch's pieces: `fw/` of `design/blink` (runner, alarms, retained block, link wish, hook, app, parts, distance part) and of `design/parking` (decider, settings) | shared runtime | runtime-cpp `firmware/` | 578 + 165 | [measured]. The whole library is [estimate: about 3,920, GN 14.2]: the life states, the standard service, the log and the health are not in it |
| `hw/esp-idf/`, `boards/esp32s3/` | shared runtime | runtime-cpp `firmware/` | about 750 | [estimate: GN 14.2] |
| Link: `src`, `include`, `hub`, `drivers`, os port, UART port, board, nanopb adapter | shared runtime | runtime-cpp `link/` | 17,106 (11,989 are code) | [measured: GN 14.2] |
| nanopb runtime | shared runtime, not ours | nanopb | 4,636 (3,082 code) | [measured: GN 14.2] |
| ESP-IDF, FreeRTOS, NimBLE | framework | Espressif, Apache | not counted | |

The totals of lines in the table are not added: the file lines are counted as the files are, comments and blanks included, unless "code" is given.

### Three counts

| count | device code | the owner's C++ | its share |
|---|---|---|---|
| **1. Without the Link and nanopb runtimes**: generated Link headers (142 + 110), all nanopb (261 + 2,548), `gen/firmware/` (309), the library and hw (about 4,670), and the owner's C++ | about 8,269 | 229 (the app 169 and a part of about 60) | 2.8% |
| **2. With them**: plus Link 17,106 and nanopb 4,636 | about 30,011 | 229 | 0.8% |
| **3. What the project adds.** The owner's 454 lines (`firmware.yaml`, `link.yaml`, the proto, the app, and a part of about 60) against what is generated for this project alone: Link headers of `Parking` 142, its options 5, its nanopb 261, `gen/firmware/` 309, build files about 60 = **777** | about 1,231 | 454 | generated: **63.1%** |
| 3, if `gen/firmware/` and the build files are half of the estimate | about 1,047 | 454 | generated: 56.6% |

[measured and estimate: arithmetic on the table above; 369 of the 777 generated lines of count 3 are estimates, and the part is an estimate]

### What the counts say

- **Counts 1 and 2 cannot fail.** The library is big, and it is the same for every application. They stay under 3% for any application (GN 14.2, "Rejected"). They are given because the method asks for them.
- **Count 3 is below the goal.** About 63% of what the project adds is generated (57% if the estimates are half), against the goal's 80% and Blink's 80% (75% at half) [checked: GN 14.2]. The reason is the application. Blink's C++ is 14 code lines. The parking sensor's is 127 code lines by the README's command, because the application has logic: a measuring alarm, a decider call, an owed report, the settings hooks and the `Kept` struct.
- **The proto weighs more here.** Its 167 lines are the largest hand-written file after the tests. Link's rules ask for a resource, a `name`, comments and bounds on every field (PS 7.3).
- **The part is not in the count.** It is the one function of goal 3. It is estimated, not written.
- **The test that matters is section 8.** A model of another distance sensor is about 34 to 68 lines of hand-written code and wiring, and none in the proto or the application [estimate: section 8]. A sensor of another quantity is about 240 to 370 lines, with 100 to 150 of tests, and it changes the proto, the library and the application [estimate: section 8].

**Open:** every estimate waits for the file it estimates. They are replaced by [measured] when the plugin and the library exist.

## 10. Decisions for the owner, Open, Not checked

### Decisions for the owner

Each has a recommendation and a cost of change. All numbers are [estimate: PW] unless a mark says otherwise. The rulings settled the rest: the defaults of R12 (30 s, 900 s, 600 mm, 900 mm, 3), the interval as a setting without `SetInterval` (R13), the report that waits (R21), the retained block of 512 bytes (R20 f), the lost report and its repair (R22 b), and the rule of the back-off (R22 a). What stays is below.

| decision | recommended, or where it stands | cost to change later |
|---|---|---|
| **R5: the beacon on every wake, or only on a change and at the heartbeat** | Not settled. Only "on a change" reaches the settled year by the estimate: about 438 days with a separate beacon before each session and the quiet time of R21, against 299 days for every wake. The year then holds only while the boot is under about 130 ms (100 ms is a guess). `firmware.yaml` shows `when: on_change` for that reason alone. | Low in code: one value and one rule of the application. It changes what the gateway sees: silence between heartbeats, and a lost sensor noticed after 900 s, not 30 s. A gateway that needs a proof of life at every wake needs the other choice and a bigger battery or a longer interval. |
| **R13: the interval over Bluetooth** | Not settled. The write is refused until Link has encryption, unless `dev_open_radio` is on. So a sealed sensor keeps the interval it left the bench with. Options: (1) the cable at the bench, (2) `dev_open_radio` in a development build only, (3) wait for Link's encryption. Only (1) works in a release build today. | None in code: it is a switch and a rule. Waiting for Link's keys means no change in the field until then. Anyone in range can write when the switch is on. |
| **The back-off values (R22 a)** | The rule is ruled: after a wait with no session the next ask is not before 60 s, doubling up to the heartbeat. The values 60 s and "up to the heartbeat" are [assumed], and the keys `link_backoff_s` and `link_backoff_max_s` are a proposal. Without it, a gateway that is away costs about 42 days of battery, and 94 days are lost for each 10 days of outage (section 7.3). | The two values are build keys: one line each. Where the back-off is kept (the runner or `kept`) changes about 5 lines of the application or a few bytes of the runner [estimate]. |
| **A lost report (R22 b)** | Ruled: a report is best effort, the next one repairs a lost one at the latest 900 s later, and the host sees the gap in `sequence`. Recommended: accept. A sensor that must know a report arrived needs an acknowledged topic, which is asked of Link (LINK-NEEDS 12). | `delivery: acknowledged` is one line in `link.yaml` and `link.lock` does not change [checked: PS 7.1]. It costs about 0.2 mA*s in each session, and `owed` could then be cleared only at the acknowledgement. |
| **The fault limit** | `kFailLimit = 10` is a constant of the application: 10 failed readings in a row (R12). At 30 s it is 5 minutes. At an interval of 1 h it is 10 hours. Options: keep it, make it a limit in time, or make it a sixth setting. | A sixth setting adds a field, a range and a default in `firmware.yaml`. A field added to a message is compatible. A change of the constant is one line. |
| **The call for the beacon** | A proposal only: `runner().beacon(payload)`, a separate call so that a beacon never opens a session (section 7.1). R21 gives the application `want_link()` and nothing for a beacon. Without a call the every-wake case has no way to send. | New code in the library and in each hw implementation; the application would change by one line. Not designed. |
| **The smallest interval** | The range of `measure_interval_s` is 1 s to 3600 s. Below `deep_sleep_min_ms` (27 s [estimate]) the device would rest in light sleep, and at 10 s the battery lasts 163 days on change and 105 days on every wake, even in deep sleep. A host can write such a value. Option: a range of 30 s to 3600 s. | A range is in the proto: a narrower range is a break for a host that writes 10 s. Decide before the first product ships. |
| **Generalise the part interface** | Not decided. Another model of distance sensor passes the test of goal 3. Another quantity does not. The fix is a general reading and a general decider, about 10 lines in the library [estimate] (section 8). | About 10 lines in the library [estimate]. After a second sensor kind exists it is a break of the interface. |

### Open

- **The beacon has no call.** R21 gives `want_link()` for a session. Nothing sends the beacon. A proposal is in section 7: `runner().beacon(payload)`. It stays a proposal.
- **The beacon and Link on one radio** (LN 4): never run. The health byte of SF part 11 depends on it.
- **The back-off** is designed and not shown. Three things are not ruled. (1) Who keeps it: the application (a count in `kept`) or the runner. A proposal for the lead: the runner. (2) Whether a new change cuts the back-off short: a car that arrives 10 s after a failed ask waits up to 900 s for its report. The reading here is no. (3) The values, which are [assumed].
- **A report lost after it was sent** (R22 b) is ruled and not tried: no test makes a report get lost, and no test acknowledges one.
- **The alarm table against R22 d.** The ruling says the table holds every alarm alive at the sleep. The sketch gives a row only to an alarm armed in `started()` or in the step of a cancel (test `Retained.AnAlarmArmedOnItsOwnLaterIsNotKept`). The sketch was not changed. A saved row that `started()` does not arm again has no function to call; it is ignored [assumed].
- **The life state of a wake with the transports off.** [shape.md](shape.md) part 4 reads it as LinkWait without a radio, and says the name does not fit well. No ninth state is added.
- **The hw lacks a pulse width in microseconds.** An ultrasonic part with an echo pin cannot be written with the hw of today (section 8, case (a)). The second UART is not decided either.
- **How `kind` finds its class.** `parts/` and `kind` are names only.
- **The place of the build values.** `mode`, `deep_sleep_min_ms`, `bound_ms`, `idle_close_s`, `link_wait_s`, `link_quiet_ms`, `link_backoff_s` and `link_backoff_max_s` have no place in `firmware.yaml` [checked: FB:642]. The file shows one. R22 e writes `link: on_demand`; the file spells it `mode: on_demand` (section 3).
- **The settings glue at start.** PS 8.4 says it calls `settings_changed()` once at start, and writes it with an argument (`settings_changed(const Settings&)`); the application's hook has none. Under R20 (b) the alarms are armed in `started()` in a fixed order. R20 (c) keeps a row for an alarm armed again in the same step, so the table is stable if both run, but the order of the two calls is not written down.
- **Time across deep sleep.** The offset depends on the RTC clock, whose accuracy was not read [checked: PW, Open]. A heartbeat of 900 s drifts like that clock. Whether the drift matters for a gateway that watches for a missing heartbeat is not known. Where the offset is added is not designed (shape.md part 2).
- **The first report says Unknown.** The first measuring is one interval after the start, so the first change report comes 90 s after the start. The sketch's own open points are in its README: an Unknown level keeps its last distance (the proto says 0 means none yet), and a level that never had a state reports nothing when its part fails.
- **Is a claim wanted?** There is no claim option in the build. A sensor in the field then has no owner flag.

### Not checked

- **Nothing ran on a board.** No radio, no chip, no deep sleep, no real clock, no flash, no store.
- The beacon, its payload and its place beside Link's service were never run. The beacon is a design, not code.
- No part for a real distance chip exists. The sensor kind is open. The two parts of the tests are simulated.
- `firmware.yaml` loads as YAML. Nothing reads it, and `fw check` does not exist.
- The generator does not exist. The files of `would-generate/` are written by hand.
- Every battery number is the estimate of PW. No current, boot time or wake time was measured, and the module datasheets were not read.
- The line counts of section 8 are estimates. Nothing was written for them.
- `sizeof(Kept)` was measured on this Mac (64-bit), not for the S3.
- A deep sleep is simulated in the tests by a rig that deletes the application, the runner and the device's link, and builds them again with the retained block. No chip lost its RAM. The gateway of the tests connects 100 ms after the device asks.
- The back-off of R22 a, a report lost after it was sent (R22 b), and the alarm table of R22 d are not in the sketch (sections 7.3 and 10). Its "on demand" is a flag that its test rig sets; nothing reads `mode: on_demand` from `firmware.yaml`.
- The 53 tests were built in a scratch folder and run in the debug build twice (for section 6, and again while this file was revised: 53 of 53 passed). The other three builds and the deliberate breaks of the README were not run again.
- Link was read at two snapshots (link `60d1346`, runtime-cpp `ae96e81`). Link's Bluetooth transport was not run with a phone or a gateway.
