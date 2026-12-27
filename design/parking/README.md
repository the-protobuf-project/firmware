# Parking sensor sketch (throwaway)

Proves that the application of the parking sensor can be written as designed, on the real Link C++ headers (runtime-cpp ae96e81, link 60d1346) and Link's nanopb adapter
(`link/adapters/nanopb`): a C++ device and a C++ host on Link's memory wire, two simulated distance parts, and a clock that each test moves. One bay, two levels. The
application measures on an alarm, decides each level, publishes `ReportBay` at a change, at the heartbeat and once at start, answers `GetBay`, and takes a new interval as the
general command `setting_write` of the standard service. A part that fails ten times in a row makes its level Unknown, and that is reported once.
It also shows that this application can live through a **deep sleep that ends in a restart** (R20, section "Deep sleep"): the application keeps what must survive in one plain
struct, and a simulated chip really destroys the application and the runner at every sleep and builds them again.
**Ran on this computer; never on a board.** No chip, no board code, no generator.

## Commands from a clean folder
```sh
D=<this folder>                      # embedded/firmware/design/parking
RT=<runtime-cpp>                     # the real sibling is ../../../runtime-cpp from here; the sketch used the snapshot at ae96e81
NB=<embedded>/.toolchains/nanopb     # nanopb 0.4.9.3: the checkout only; nothing is downloaded or copied
W=<scratch folder>                   # plugin, nanopb wrapper and all build output: nothing is written into $D (but gen/) or $RT
# 1. gen/ again (optional: gen/ is kept). Needs protoc, a Python that has the protobuf module, and cargo (offline) for the plugin, or TPP_PLUGIN=<protoc-gen-link>.
#    TPP_LINK_SRC=<link checkout> picks the plugin sources; TPP_FW_PROTO, TPP_PRODUCT_PROTO, TPP_INC_GOOGLE, TPP_INC_BUF and TPP_EMBEDDED name the other inputs (see generate.sh).
$D/generate.sh $W/work
# 2. three builds, each from a clean folder (C++20, -Wall -Wextra -Wpedantic -Werror, no exceptions, no RTTI): debug, release, sanitizers on every target (Link, nanopb, the sketch)
for t in debug release asan; do
  case $t in debug) F="-DCMAKE_BUILD_TYPE=Debug";; release) F="-DCMAKE_BUILD_TYPE=Release";; asan) F="-DCMAKE_BUILD_TYPE=Debug -DTPP_SANITIZE=ON";; esac
  rm -rf $W/build-$t && cmake -S $D -B $W/build-$t $F -DTPP_RUNTIME_CPP=$RT -DTPP_NANOPB_DIR=$NB   # add -DTPP_FW_PLAIN=ON for plain asserts
  cmake --build $W/build-$t --target parking_test -j8 && $W/build-$t/parking_test                  # or: ctest --test-dir $W/build-$t
done
# 3. the owner's lines: code lines (no blank line, no comment line), then all lines
cat $D/app/*.hpp | grep -cvE '^[[:space:]]*(//.*)?$'; cat $D/app/*.hpp | wc -l
```
Tests use googletest if CMake finds it, else the minigtest of the runtime (this computer: minigtest), else plain asserts (`-DTPP_FW_PLAIN=ON`).
The sketch reuses, read only, `fw/` (runner, alarms, retained block, parts, the distance part) and `hw/` of `design/blink`; `-DTPP_BLINK_DIR` names it (default `../blink`).
Blink's own build is in its README (`design/blink`); its seven tests are unchanged. Blink's CMake has no sanitizer switch: the sanitizer build of Blink passes the flags in `CMAKE_C_FLAGS`, `CMAKE_CXX_FLAGS` and `CMAKE_EXE_LINKER_FLAGS`.

