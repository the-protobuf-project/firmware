# Parking sensor sketch (throwaway)

Proves that the application of the parking sensor can be written as designed, on the real Link C++ headers (runtime-cpp ae96e81, link 60d1346) and Link's nanopb adapter
(`link/adapters/nanopb`): a C++ device and a C++ host on Link's memory wire, two simulated distance parts, and a clock that each test moves. One bay, two levels. The
application measures on an alarm, decides each level, publishes `ReportBay` at a change, at the heartbeat and once at start, answers `GetBay`, and takes a new interval as the
general command `setting_write` of the standard service. A part that fails ten times in a row makes its level Unknown, and that is reported once.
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
The sketch reuses, read only, `fw/` (runner, parts, the distance part) and `hw/` of `design/blink`; `-DTPP_BLINK_DIR` names it (default `../blink`).

## Counts
| What | Lines | How counted |
| --- | --- | --- |
| **The owner's code**, `app/parking.hpp` (the only file in `app/`) | **90 code lines, 124 in all** (was 89 and 122) | code lines: `cat app/*.hpp \| grep -cvE '^[[:space:]]*(//.*)?$'` (no blank line, no comment line); all lines: `cat app/*.hpp \| wc -l` [measured] |
| The failure rule in the owner's file | 1 code line (the named constant `kFailLimit = 10`), 2 lines in all; the limit is the fourth member of `Thresholds` on a line that was there | the rest of the rule is in `fw/decider.hpp` (+15 lines: 77 to 92) |
| `would-generate/` (5 files), `fw/` (2), `sim/` (1) | 291, 165, 73 | `cat DIR/* \| wc -l` |
| `test/` (8 files) | 798 | the same |
| Build and yaml (`CMakeLists.txt`, `generate.sh`, `link.yaml`, `link.host.yaml`) | 162 | the same |
| All hand-written files but this README and `link.lock` | 1613 lines, 1124 of them code | the same; code lines as above |
| `gen/` (54 files, real tool output) | 3447 | `find gen -type f \| xargs cat \| wc -l` |
The longest hand-written file is `test/fault_test.cpp` with 140 lines; none is over 200 [measured: `wc -l`].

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
| test/check.hpp, sim/distance.hpp, link.host.yaml, generate.sh, CMakeLists.txt | Test macros, the simulated part, the host's names, the tool run, the build | thrown away |
| from `design/blink`, not copied: fw/runner.hpp, parts.hpp, distance.hpp, app.hpp; hw/tpp/hw.h | Runner with alarms, the part, the distance part interface, the base of the application, the hw header | runtime-cpp/firmware/include/tpp/ |

Real tool output, never edited: gen/ (protoc-gen-link `target=cpp+nanopb`, `api=service`, `lock_mode=check`, 4-row lock; nanopb 0.4.9.3; the `.options` files are Link's). By hand: everything else.
gen/ was made again for this round, because the protos had moved since the first one (the standard protos gained `DescribeReply.device_id`; the comments of parking.proto changed).
The script ran in place, and again from a copy of this folder; `diff -r` of the copy's gen/ against gen/ shows no difference [measured].

## Tests (21, one program, a fake clock; times in ms, the device starts at 1000, measures every 30 s)
Run: 21 of 21 passed in each of four builds: debug, release, `-fsanitize=address,undefined`, plain asserts [measured: the program, exit 0].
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

Can they fail? In the first round, seventeen deliberate breaks of the code were tried in a copy outside this folder, one build and one run for each; sixteen made a test fail, and the
seventeenth (the start report sent again at every `link_up`) did not, because the link never reopened. In this round ten more breaks were tried the same way [measured]: the start
report sent again at every `link_up`, limit 0, 1 and 11, the run of failures not ended by a good reading, the run of equal readings kept at the limit, a level that was never decided
reported as changed, the time of the state not set, every failure after the limit reported, and the old interval of 2 s. Each made at least one test fail (the start break now fails
`StartReportIsNotSentAgainWhenTheLinkReopens`). One more, dropping the guard that stops the failure counter at the limit, changes nothing anybody can see: it is the same program.
The first round's other sixteen were not tried again.

## Not checked
- A real distance chip, a real sensor part, `hw` for it: the part is the simulated one, named in one line of `would-generate/parking.app.hpp`.
- A real clock and the real wait: the tests call `run_due(now)` with their own time. `Runner::run()` and `post` are the blink sketch's and are not used here.
- Any transport but Link's memory wire (no Bluetooth, no serial). **The link that closes and opens again** is tried only as far as the memory wire allows: the host ends the session with
  a CLOSE and starts a new handshake on the same wire (`Host::end_session`, `Host::begin_session` and `Rig::Reopen`: about 17 lines with their comments, in the host and the rig). The wire is never closed, because closing an end of the memory
  wire is for good (`tpp_host_pair_close`). So a loss of the transport, a loss by silence, and a session that the device closes are not tried.
- The start report that cannot go at the first `link_up` (the link has no room): the code keeps `start_sent_` false and sends it at the next one. No test makes the link refuse it.
- The generator, `firmware.yaml` read by anything (the defaults of `would-generate/settings.hpp` are copied by hand from the block `settings:` it would have), the store (the settings are in RAM
  and start at their defaults), battery, deep sleep, the beacon, the other standard commands and the standard events (`PublishEvent`, `StartedEvent`, `FaultEvent`), sizes in bytes,
  timing on a board, power use. Whether 30 s and 10 failures suit a real sensor is not known: they are the defaults of the design.

## Open
- **The failure limit is a constant, not a setting.** `kFailLimit = 10` is in the owner's file. Ten failures at 30 s are 5 minutes; at a measure interval of 1 h they are 10 hours. A limit in time, or a setting, is not decided here.
- **Unknown after a fault keeps the last distance.** The report of an Unknown level carries the last good distance, and the proto says 0 means none measured yet. Whether a faulty level should send 0 is not decided.
- **Unknown from the start is not a change.** A level that never had a state and whose part fails has nothing to report; the host hears only the start report, and the heartbeat says Unknown.
- **The start report says Unknown.** The first measuring is one interval (30 s) after the start, so the start report has no distance and both levels Unknown; the first change report follows after `confirm_count` readings (90 s).
- **`started()` has no time.** The application takes it from `runner().now()`; `AppBase` of the blink sketch calls it with none.
- **generate.sh needs the inputs named by the variables** when the folder is not in its place in the repository (the defaults reach `http-on-kiln` and `adopt` by relative paths).
