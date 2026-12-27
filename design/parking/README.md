# Parking sensor sketch (throwaway)

Proves that the application of the parking sensor can be written as designed, on the real Link C++ headers (runtime-cpp ae96e81, link 60d1346) and Link's nanopb adapter
(`link/adapters/nanopb`): a C++ device and a C++ host on Link's memory wire, two simulated distance parts, and a clock that each test moves. One bay, two levels. The
application measures on an alarm, decides each level, publishes `ReportBay` at a change, at the heartbeat and once at start, answers `GetBay`, and takes a new interval as the
general command `setting_write` of the standard service. A part that fails ten times in a row makes its level Unknown, and that is reported once.
It also shows that this application can live through a **deep sleep that ends in a restart** (R20) and that **no report is lost when no session is open at a wake** (R21): the application keeps the report it owes in one plain
struct, the runner starts the transport only when the application asks, and a simulated chip really destroys the application and the runner at every sleep and builds them again. The host plays the gateway: it connects after the ask.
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
The sketch reuses, read only, `fw/` (runner, alarms, retained block, link wish, parts, the distance part) and `hw/` of `design/blink`; `-DTPP_BLINK_DIR` names it (default `../blink`).
Blink's own build is in its README (`design/blink`); its seven tests are unchanged. Blink's CMake has no sanitizer switch: the sanitizer build of Blink passes the flags in `CMAKE_C_FLAGS`, `CMAKE_CXX_FLAGS` and `CMAKE_EXE_LINKER_FLAGS`.

## Deep sleep
On the first chip (ESP32-S3) a deep sleep ends in a restart: the application object is built again, so every member and every alarm is lost [checked: docs/design/power.md, "Deep sleep ends in Boot"]. R20 keeps the state; **R21 closes the next hole**: at a real wake the measuring alarm runs before any session is open, so a report made then was lost (the first scratch try: 6 wakes, 1 report reached the host [measured: scratch copy, round 2]).
R20 (a to g, and h, the settings copy) and what the code does:
| R20 | What the code does | Where |
| --- | --- | --- |
| (a) `struct Kept`, member `kept`, at most 128 bytes, trivially copyable, zero at power on and after a block that fails its check | The two deciders, the report number, `began` and `owed` (56 bytes). The generated base registers `kept` with the runner and holds both static_asserts, only when the application has the member; Blink has none and compiles as before | `app/parking.hpp`; `would-generate/parking.app.hpp` (`bind`); `Runner::keep` |
| (b) `started()` runs at every Boot, arms the same alarms in the same order, does not reset `kept` | The levels are made only when `began` is false (power on, or a damaged block): a zero `Decider` says "Unknown since time 0", and a test's clock does not start at 0 | `app/parking.hpp` |
| (c) The runner keeps the alarm table by order number; an alarm armed in `started()` takes the due time of its row; a due alarm fires right after `started()` | `AlarmTable`: the n-th alarm armed in the start hook is row n. **A rule is added** (Open: "R20 (c) needs a rule"): an alarm armed again in the same step as its cancel, or from its own call when it ran once, keeps the row | `blink/fw/alarms.hpp` |
| (d), (e) The clock goes on; a chip that keeps RAM restores nothing | Times in `kept` and in the rows are absolute; the rig adds 100 ms to each wake; the offset is the hw implementation's: not here. `Runner::start` is the plain start, and the same source runs on both (test `TheSameScenarioWithoutSleepGivesTheSameReports`) | `test/sleep_rig.hpp`; `Runner::start` |
| (f) The block is at most 512 bytes (replaced) | `RetainedBlock` is **240 bytes**: header 16 (magic, live rows, check, two sizes), 4 due times and 4 periods of 8, 128 for `kept`, 32 for the settings. No padding (a static_assert), so the check covers every byte: FNV-1a [assumed good enough]. The magic is layout 2 | `blink/fw/retained.hpp` |
| (g) The Link session does not survive | The rig builds a new wire, device link and host link at each boot. The session opens only when the application asks (R21) | `test/sleep_rig.hpp` |
| (h) A copy of the decoded settings in the block | `Runner::keep_settings`: the base saves `settings` (20 bytes) with the block and puts it back before `started()`; a block with another size is a clean start. **The store (flash) is not in the sketch**: at power on and after a damaged block the settings are the defaults of the constructor, where the design reads the store (test `DamagedBlockGivesTheDefaultsHere...`) | `runner.hpp`; `parking.app.hpp` |