## Deep sleep
On the first chip (ESP32-S3) a deep sleep ends in a restart: the application object is built again, so every member and every alarm is lost [checked: docs/design/power.md, "Deep sleep ends in Boot"]. Before this round the
parking application kept its two deciders, the report number and `start_sent` in members and its alarms in the runner, so it could not have run on a battery. R20, the lead's rule, closes it.
Its seven points and what the code does:
| R20 | What the code does | Where |
| --- | --- | --- |
| (a) `struct Kept` and a member `kept`; at most 128 bytes, trivially copyable; zero at power on and after a block that fails its check | The two deciders, the report number, `began` and `start_sent` (56 bytes). The generated base registers `kept` with the runner and holds both static_asserts, only when the application has the member; Blink has none and compiles as before. `Decider` was trivially copyable already: `fw/decider.hpp` is unchanged | `app/parking.hpp`; `would-generate/parking.app.hpp` (`bind`); `Runner::keep` |
| (b) `started()` runs at every Boot, arms the same alarms in the same order, does not reset `kept` | The levels are made only when `began` is false (power on, or a damaged block). `began` is one more member than the plain list of R20 (a): a zero `Decider` says "Unknown since time 0", and the chip's clock at power on is not 0 in a test | `app/parking.hpp` |
| (c) The runner keeps the alarm table by order number; an alarm armed in `started()` takes the due time of the row with its number; a due alarm fires right after `started()` | `AlarmTable`: the n-th alarm armed in the start hook is row n. **One rule is added** (see Open: "R20 (c) needs one more rule"): an alarm armed again in the same step as its cancel, or from its own call when it ran once, keeps the row. The period is the application's; only the due time comes from the row | `blink/fw/alarms.hpp` |
| (d) The clock goes on | Times in `kept` and in the rows are absolute. The rig adds 100 ms to each wake (the alarm is late) and does not reset the clock. The offset itself is the hw implementation's: not here | `test/sleep_rig.hpp` |
| (e) A chip that keeps RAM restores nothing | `Runner::start` is the plain start: no block, `kept` zero. The same application source runs on both (test 8) | `Runner::start` |
| (f) At most 256 bytes in all | `RetainedBlock` is **208 bytes**: header 16 (magic, live rows, size of kept, check), 4 due times and 4 periods of 8, 128 for kept. No padding (a static_assert), so the check covers every byte: FNV-1a [assumed good enough: a real CRC may replace it] | `blink/fw/retained.hpp` |
| (g) The Link session does not survive | The rig closes the session before it sleeps (power.md: an open session holds deep sleep) and builds a new wire, a new device link and a new session at each boot, before the first alarm. The host restarts its end: about 8 lines in `SleepRig::Boot`; `host.hpp` is unchanged | `test/sleep_rig.hpp` |

The two steps of the runner: `save_retained(block)` (before the sleep) and `start_from(block, now)` (instead of `start(now)`; `restored()` says whether the block was good). A block is good when the magic, the check value and the size of `kept` agree.
No heap, no exceptions, no RTTI in the new runner files; the test rig uses `std::unique_ptr` and `std::vector`, as the other tests do.

