# Parking sensor sketch (throwaway)

Proves that the application of the parking sensor can be written as designed, on the real Link C++ headers (runtime-cpp ae96e81, link 60d1346) and Link's nanopb adapter
(`link/adapters/nanopb`): a C++ device and a C++ host on Link's memory wire, two simulated distance parts, and a clock that each test moves. One bay, two levels. The
application measures on an alarm, decides each level, publishes `ReportBay` at a change, at the heartbeat and once at start, answers `GetBay`, and takes a new interval as the
general command `setting_write` of the standard service. **Ran on this computer; never on a board.** No chip, no board code, no generator.

## Commands from a clean folder
```sh
D=<this folder>                      # embedded/firmware/design/parking
RT=<runtime-cpp>                     # the real sibling is ../../../runtime-cpp from here; the sketch used the snapshot at ae96e81
NB=<embedded>/.toolchains/nanopb     # nanopb 0.4.9.3: the checkout only; nothing is downloaded or copied
W=<scratch folder>                   # plugin, nanopb wrapper and all build output: nothing is written into $D (but gen/) or $RT
# 1. gen/ again (optional: gen/ is kept). Needs protoc, a Python that has the protobuf module, and a built protoc-gen-link (or cargo, offline, with TPP_LINK_SRC).
TPP_PLUGIN=<protoc-gen-link> $D/generate.sh $W/work
# 2. configure, build, run (C++20, -Wall -Wextra -Wpedantic -Werror, no exceptions, no RTTI)
cmake -S $D -B $W/build -DTPP_RUNTIME_CPP=$RT -DTPP_NANOPB_DIR=$NB
cmake --build $W/build --target parking_test -j8
ctest --test-dir $W/build --output-on-failure           # or $W/build/parking_test: 13 tests
# 3. the same with -fsanitize=address,undefined on every target (Link, nanopb, the sketch)
cmake -S $D -B $W/build-asan -DTPP_RUNTIME_CPP=$RT -DTPP_NANOPB_DIR=$NB -DTPP_SANITIZE=ON
cmake --build $W/build-asan --target parking_test -j8 && $W/build-asan/parking_test
# 4. the owner's lines: code lines (no blank line, no comment line), then all lines
cat $D/app/*.hpp | grep -cvE '^[[:space:]]*(//.*)?$'; cat $D/app/*.hpp | wc -l
```
Tests use googletest if CMake finds it, else the minigtest of the runtime (this computer: minigtest), else plain asserts (`-DTPP_FW_PLAIN=ON`).
The sketch reuses, read only, `fw/` (runner, parts, the distance part) and `hw/` of `design/blink`; `-DTPP_BLINK_DIR` names it (default `../blink`).

## The owner's code
**89 code lines, 122 lines in all** (`app/parking.hpp`, the only file in `app/`) [measured: the two commands of step 4]. It has the five hooks of the application
(`started`, `link_up`, `settings_changed`, `settings_allowed`, `GetBay`) and the measuring, the report and the filling of the bay. It includes the base that
`would-generate/` gives it and the decider of `fw/`.