| R21 | What the code does | Where |
| --- | --- | --- |
| (a) At a wake the transports are not started | `Runner::link_on_demand(true)`, said by the chip (the rig); the default is a transport that always runs, where `want_link()` returns at once and nothing else differs (R21 e; `Rig` is such a chip). `run_due` pumps the Connection only while a session is wanted. A wake that asks for nothing sends no unit: `packets_out` of its link is 0 (test `RadioStaysOff...`) | `blink/fw/linkwant.hpp`, `runner.hpp` |
| (b) `want_link()`, keep awake, `link_up()` | `want_link()` sets `link_wanted()` (the flag the rig reads as "radio on") and the time. `awake_until()` is the time before which the chip must not sleep deep: the ask plus `kWaitMs` 5 s, or, once a session is open, the last traffic plus `kQuietMs`. When the wait ends with no session, the runner stops pumping and the chip sleeps; the debt stays in `kept`. `link_up()` is Link's Open event, as before | same |
| (c) The application keeps what it owes | `Kept::owed` (one reason; none is 0) replaces `start_sent`. Start, change and heartbeat all: `owe()`, then `send_owed()` (sends at once, else `want_link()`); `link_up()`, `started()` and each measure call `send_owed()` again. `report()` takes the number, and restarts the heartbeat, only when `ReportBay` returned Ok | `app/parking.hpp` |
| (d) The quiet window | `kQuietMs` 300 ms [assumed] after the last traffic, then the runner closes the session (the CLOSE goes out). Traffic is a report sent or a request served (`Runner::traffic()`, called in `ReportBay`, `GetBay` and `ExecuteCommand` of the base): so a `setting_write` the host sends in the window is served in the same session, and its own answer keeps the session 300 ms more | `would-generate/parking.app.hpp` |

**Which reason wins.** Start over change over heartbeat (`owe()`, with the small `rank()`: start 3, change 2, heartbeat 1). The report carries both levels as they are when it goes, so one report pays every debt; a change owed while a heartbeat is owed is reported as a change, a heartbeat owed while a change is owed adds nothing. A heartbeat is armed again when it fires (to keep its row) and when a report is sent.
**The simulated chip.** `Sleep()` saves the block and deletes the whole `Awake` object (wire, link memory, runner, application, link). What stays is the block, the clock, the host and the distances. `Wake()` moves the clock to the alarm plus 100 ms and builds everything again; the alarms that are due run at once, with no
session. `Settle()` keeps the chip awake while `awake_until()` says so. `Cycle()` is "settle, then deep sleep until the next alarm"; a next alarm nearer than 5 s is waited for awake. **The gateway** (`test/gateway.hpp`, 55 lines) connects 100 ms after the device asked, never when `present` is false, and sends one `ready` command in the first session. A second session in the same wake needs `up()` on the device's link too (a memory wire starts a link once): the rig does it where a real transport would say "up".
**What the tests show.** The 14 `Sleep`, 7 `Link` and 11 `Retained` tests: the R20 ones of round 2, adapted to a session that opens late (the sessions of the 28-wake test: 29 became 2), and 12 new ones for R21 and R20 h. A change found at a wake is reported when the session opens, once, with no gap. 25 wakes with no change ask for nothing (`wants`, `link_ms` and `packets_out` unchanged) until the heartbeat asks once. With no gateway the wait ends at 5000 ms and the debt stays; it goes out once, as number 1, at the next chance. Two debts are one report. A setting_write that the host has ready is served in the session of a report and holds over the next sleeps (the block has the copy; the next wake is 10 s later, then 10 s apart). The same scenario on a chip with a standing session gives the same 8 reports.