**The simulated chip.** `SleepRig::Sleep()` has the device close its session, runs `save_retained`, and deletes the whole `Awake` object (wire, link memory, runner, application, link), so no member survives. What stays is the retained block
(a plain struct), the clock, the host and the distances the parts see (the outside world). `Wake()` moves the clock to the alarm plus 100 ms and builds everything again: link, application, parts, `start_from(block)`, a new session.
`Cycle()` is "deep sleep until the next alarm": when the next alarm is nearer than 5 s it waits awake instead (the runner's `deep_sleep_min_ms`; here a constant of the rig). A power-on is a blank block.

**What the tests show.** The 11 `Sleep` tests and 9 `Retained` tests of the list below, in the words of the brief: the measuring alarm keeps its 30 s beat over ten sleeps; a change that needs the confirm count is found when each reading is in a
different wake; nothing is reported over 25 wakes without a change; the heartbeat fires 900 s after the last report across sleeps, once; the report number goes on and the start report is not sent again; ten failed readings in ten wakes make a level
Unknown once; a damaged block (any bit of any of its 208 bytes) is a clean start (Unknown, start report again as number 1); the same scenario without any sleep gives the same reports.

**What they do not show.**
- A real chip: no `esp_deep_sleep_start`, no RTC memory (the block is a struct in the test), no `tpp_hw_retained`, no wake by pin, no crash record or fault counters in the block, nothing measured on a board.
- A real clock: the rig adds a fixed 100 ms to each wake and the clock never goes back. The hw implementation's clock offset, a clock that restarts at 0 by mistake, and the time of a real boot are not tried.
- **A session that is not there.** The rig opens the session before the first alarm of a wake, as if the gateway were always connected: this is the "beacon on every wake" case of power.md. A real wake runs the measuring alarm at once and the session opens later. The application
  sends only on an open session and keeps nothing for a report that could not go. In a scratch copy of the rig that ran the alarms while the link was still opening, the change of the third wake was never sent: the number was used (`kept.sequence` 2), the host heard the start report only [measured: scratch copy, 6 wakes, 1 report]. So a change found at a wake before the session is open
  is lost until the heartbeat. R20 (g) and power.md ("a wake that sees a change opens a session") do not say who holds it meanwhile. Not solved here; see Open: "A report that cannot go is lost". Counting the lost reports at the application's edge was not needed, because the rig can build the new session.
- Settings. They are in RAM in this sketch and start at their defaults at every boot, so a `setting_write` is lost at the next wake. In the design they live in the store (flash) and a wake must not read flash [checked: power.md, decision 4]: so they must be in the retained block or read at each wake. Not decided; see Open: "The settings are not in `kept`".
- A write to the block that is cut by a power loss (only flipped bits are tried: the check value would see a torn write as a damaged block), a block of an older firmware with a `Kept` of the same size but another meaning (the magic is the layout number; changing `Kept` is not seen unless its size changes), and a second restart before the first wake finishes.
- Power use, and whether 5 s (the rig) or 27 s (power.md, S3 on ESP-IDF [estimate]) is where deep sleep pays: the tests do not measure it.

## Counts
| What | Lines | How counted |
| --- | --- | --- |
| **The owner's code**, `app/parking.hpp` (the only file in `app/`) | **92 code lines, 129 in all** (was 90 and 124; the deep sleep added `struct Kept`, the guard in `started()` and four renamed members) | code lines: `cat app/*.hpp \| grep -cvE '^[[:space:]]*(//.*)?$'` (no blank line, no comment line); all lines: `cat app/*.hpp \| wc -l` [measured] |
| The failure rule in the owner's file | 1 code line (the named constant `kFailLimit = 10`), 2 lines in all; the limit is the fourth member of `Thresholds` on a line that was there | the rest of the rule is in `fw/decider.hpp` (+15 lines: 77 to 92) |
| `would-generate/` (5 files), `fw/` (2), `sim/` (1) | 299 (was 291: the registration of "kept" and its two static_asserts), 165, 73 | `cat DIR/* \| wc -l` |
| `test/` (15 files) | 1440 (was 798 in 8 files; the 7 new files are 642 lines) | the same |
| Build and yaml (`CMakeLists.txt`, `generate.sh`, `link.yaml`, `link.host.yaml`) | 162 | the same |
| All hand-written files but this README and `link.lock` | 2268 lines, 1808 of them code | `find . -type f ! -path './gen/*' ! -name README.md ! -name link.lock \| xargs cat \| wc -l`, and the same piped to the code-line `grep` above (a `#` line of CMake counts as code there); counted again this round, the earlier 1124 was not reproduced [measured] |
| **Runner side**, `design/blink/fw/` (the runner, split in 4 files) | `runner.hpp` 167 (was 194), `alarms.hpp` 107, `retained.hpp` 48, `hook.hpp` 44 (the old `Hook` and `Record`, moved), `app.hpp` 42, `parts.hpp` 58, `distance.hpp` 25: 491 lines (was 319) | `cat fw/* \| wc -l` in that folder [measured] |
| `gen/` (54 files, real tool output) | 3447 | `find gen -type f \| xargs cat \| wc -l` |
The longest hand-written files are `test/retained_test.cpp` (168), `blink/fw/runner.hpp` (167) and `test/sleep_rig.hpp` (156); none is over 200 [measured: `wc -l`].

## Files and their future home
| File | What it is | Future home |
| --- | --- | --- |
| app/parking.hpp | The owner's application | examples/parking/app/parking.hpp (a project's own file) |
| would-generate/parking.app.hpp | Base of the owner's class: parts, limits, the binding of GetBay, ExecuteCommand and ReportBay | generated into the project's gen/ |
| would-generate/commands.hpp | ExecuteCommand glue: setting_read, setting_write, every other member answers `unknown` | generated into the project's gen/ |
| would-generate/settings.hpp | The table of the settings: number, range from the proto, default from the block `settings:` of firmware.yaml | generated into the project's gen/ |
| would-generate/codecs.hpp, types.hpp | The codecs (Link's nanopb adapter, one line each) and the proto names for nanopb's C structs | generated into the project's gen/ |
| fw/decider.hpp | Two distances, a count of equal readings and a limit of failures decide a level | runtime-cpp/firmware/include/tpp/firmware/decider.hpp |
| fw/settings.hpp | One setting by field number: range check, new set, ask the application | runtime-cpp/firmware/include/tpp/firmware/settings.hpp |
| gen/nanopb/tpp/, gen/nanopb/google/ and the `.options` of tpp/firmware/v1 | The C structs of the standard protos: the same for every project [assumed for the `.options`] | runtime-cpp/firmware/gen/ (committed, compared byte for byte in CI) |
| gen/ (the rest: Link's headers of both roles, the table, nanopb of parking/v1) | Output of protoc-gen-link and of nanopb; never edited | generated into the project's gen/ (goldens in examples/parking/) |
| link.yaml, link.lock | Copies of the two files of examples/parking/proto (compared by generate.sh; the lock only read) | examples/parking/proto/ (the originals stay; the copies are thrown away) |
| test/reports_test.cpp, decide_test.cpp, settings_test.cpp, fault_test.cpp (the `Parking` tests) | The application tests | examples/parking/test/ |
| test/fault_test.cpp (the three `Decider` tests) | The decider alone | runtime-cpp/firmware/tests/ |
| test/rig.hpp, host.hpp, helpers.hpp | The wire, the clock and the host; shared helpers | examples/parking/test/ (rewritten for the real test framework) |
| test/sleep_rig.hpp, sleep_helpers.hpp | The simulated chip with a deep sleep that ends in a restart (`SleepRig`: builds and deletes the application, the runner and the device's end of the wire; keeps the block, the clock, the host and the distances); the settled chip and the numbering check | examples/parking/test/ (they name the `App` and the `Host`); a general chip simulator with a deep sleep would go to runtime-cpp/firmware/sim/ when that exists |
| test/sleep_beat_test.cpp, sleep_state_test.cpp, sleep_block_test.cpp, sleep_same_test.cpp (the 11 `Sleep` tests) | The application across deep sleeps | examples/parking/test/ |
| test/retained_test.cpp (the 9 `Retained` tests) | The runner's two steps and the block, with no Link and no application (its first test names `App::Kept` for the size) | runtime-cpp/firmware/tests/ (the first test stays in examples/parking/test/) |
| test/check.hpp, sim/distance.hpp, link.host.yaml, generate.sh, CMakeLists.txt | Test macros, the simulated part, the host's names, the tool run, the build | thrown away |
| from `design/blink`, not copied: fw/parts.hpp, distance.hpp, app.hpp; hw/tpp/hw.h | The part, the distance part interface, the base of the application, the hw header | runtime-cpp/firmware/include/tpp/ |
| from `design/blink`, not copied, changed by the deep sleep: fw/runner.hpp | The runner with `keep`, `save_retained`, `start_from`, `restored`, `next_alarm` | runtime-cpp/firmware/include/tpp/firmware/runner.hpp |
| from `design/blink`, new: fw/alarms.hpp, retained.hpp, hook.hpp | The alarm table with order numbers; the retained block and its check value; the small callable and the posted record (moved out of the runner) | runtime-cpp/firmware/include/tpp/firmware/ (next to the runner); the block is what `tpp_hw_retained` will hold |

Real tool output, never edited: gen/ (protoc-gen-link `target=cpp+nanopb`, `api=service`, `lock_mode=check`, 4-row lock; nanopb 0.4.9.3; the `.options` files are Link's). By hand: everything else.
gen/ was made again for this round, because the protos had moved since the first one (the standard protos gained `DescribeReply.device_id`; the comments of parking.proto changed).
The script ran in place, and again from a copy of this folder; `diff -r` of the copy's gen/ against gen/ shows no difference [measured].

## Tests (41, one program, a fake clock; times in ms, the device starts at 1000, measures every 30 s)
Run: 41 of 41 passed in each of four builds: debug, release, `-fsanitize=address,undefined`, plain asserts; Blink's 7 of 7 in the same four [measured: the program, exit 0]. The first 21 are the first two rounds' tests, unchanged.
| Test | File | What it shows |
| --- | --- | --- |
| ChangeIsReportedOnce | reports_test | The report comes at the third equal reading (at 181000), not at the second; the same state is not reported again in 24 more readings |
| NothingIsReportedWithoutAChange | reports_test | 25 readings that move inside one state: the parts are read every time, the host hears nothing |
| HeartbeatFires | reports_test | Exactly 900 s after the last report, and again 900 s later; the age of the state is right |
| HeartbeatCountsFromTheLastReport | reports_test | A change moves the heartbeat |
| StartReportGoesOutOnceWhenTheLinkOpens | reports_test | Number 1, START, both levels Unknown; not repeated |
| StartReportIsNotSentAgainWhenTheLinkReopens | reports_test | The host closes the session and opens a new one on the same wire: the device's link_up runs again, no second START goes out, the next change is number 3 |
| NewIntervalTakesEffect | settings_test | After `setting_write` 1 = 5 the part is read 5 s apart (30 s before) |
| SettingOutOfRangeIsRefusedAndNothingChanges | settings_test | Every field, below and above, and -5: OUT_OF_RANGE; value, alarm and heartbeat unchanged; the defaults are 30, 900, 600, 900, 3 |
| SettingThatBreaksTheOrderIsRefused | settings_test | In range but free_above not above occupied_below: FAILED_PRECONDITION; also NOT_FOUND and a wrong member |
| OtherMembersOfTheStandardServiceAnswerUnknown | settings_test | Eight members and an empty request: `unknown`, UNIMPLEMENTED |
| FailedReadingDoesNotFlipTheState | decide_test | A part that fails from the start stays Unknown with no report (20 failures); failures between readings neither flip nor break a run |
| ReadingBetweenTheTwoDistancesDoesNotFlipIt | decide_test | 700 mm keeps Free, 800 mm keeps Occupied, and a 700 breaks a run |
| ConfirmCountHoldsASingleOutlierBack | decide_test | One and two outliers change nothing; with `confirm_count` 1 one reading flips, and one brings it back |
| GetBayAnswersTheSameState | decide_test | Same states, distances and name as the report; the age grows with the clock; another name is InvalidArgument |
| NineFailuresChangeNothing | fault_test | A part that fails for good: after nine failures the level is still Free with its last distance, nothing reported |
| TenthFailureReportsUnknownOnce | fault_test | The tenth reports Unknown as a change (number 3, age 0, last distance kept, other level Free); the eleventh and 29 more report nothing; the heartbeat says Unknown |
| GoodReadingEndsTheRunOfFailures | fault_test | Nine failures, a good reading, nine failures: not ten, no change |
| RecoveryNeedsTheConfirmCountAgain | fault_test | From Unknown two good readings are not enough, even when they say Free again; the third reports Free |
| Decider.FailureLimitCountsInARowAndReportsOnce | fault_test | The decider alone: only the reading that reaches the limit is a change; a level never decided has none |
| Decider.FailureLimitDropsTheRunOfEqualReadings | fault_test | Two readings toward Occupied, then the failures: the level needs three again |
| Decider.FailureLimitZeroMeansNever | fault_test | A limit of 0: 100000 failures change nothing |
| Sleep.MeasuringAlarmKeepsItsBeatOverTenSleeps | sleep_beat_test | Ten deep sleeps: each is planned for 1000 + k x 30000 exactly (no drift although each wake is 100 ms late), the clock at the first line of each boot is 100 ms later, each wake reads each part once, the runner says "restored", 11 boots, no waiting awake |
| Sleep.NothingIsReportedOverManyWakesWithoutAChange | sleep_beat_test | 25 more wakes with distances that move inside one state and between the thresholds: 28 reads of each part, 29 boots, 29 sessions, 2 reports (start, change), numbers 1 and 2 |
| Sleep.HeartbeatFiresAcrossSleepsOnce | sleep_beat_test | Armed in one life, fired in a later one, 900 s after the last report (state age 899 or 900 s); not again in the next 27 sleeps; the next one 900 s after that; numbers without a gap |
| Sleep.ChangeIsFoundWhenEachReadingIsInAnotherWake | sleep_state_test | Three readings of 300 mm in three wakes: nothing after two (the level is still Free), the change after the third, state age 0 |
| Sleep.ADifferentReadingInAnotherWakeBreaksTheRun | sleep_state_test | Two readings, a far one, two more: nothing; the third of the new run reports |
| Sleep.ReportNumberGoesOnAndTheStartReportIsNotSentAgain | sleep_state_test | Start report is number 1 (Unknown, no distance); after six more wakes the numbers are 2 and 3; seven sessions, one start report; `kept.sequence` is 3 |
| Sleep.TenFailedReadingsInTenWakesMakeTheLevelUnknownOnce | sleep_state_test | Nine failures in nine wakes: nothing; the tenth reports Unknown (number 3, last distance 1500, other level Free); 15 wakes more: nothing |
| Sleep.AGoodReadingInAnotherWakeEndsTheRunOfFailures | sleep_state_test | Nine failures, a good reading, nine failures: not ten, nothing reported |
| Sleep.DamagedBlockIsACleanStart | sleep_block_test | One bit changed in each of the 208 bytes of the block, one run for each byte: never restored, a second start report as number 1, the measuring alarm counts 30 s from the boot; the control with no damage restores and sends no second start report |
| Sleep.DamagedBlockAfterSettlingForgetsTheLevels | sleep_block_test | A settled chip, one bit of `kept` changed: both levels Unknown with age 0, start report as number 1, then Free again as number 2 after three wakes |
| Sleep.TheSameScenarioWithoutSleepGivesTheSameReports | sleep_same_test | One scenario (change, outlier distance, failing part, recovery, two heartbeats; 8 reports, 3.3 million ms) on a chip that restarts at every alarm (108 boots) and on the chip of the other tests that never sleeps (1 session): the same reports in the same order with the same reason, number, states and distances; the state age may differ by one second |
| Retained.BlockIsPlainAndSmall | retained_test | 208 bytes of 256; `Kept` of the parking sensor is 56 of the 128 |
| Retained.EveryByteOfTheBlockIsChecked | retained_test | A block nothing wrote is invalid; one bit changed in any byte of the written block is invalid |
| Retained.AlarmsTakeTheDueTimesOfTheirOrderNumbers | retained_test | The restored alarm has the saved due time, not one counted from the start; "kept" is back; an alarm that was due runs at the first round; the once alarm keeps its saved time |
| Retained.AnAlarmArmedAgainInTheSameStepKeepsItsPlace | retained_test | Cancel and arm in one step: the new due time is in the same row |
| Retained.AnAlarmThatRanOnceAndArmsItselfAgainKeepsItsPlace | retained_test | A once alarm that has run has an empty row; one that arms itself again from its own call has the new due time in its row |
| Retained.AnAlarmArmedOnItsOwnLaterIsNotKept | retained_test | An alarm armed after the start hook, with no alarm just cancelled, has no row |
| Retained.KeptOfAnotherSizeIsACleanStart | retained_test | A block with another size of "kept" is not restored: kept zero, alarms from this start |
| Retained.KeepRefusesABadSize | retained_test | 0, 129 and no place are refused; 128 is accepted |
| Retained.PowerOnMakesKeptZero | retained_test | A start with no block zeroes "kept" |

Can they fail? In the first round, seventeen deliberate breaks of the code were tried in a copy outside this folder, one build and one run for each; sixteen made a test fail, and the
seventeenth (the start report sent again at every `link_up`) did not, because the link never reopened. In this round ten more breaks were tried the same way [measured]: the start
report sent again at every `link_up`, limit 0, 1 and 11, the run of failures not ended by a good reading, the run of equal readings kept at the limit, a level that was never decided
reported as changed, the time of the state not set, every failure after the limit reported, and the old interval of 2 s. Each made at least one test fail (the start break now fails
`StartReportIsNotSentAgainWhenTheLinkReopens`). One more, dropping the guard that stops the failure counter at the limit, changes nothing anybody can see: it is the same program.
The first round's other sixteen were not tried again.
**The deep sleep** was tried the same way: ten breaks in copies outside this folder (the sources of `design/blink` and `design/parking` copied, one change each, one clean build and one run each, debug) [measured]. Each made at least one test fail:
| Break | Tests that failed |
| --- | --- |
| A restored alarm ignores the saved due time (`alarms.hpp`) | 11, among them `MeasuringAlarmKeepsItsBeatOverTenSleeps`, `HeartbeatFiresAcrossSleepsOnce`, `Retained.AlarmsTakeTheDueTimesOfTheirOrderNumbers` |
| A restored one-shot alarm takes its due time but a repeating one starts again from the wake | 11, among them `MeasuringAlarmKeepsItsBeatOverTenSleeps` and the same scenario |
| `save_retained` does not copy `kept` | 11, among them `ChangeIsFoundWhenEachReadingIsInAnotherWake`, `TenFailedReadingsInTenWakesMakeTheLevelUnknownOnce` and `Retained.AlarmsTake...` |
| `started()` makes both levels at every boot (the `began` guard gone) | 10, among them `ChangeIsFoundWhenEachReadingIsInAnotherWake`, `NothingIsReportedOverManyWakesWithoutAChange` |
| The start report goes out at every `link_up` | 11, among them `ReportNumberGoesOnAndTheStartReportIsNotSentAgain` and the old `Parking.StartReportIsNotSentAgainWhenTheLinkReopens` |
| The report number is zero at every boot | 6, among them `ReportNumberGoesOnAndTheStartReportIsNotSentAgain`, `TenFailedReadingsInTenWakesMakeTheLevelUnknownOnce` |
| A block is good without its check value being right | 3: `DamagedBlockIsACleanStart`, `DamagedBlockAfterSettlingForgetsTheLevels`, `Retained.EveryByteOfTheBlockIsChecked` |
| The check value leaves out the last byte | 2: `DamagedBlockIsACleanStart` (the last byte of the block) and `Retained.EveryByteOfTheBlockIsChecked` |
| The size of `kept` is not compared at a start from a block | 1: `Retained.KeptOfAnotherSizeIsACleanStart` |
| An alarm armed again after a cancel does not keep its row (the rule added to R20 c) | 4: `HeartbeatFiresAcrossSleepsOnce` (the heartbeat is re-armed by every report and was lost), `TheSameScenarioWithoutSleepGivesTheSameReports`, and two `Retained` tests |
An eleventh try is not a break but a question: the rig's session opened late, see "What they do not show". The sanitizer build of Blink and of this sketch found nothing.

## Not checked
- A real distance chip, a real sensor part, `hw` for it: the part is the simulated one, named in one line of `would-generate/parking.app.hpp`.
- A real clock and the real wait: the tests call `run_due(now)` with their own time. `Runner::run()` and `post` are the blink sketch's and are not used here.
- Any transport but Link's memory wire (no Bluetooth, no serial). **The link that closes and opens again** is tried only as far as the memory wire allows: the host ends the session with
  a CLOSE and starts a new handshake on the same wire (`Host::end_session`, `Host::begin_session` and `Rig::Reopen`: about 17 lines with their comments, in the host and the rig). The wire is never closed, because closing an end of the memory
  wire is for good (`tpp_host_pair_close`). So a loss of the transport, a loss by silence, and a session that the device closes are not tried.
- The start report that cannot go at the first `link_up` (the link has no room): the code keeps `start_sent_` false and sends it at the next one. No test makes the link refuse it.
- The generator, `firmware.yaml` read by anything (the defaults of `would-generate/settings.hpp` are copied by hand from the block `settings:` it would have), the store (the settings are in RAM
  and start at their defaults, also after a deep sleep), battery, the real deep sleep (see "Deep sleep" for what the simulated one does not show), the beacon, the other standard commands and the standard events (`PublishEvent`, `StartedEvent`, `FaultEvent`), sizes in bytes,
  timing on a board, power use. Whether 30 s and 10 failures suit a real sensor is not known: they are the defaults of the design.

## Open
- **The failure limit is a constant, not a setting.** `kFailLimit = 10` is in the owner's file. Ten failures at 30 s are 5 minutes; at a measure interval of 1 h they are 10 hours. A limit in time, or a setting, is not decided here.
- **Unknown after a fault keeps the last distance.** The report of an Unknown level carries the last good distance, and the proto says 0 means none measured yet. Whether a faulty level should send 0 is not decided.
- **Unknown from the start is not a change.** A level that never had a state and whose part fails has nothing to report; the host hears only the start report, and the heartbeat says Unknown.
- **The start report says Unknown.** The first measuring is one interval (30 s) after the start, so the start report has no distance and both levels Unknown; the first change report follows after `confirm_count` readings (90 s).
- **R20 (c) needs one more rule.** As worded, an alarm keeps its row only if it was armed in `started()`. But the parking sensor arms its heartbeat again at every report, and the measuring alarm again at every setting: after the first re-arm the alarm would have no row and a sleep would lose it (the last break of the table). The runner now gives a re-armed alarm the row of the one it replaced, when it is armed in the same step (a cancel, or the call of an alarm that ran once). R20 should say so. An alarm cancelled and not armed again in the step loses its row.
- **A report that cannot go is lost.** At a wake the measuring alarm runs before a session can be open, and `ReportBay` is best effort: the number is used and nothing is kept. The application would need a pending report in `kept` (sent at `link_up`) or the runner a rule to open the session before the alarms. Not decided here: it needs the owner's choice between a beacon on every wake and one only on a change (R5).
- **The settings are not in `kept`.** A written setting is lost at the next wake in this sketch (the store is not simulated). Open: in the block (power.md says so, and it adds 20 bytes to `kept` or a field to the block) or read from flash at every wake (power.md says a wake must not).
- **`kept` needs a "made" flag.** R20 says `kept` is all zero at power on and `started()` does not reset it; a level that begins Unknown "since the start" needs the time of the start, so `began` was added. A zero `since` could mean "since power on" on a real chip (the clock starts at 0 there), which would need no flag; the tests' clock starts at 1000.
- **The block does not add up with R20 (f).** 208 bytes now: 128 for `kept` (the maximum, always there), 64 for four alarm rows, 16 of header. With the clock offset (8 bytes [estimate]) and the crash record (32 bytes [estimate]) that is 248 of 256; the fault counters of part 11 (about 32 [estimate]) do not fit. Either `kept` may be at most 96 bytes or the block at most 320. The parking sensor needs 56.
- **`started()` has no time.** The application takes it from `runner().now()`; `AppBase` of the blink sketch calls it with none.
- **generate.sh needs the inputs named by the variables** when the folder is not in its place in the repository (the defaults reach `http-on-kiln` and `adopt` by relative paths).