## Files
| File | What it is | Future home |
| --- | --- | --- |
| app/parking.hpp | The owner's application | user's project |
| would-generate/parking.app.hpp | Base of the owner's class: parts, limits, the binding of GetBay, ExecuteCommand and ReportBay | generated into the user's project |
| would-generate/commands.hpp | ExecuteCommand glue: setting_read, setting_write, every other member answers `unknown` | generated into the user's project |
| would-generate/settings.hpp | The table of the settings: number, range, default | generated into the user's project |
| would-generate/codecs.hpp, types.hpp | The codecs (Link's nanopb adapter, one line each) and the proto names for nanopb's C structs | generated into the user's project |
| fw/decider.hpp | Two distances and a count of equal readings decide a level | runtime-cpp/firmware |
| fw/settings.hpp | One setting by field number: range check, new set, ask the application | runtime-cpp/firmware |
| sim/distance.hpp | The simulated distance part: a script of readings or failures | thrown away |
| gen/ | Output of protoc-gen-link (device and host) and of nanopb; never edited | generated into the user's project |
| link.yaml, link.lock | Copies of the two files of examples/parking/proto (compared by generate.sh; the lock only read) | user's project |
| link.host.yaml | The host side of the same table, with names of its own so both live in one program | thrown away |
| generate.sh | Repeats the tool run that makes gen/ | thrown away |
| CMakeLists.txt | The build of this sketch | thrown away |
| test/ | check.hpp, host.hpp (the host), rig.hpp (the wire and the clock), helpers.hpp, three test files | thrown away |
| from `design/blink`, not copied: fw/runner.hpp, parts.hpp, distance.hpp, app.hpp; hw/tpp/hw.h | Runner with alarms, the part, the distance part interface, the base of the application, the hw header | runtime-cpp/firmware |

Real tool output, never edited: gen/ (protoc-gen-link `target=cpp+nanopb`, `api=service`, `lock_mode=check`, 4-row lock; nanopb 0.4.9.3; the `.options` files are Link's).
By hand: everything else.

## Tests (13, one program, a fake clock; times in ms, the device starts at 1000)
Run: 13 of 13 passed in each of four builds: debug, release, `-fsanitize=address,undefined`, plain asserts [measured: ctest or the program, exit 0].
| Test | File | What it shows |
| --- | --- | --- |
| ChangeIsReportedOnce | reports_test | The report comes at the third equal reading, not at the second; the same state is not reported again in about 140 more readings |
| NothingIsReportedWithoutAChange | reports_test | 100 readings that move inside one state: the parts are read every time, the host hears nothing |
| HeartbeatFires | reports_test | Exactly 900 s after the last report, and again 900 s later; the age of the state is right |
| HeartbeatCountsFromTheLastReport | reports_test | A change moves the heartbeat |
| StartReportGoesOutOnceWhenTheLinkOpens | reports_test | Number 1, START, both levels Unknown; not repeated |
| NewIntervalTakesEffect | settings_test | After `setting_write` 1 = 5 the part is read 5 s apart (2 s before) |
| SettingOutOfRangeIsRefusedAndNothingChanges | settings_test | Every field, below and above, and -5: OUT_OF_RANGE; value, alarm and heartbeat unchanged |
| SettingThatBreaksTheOrderIsRefused | settings_test | In range but free_above not above occupied_below: FAILED_PRECONDITION; also NOT_FOUND and a wrong member |
| OtherMembersOfTheStandardServiceAnswerUnknown | settings_test | Eight members and an empty request: `unknown`, UNIMPLEMENTED |
| FailedReadingDoesNotFlipTheState | decide_test | A part that fails from the start stays Unknown; failures between readings neither flip nor break a run |
| ReadingBetweenTheTwoDistancesDoesNotFlipIt | decide_test | 700 mm keeps Free, 800 mm keeps Occupied, and a 700 breaks a run |
| ConfirmCountHoldsASingleOutlierBack | decide_test | One and two outliers change nothing; with `confirm_count` 1 one reading flips, and one brings it back |
| GetBayAnswersTheSameState | decide_test | Same states, distances and name as the report; the age grows with the clock; another name is InvalidArgument |

Can they fail? Seventeen deliberate breaks of the code (confirm ignored, a failure ends a run, no band between the distances, a failure flips, `settings_changed` empty,
the old alarm kept, heartbeat not restarted, no heartbeat, report at every reading, no range check, the order not checked, GetBay says Unknown, the distance not filled,
no name check, no start report, unknown answered as read, the start report sent again at every `link_up`) were tried in a copy outside this folder, one build and one run
for each [measured]. Sixteen made at least one test fail. The last one did not: the link never reopens in these tests, so `link_up` runs once.

## What is not shown
- A real distance chip, a real sensor part, `hw` for it: the part is the simulated one, named in one line of `would-generate/parking.app.hpp`.
- A real clock and the real wait: the tests call `run_due(now)` with their own time. `Runner::run()` and `post` are the blink sketch's and are not used here.
- Any transport but Link's memory wire (no Bluetooth, no serial); the link is never lost, so the start report after a lost link and a reopened one is not tried.
- The generator, `firmware.yaml` read by anything, the store (the settings are in RAM and start at their defaults), battery, deep sleep, the beacon, the other standard commands
  and the standard events (`PublishEvent`, `StartedEvent`, `FaultEvent`), sizes in bytes, timing on a board, power use.
- A part that fails for good: its level keeps its last state and nothing says that it is faulty.

## Open
- **Defaults in prose.** The defaults of the settings are written only in the comments of `parking.proto`; `would-generate/settings.hpp` repeats them by hand. A generator needs a machine-readable default (a field option or a line of `firmware.yaml`).
- **Unknown after a fault.** `BayLevel.State` says UNKNOWN is for a sensor "faulty"; the brief says a failed reading never flips a state, so UNKNOWN is only the state before the first decision. A fault rule (how many failures in a row) is a decision that is not taken here.
- **The start report says Unknown.** The first measuring is one interval after the start, so the start report has no distance and both levels Unknown; the first change report follows after `confirm_count` readings.
- **`started()` has no time.** The application takes it from `runner().now()`; `AppBase` of the blink sketch calls it with none.
- **generate.sh was fixed.** The first version gave nanopb `--nanopb_opt=-I...` next to `--nanopb_out=-x ...`; the `-x` was lost and every `*.pb.h` included `buf/validate/validate.pb.h`, which nanopb never wrote, so nothing compiled. All its parameters are now in `--nanopb_out`; gen/ was written again and differs only in those include lines.