**What they do not show.**
- A real chip: no `esp_deep_sleep_start`, no RTC memory (the block is a struct in the test), no `tpp_hw_retained`, no wake by pin, no crash record or fault counters in the block, nothing measured on a board.
- The real transport: a connection takes the gateway 100 ms here [assumed], the handshake about 400 ms, so a report is heard about 500 ms after the ask and the radio is on 800 ms for each report [measured: `link_ms` of the rig]; a Bluetooth connect and its advertising interval are not simulated. 5 s for the wait and 300 ms for the quiet time are values of this sketch [assumed]. A transport that loses the link by itself, and a gateway that connects late (after the wait) while the device sleeps, are not tried. A real clock: the rig adds a fixed 100 ms to each wake and the clock never goes back. The hw implementation's clock offset, a clock that restarts at 0 by mistake, and the time of a real boot are not tried.
- Settings in the store: see R20 (h). A `setting_write` that comes later than `kQuietMs` after the last traffic finds no session and waits for the next one.
- A write to the block that is cut by a power loss (only flipped bits are tried: the check value would see a torn write as a damaged block), a block of an older firmware with a `Kept` of the same size but another meaning (the magic is the layout number; changing `Kept` is not seen unless its size changes), and a second restart before the first wake finishes.
- Power use, and whether 5 s (the rig) or 27 s (power.md, S3 on ESP-IDF [estimate]) is where deep sleep pays: the tests do not measure it.

## Counts
| What | Lines | How counted |
| --- | --- | --- |
| **The owner's code**, `app/parking.hpp` (the only file in `app/`) | **127 code lines, 169 in all** (was 101 and 141: no comma operator is left, every `if` and `else` has braces, each statement is on its own line, and `owe()` ranks the reasons with a small `switch` in `rank()` and no table by enum number [measured]) | code lines: `cat app/*.hpp \| grep -cvE '^[[:space:]]*(//.*)?$'` (no blank line, no comment line); all lines: `cat app/*.hpp \| wc -l` [measured] |
| The failure rule in the owner's file | 1 code line (the named constant `kFailLimit = 10`), 2 lines in all; the limit is the fourth member of `Thresholds` on a line that was there | the rest of the rule is in `fw/decider.hpp` (+15 lines: 77 to 92) |
| `would-generate/` (5 files), `fw/` (2), `sim/` (1); `test/` (19 files) | 309 (was 299), 165, 73; 1838 (was 1440 in 15 files; the 4 new files are 353 lines: `gateway.hpp` 55, `sleep_link_test.cpp` 125, `sleep_setting_test.cpp` 85, `runner_link_test.cpp` 88) | `cat DIR/* \| wc -l` |
| All hand-written files but this README and `link.lock`, build and yaml files (162 lines) included | 2716 lines, 2180 of them code | `find . -type f ! -path './gen/*' ! -name README.md ! -name link.lock \| xargs cat \| wc -l`, and the same piped to the code-line `grep` [measured] |
| **Runner side**, `design/blink/fw/` (8 files) | `runner.hpp` 191 (was 167), `alarms.hpp` 107, `retained.hpp` 57, `linkwant.hpp` 54 (new), `hook.hpp` 44, `app.hpp` 42, `parts.hpp` 58, `distance.hpp` 25: 578 lines (was 491) | `cat fw/* \| wc -l` in that folder [measured] |
| `gen/` (54 files, real tool output) | 3447 | `find gen -type f \| xargs cat \| wc -l` |
The longest hand-written files are `blink/fw/runner.hpp` (191), `test/sleep_rig.hpp` (185) and `test/retained_test.cpp` (169), and this README (under 200); none is over 200 [measured: `wc -l`].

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
| test/rig.hpp, host.hpp, helpers.hpp | The wire, the clock and the host; shared helpers (`host.hpp` keeps the time each report was heard) | examples/parking/test/ (rewritten for the real test framework) |
| test/sleep_rig.hpp, sleep_helpers.hpp, gateway.hpp | The simulated chip with a deep sleep and a link on demand (`SleepRig`: builds and deletes the application, the runner and the device's end of the wire; keeps the block, the clock, the host and the distances; counts asks and radio time) and the host as a gateway (connects after the ask, one command ready) | examples/parking/test/; a general chip simulator with a deep sleep would go to runtime-cpp/firmware/sim/ when that exists |
| test/sleep_beat_test.cpp, sleep_state_test.cpp, sleep_block_test.cpp, sleep_same_test.cpp, sleep_setting_test.cpp (the 14 `Sleep` tests); sleep_link_test.cpp (5 of the 7 `Link` tests) | The application across deep sleeps, a setting_write across them; R21: the report owed, the radio that stays off, no gateway, two debts, a second session | examples/parking/test/ |
| test/runner_link_test.cpp (2 `Link`, 2 `Retained` tests), test/retained_test.cpp (9 `Retained` tests) | The runner's wish for a link, the settings copy, the block and its two steps, with no Link session and no application (the first test of retained_test names `App::Kept`) | runtime-cpp/firmware/tests/ (that one stays in examples/parking/test/) |
| test/check.hpp, sim/distance.hpp, link.host.yaml, generate.sh, CMakeLists.txt | Test macros, the simulated part, the host's names, the tool run, the build | thrown away |
| from `design/blink`, not copied: fw/parts.hpp, distance.hpp, app.hpp; hw/tpp/hw.h | The part, the distance part interface, the base of the application, the hw header | runtime-cpp/firmware/include/tpp/ |
| from `design/blink`, not copied, changed by R20 and R21: fw/runner.hpp | The runner with `keep`, `keep_settings`, `save_retained`, `start_from`, `restored`, `next_alarm`, `link_on_demand`, `want_link`, `traffic`, `link_wanted`, `awake_until` | runtime-cpp/firmware/include/tpp/firmware/runner.hpp |
| from `design/blink`, new: fw/alarms.hpp, retained.hpp, hook.hpp, linkwant.hpp | The alarm table with order numbers; the retained block and its check value; the small callable and the posted record; the wish for a session (wait, quiet time) | runtime-cpp/firmware/include/tpp/firmware/ (next to the runner); the block is what `tpp_hw_retained` will hold |

Real tool output, never edited: gen/ (protoc-gen-link `target=cpp+nanopb`, `api=service`, `lock_mode=check`, 4-row lock; nanopb 0.4.9.3; the `.options` files are Link's). By hand: everything else.
gen/ was made again for this round, because the protos had moved since the first one (the standard protos gained `DescribeReply.device_id`; the comments of parking.proto changed).
The script ran in place, and again from a copy of this folder; `diff -r` of the copy's gen/ against gen/ shows no difference [measured].

## Tests (53, one program, a fake clock; times in ms, the device starts at 1000, measures every 30 s)
Run: 53 of 53 passed in each of four builds: debug, release, `-fsanitize=address,undefined`, plain asserts; Blink's 7 of 7 in debug, release and sanitizers, with no change to Blink's own files [measured: the program, exit 0]. The first 21 are the first two rounds' tests, unchanged; Of the 20 `Sleep` and `Retained` tests of round 2, five were adapted (their rows say how); 12 are new.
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
| Sleep.NothingIsReportedOverManyWakesWithoutAChange | sleep_beat_test | 25 more wakes with distances that move inside one state and between the thresholds: 28 reads of each part, 29 boots, 2 sessions and 2 asks for the link (start, change), 2 reports, numbers 1 and 2 |
| Sleep.HeartbeatFiresAcrossSleepsOnce | sleep_beat_test | Armed in one life, fired in a later one, 900 s after the last report was sent (state age 899 to 901 s: the report goes out after the wake and the connect); not again in the next 27 sleeps; the next one about 900 s after that; numbers without a gap |
| Sleep.ChangeIsFoundWhenEachReadingIsInAnotherWake | sleep_state_test | Three readings of 300 mm in three wakes: nothing after two (the level is still Free), the change after the third, state age 0 |
| Sleep.ADifferentReadingInAnotherWakeBreaksTheRun | sleep_state_test | Two readings, a far one, two more: nothing; the third of the new run reports |
| Sleep.ReportNumberGoesOnAndTheStartReportIsNotSentAgain | sleep_state_test | Start report is number 1 (Unknown, no distance); after six more wakes the numbers are 2 and 3; three sessions (one for each report), one start report; nothing is owed; `kept.sequence` is 3 |
| Sleep.TenFailedReadingsInTenWakesMakeTheLevelUnknownOnce | sleep_state_test | Nine failures in nine wakes: nothing; the tenth reports Unknown (number 3, last distance 1500, other level Free); 15 wakes more: nothing |
| Sleep.AGoodReadingInAnotherWakeEndsTheRunOfFailures | sleep_state_test | Nine failures, a good reading, nine failures: not ten, nothing reported |
| Sleep.DamagedBlockIsACleanStart | sleep_block_test | One bit changed in each of the 240 bytes of the block, one run for each byte: never restored, a second start report as number 1, the measuring alarm counts 30 s from the boot; the control with no damage restores and sends no second start report |
| Sleep.DamagedBlockAfterSettlingForgetsTheLevels | sleep_block_test | A settled chip, one bit of `kept` changed: both levels Unknown with age 0, start report as number 1, then Free again as number 2 after three wakes |
| Sleep.TheSameScenarioWithoutSleepGivesTheSameReports | sleep_same_test | One scenario (change, outlier distance, failing part, recovery, two heartbeats; 8 reports, 3.3 million ms) on a chip that restarts at every alarm (108 boots, 8 asks for the link, 8 sessions) and on a chip with a standing session that never sleeps (1 session, `want_link` does nothing): the same reports in the same order with the same reason, number, states and distances; the state age may differ by one second |
| Sleep.SettingWriteIsTakenWithAReportAndHoldsAfterTheNextSleep | sleep_setting_test | The host has setting_write 1 = 10 ready; no session in two wakes, so it waits; in the third one session carries the report and the write (answered OK); the block holds 10; the next wake is one new interval after the write, then 10 s apart; every wake has 10 back |
| Sleep.RefusedSettingWriteChangesNothingAfterTheSleep, Sleep.DamagedBlockGivesTheDefaultsHereAndTheStoreWouldGiveTheWrittenValue | sleep_setting_test | 7200 is OUT_OF_RANGE: the block and the next wake keep 30. What the sketch leaves out: a bit of the copy is wrong, the block is refused, the settings are the defaults (30), where the design would read the written 10 from the store |
| Link.ChangeFoundAtAWakeIsReportedWhenTheSessionOpens | sleep_link_test | Two readings in two wakes ask for no link; the third finds the change before any session; the report is heard 100 ms or more after the wake, once, number 3, nothing owed afterwards, no repeat in 5 more wakes |
| Link.RadioStaysOffWithoutAChangeUntilTheHeartbeat | sleep_link_test | 25 wakes: `wants`, `link_ms` (radio time) and the link's `packets_out` do not move; then the heartbeat asks once, the radio is on under 1.5 s, number 3 |
| Link.NoGatewayTheWaitEndsAndTheReportIsStillOwed | sleep_link_test | No gateway: awake exactly 5000 ms, then the radio is off; start report owed, number 0 used; after a sleep it is still owed and asked for again; the gateway comes back: the start report goes once as number 1; the change follows as 2 |
| Link.TwoDebtsAreOneReportWithTheHigherReason, Link.ASecondSessionInTheSameWake | sleep_link_test | A change found and a heartbeat fallen due with no gateway: one report, reason change, number 3. A 2 s interval never sleeps deep: two reports in one wake, each in its own session on the same wire (4 sessions in all), numbers without a gap |
| Link.WantLinkDoesNothingWhereTheSessionStands, Link.WaitEndsWhenNoSessionOpens | runner_link_test | The default runner: no flag, `awake_until()` 0 (R21 e). On demand: the wait is 5000 ms from the ask, asking twice changes nothing, `run_due` comes back at its end, the wish is over, a later ask starts a new wait |
| Retained.BlockIsPlainAndSmall | retained_test | 240 bytes of 512; `Kept` of the parking sensor is 64 of the 128; its `Settings` 20 of 32 |
| Retained.EveryByteOfTheBlockIsChecked | retained_test | A block nothing wrote is invalid; one bit changed in any byte of the written block is invalid |
| Retained.AlarmsTakeTheDueTimesOfTheirOrderNumbers | retained_test | The restored alarm has the saved due time, not one counted from the start; "kept" is back; an alarm that was due runs at the first round; the once alarm keeps its saved time |
| Retained.AnAlarmArmedAgainInTheSameStepKeepsItsPlace | retained_test | Cancel and arm in one step: the new due time is in the same row |
| Retained.AnAlarmThatRanOnceAndArmsItselfAgainKeepsItsPlace | retained_test | A once alarm that has run has an empty row; one that arms itself again from its own call has the new due time in its row |
| Retained.AnAlarmArmedOnItsOwnLaterIsNotKept | retained_test | An alarm armed after the start hook, with no alarm just cancelled, has no row |
| Retained.KeptOfAnotherSizeIsACleanStart | retained_test | A block with another size of "kept" is not restored: kept zero, alarms from this start |
| Retained.KeepRefusesABadSize | retained_test | 0, 129 and no place are refused; 128 is accepted |
| Retained.PowerOnMakesKeptZero | retained_test | A start with no block zeroes "kept" |
| Retained.SettingsCopyComesBack, Retained.KeepSettingsRefusesABadSize | runner_link_test | The copy is saved with the block and back before the start hook; a block with another size of settings is a clean start and leaves them alone; 0, 33 and no place are refused, 32 is accepted |

Can they fail? Round 1 tried seventeen deliberate breaks of the code in a copy outside this folder (sixteen made a test fail; the seventeenth, the start report sent again at every `link_up`, did not, because the link never reopened); round 2 ten more on the application, all caught, the start one now by `StartReportIsNotSentAgainWhenTheLinkReopens`; the deep sleep ten more on the runner and the block (a restored alarm ignoring the saved due time, `kept` not saved, the `began` guard gone, the report number zero at every boot, the check value left out or short, the size of `kept` not compared, an alarm armed again after a cancel losing its row), all caught by 1 to 11 tests each [measured, round 2].
**R21 and R20 h** were tried the same way in this round: twelve breaks in a copy outside this folder (`design/parking` and `design/blink` copied, one change each, one build and one run each, debug) [measured]. Each made at least one test fail:
| Break | Tests that failed |
| --- | --- |
| `want_link` does nothing (`LinkWant::want` returns at once) | 19, among them `ChangeFoundAtAWakeIsReportedWhenTheSessionOpens`, `NoGatewayTheWaitEnds...`, `WaitEndsWhenNoSessionOpens` |
| The report number is taken before the send | 18, among them `NoGatewayTheWaitEnds...` (number 0 used), `ChangeFoundAtAWake...`, `Parking.StartReportGoesOutOnceWhenTheLinkOpens` |
| The debt is forgotten when the send fails | 36, among them `NoGatewayTheWaitEnds...`, `ChangeFoundAtAWake...`, `Parking.ChangeIsReportedOnce` |
| The quiet window is 0 (the session closes at once) | 3: `SettingWriteIsTakenWithAReportAndHoldsAfterTheNextSleep`, `RefusedSettingWrite...`, `DamagedBlockGivesTheDefaultsHere...` |
| The settings copy is not saved | 20, among them `SettingWriteIsTaken...` and `Retained.SettingsCopyComesBack` (the block restores zeros; the rig stops a stuck wake after 20000 steps, so a test fails and does not hang) |
| The wait for a session never ends (1 hour) | 2: `NoGatewayTheWaitEnds...`, `TwoDebtsAreOneReportWithTheHigherReason` |
| The heartbeat is not armed again in its own step (its row is lost) | 2: `HeartbeatFiresAcrossSleepsOnce`, `TheSameScenarioWithoutSleepGivesTheSameReports` (found by accident first: see Open) |
| A heartbeat outranks a change | 1: `TwoDebtsAreOneReportWithTheHigherReason` |
| The transport is pumped when nobody asked | 1: `RadioStaysOffWithoutAChangeUntilTheHeartbeat` (`packets_out`; it escaped until that line was added) |
| A block with another size of settings is restored | 1: `Retained.SettingsCopyComesBack` |
| The wait counts from time 0, not from the ask | 19, among them `NoGatewayTheWaitEnds...`, `WaitEndsWhenNoSessionOpens` |
| The runner does not close the session when it is quiet | 4: `ASecondSessionInTheSameWake`, the three setting tests |

## Not checked
- A real distance chip, a real sensor part, `hw` for it: the part is the simulated one, named in one line of `would-generate/parking.app.hpp`.
- A real clock and the real wait: the tests call `run_due(now)` with their own time. `Runner::run()` and `post` are the blink sketch's and are not used here.
- Any transport but Link's memory wire (no Bluetooth, no serial). **The link that closes and opens again** is tried only as far as the memory wire allows: the host ends the session with
  a CLOSE and starts a new handshake on the same wire (`Host::end_session`, `Host::begin_session` and `Rig::Reopen`: about 17 lines with their comments, in the host and the rig). The wire is never closed, because closing an end of the memory
  wire is for good (`tpp_host_pair_close`). The device closing its own session is tried (R21 d: the quiet window, test `ASecondSessionInTheSameWake`), and the rig then tells its link "up" again; a loss of the transport and a loss by silence are not tried.
- The generator, `firmware.yaml` read by anything (the defaults of `would-generate/settings.hpp` are copied by hand from the block `settings:` it would have), the store (the settings are in RAM
  and are restored from the retained copy; the store is not simulated), battery, the real deep sleep (see "Deep sleep" for what the simulated one does not show), the beacon, the other standard commands and the standard events (`PublishEvent`, `StartedEvent`, `FaultEvent`), sizes in bytes,
  timing on a board, power use. Whether 30 s and 10 failures suit a real sensor is not known: they are the defaults of the design.

## Open
- **The failure limit is a constant, not a setting.** `kFailLimit = 10` is in the owner's file. Ten failures at 30 s are 5 minutes; at a measure interval of 1 h they are 10 hours. A limit in time, or a setting, is not decided here.
- **Unknown after a fault keeps the last distance.** The report of an Unknown level carries the last good distance, and the proto says 0 means none measured yet. Whether a faulty level should send 0 is not decided.
- **Unknown from the start is not a change.** A level that never had a state and whose part fails has nothing to report; the host hears only the start report, and the heartbeat says Unknown.
- **The start report says Unknown.** The first measuring is one interval (30 s) after the start, so the start report has no distance and both levels Unknown; the first change report follows after `confirm_count` readings (90 s).
- **R20 (c) needs a rule, and a second case turned up in R21.** As worded, an alarm keeps its row only if it was armed in `started()`. The runner now gives a re-armed alarm the row of the one it replaced, when it is armed in the same step (a cancel, or the call of an alarm that ran once). R21 found the second case: a heartbeat that fires and cannot be sent was not armed again, so the report that was sent later armed it in another step, with no row, and a sleep lost it (the break "not armed again in its own step"). The application now arms it in the step of its own call. A rule in the runner would be safer: an alarm armed outside the start hook takes a free row when there is one (4 rows, 2 used).
- **R21 (b) has no back-off.** "The application tries again at its next report" has no report to wait for while one is owed: the sketch asks at every wake (`started()` and each measure). With no gateway that is 5 s of radio for every 30 s wake [measured: `link_ms` 5000 for each ask, test `NoGatewayTheWaitEnds...`], which a battery cannot pay. A counter in `kept` (ask at one wake in N, or only at the heartbeat) needs an owner decision; R21 should say it.
- **R21 (c): sent is not delivered.** `Send` returns Ok when the report is queued; if the session closes first the report is lost and its number used. A report that cannot go because the link has no room stays owed (no test makes the link refuse it). An acknowledged topic (`publish` with `done`) would let `owed` be cleared only at the acknowledgement. Not tried: it changes the proto and the host.
- **R21 (d) is read two ways.** "Nothing has arrived for link_quiet_ms after the application's last send": the runner counts any report sent *or* request served as traffic and closes 300 ms after the last. The host has 300 ms [assumed] to send its `setting_write`; later, it waits for the next report (at least 900 s). Over Bluetooth that window may be shorter than a connection event: a build value to measure.
- **Who says "on demand".** `link_on_demand(true)` is called by the rig. In the design the build (firmware.yaml, the chip) must say it, since a chip with a standing session must not. The device also needs the transport's own "up" for a second session in a wake (the rig calls `up()`); whether the Bluetooth driver does it was not read.
- **The settings copy has no store behind it here.** R20 (h) reads the store at power on and after a damaged block; the sketch gives the constructor's defaults (test `DamagedBlockGivesTheDefaultsHere...`). The copy is 20 bytes of a 32 byte place; a product with more settings needs a larger `kSettingsMax`.
- **`kept` needs a "made" flag.** R20 says `kept` is all zero at power on and `started()` does not reset it; a level that begins Unknown "since the start" needs the time of the start, so `began` was added. A zero `since` could mean "since power on" on a real chip (the clock starts at 0 there), which would need no flag; the tests' clock starts at 1000.
- **The block against R20 (f).** 240 bytes now: 128 for `kept` (the maximum, always there), 64 for four alarm rows, 32 for the settings, 16 of header. With the clock offset (8 [estimate]), the crash record (32 [estimate]) and the fault counters (about 32 [estimate]) that is about 312 of 512: it fits.
- **`started()` has no time.** The application takes it from `runner().now()`; `AppBase` of the blink sketch calls it with none.
- **generate.sh needs the inputs named by the variables** when the folder is not in its place in the repository (the defaults reach `http-on-kiln` and `adopt` by relative paths).
