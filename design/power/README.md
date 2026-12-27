# power: the battery estimate of design part 10 (power.md)

One Rust file with no dependencies reads a plain parameter file and prints the average current of each consumer, the total, and the battery life. The result is in [`docs/design/power.md`](../../docs/design/power.md). Nothing here was measured on a board: every number in a parameter file is [published] (a vendor's number) or [estimate], and says so.

| file | what |
|---|---|
| `power.rs` | the calculation, 193 lines with 7 tests |
| `s3-idf-wake.params` | parking sensor on an ESP32-S3 module, ESP-IDF, a real wake from Link (LINK-NEEDS 1), a beacon on every wake |
| `s3-idf-wake-on-change.params` | the same with a beacon only on a change and at the heartbeat (only `beacon_bursts` differs: 0): the owner's other choice |
| `s3-idf-bound50.params` | `s3-idf-wake` with the 50 ms bounded wait of development (only `bound_ms` differs) |
| `s3-idf-light.params` | a sensor that rests in light sleep and never restarts (a real wake): the other kind of sleeper, for the section "With the wake, and with the 50 ms wait" |
| `s3-idf-light-bound50.params` | the same with the 50 ms wait (`bound_ms` 50, `bound_rests` 1: the wait cuts the rest too) |
| `s3-arduino.params` | the same with the prebuilt arduino-esp32 libraries: no automatic light sleep |
| `nrf54l15.params` | the Nordic nRF54L15 on Zephyr, the chip that reaches a year if the S3 does not |
| `s3-standing-connection.params` | the rejected alternative: a standing Bluetooth connection with a long connection interval |

## Commands

Build and test with `rustc` into a folder of your own (here a temporary one). Nothing is written into the repository.

```sh
OUT=$(mktemp -d)
rustc --edition 2021 -O power.rs -o "$OUT/power"
rustc --edition 2021 --test power.rs -o "$OUT/power_test" && "$OUT/power_test"

"$OUT/power" s3-idf-wake.params
"$OUT/power" s3-idf-bound50.params
"$OUT/power" s3-arduino.params
"$OUT/power" nrf54l15.params
"$OUT/power" s3-idf-wake-on-change.params
"$OUT/power" s3-idf-light.params
"$OUT/power" s3-idf-light-bound50.params
```

Run from this folder. A `name=value` after the file replaces that parameter, so a question is one command:

```sh
"$OUT/power" s3-idf-wake.params measure_interval_s=60      # a longer interval
"$OUT/power" s3-idf-wake.params beacon_bursts=0            # no beacon, no radio start on a plain wake (= s3-idf-wake-on-change)
"$OUT/power" s3-idf-wake.params battery_mah=1500 reg_iq_ua=0.1   # battery C, a CR123A
"$OUT/power" s3-idf-wake.params module_extra_ua=3000       # what a dev board adds, as a guess
"$OUT/power" s3-idf-wake-on-change.params bound_ms=50     # the 50 ms wait with a beacon only on a change
"$OUT/power" s3-idf-light.params bound_ms=50 bound_rests=1   # the bound counted as a due time (= s3-idf-light-bound50)
```

The exit code is 0, or 2 for a missing parameter, a bad number or a missing file.

## The parameter file

One `name = value  # unit, source` on a line. A line that is empty or starts with `#` is skipped. The comment is for people; the program reads only the name and the value. A name used twice is an error. The program names a missing parameter.

| group | parameters |
|---|---|
| battery, regulator | `battery_mah`, `battery_usable`, `selfdischarge_pct_year`, `reg_eff` (under load), `reg_eff_rest` (at microamps), `reg_iq_ua` |
| sleep | `rest_ua` (chip), `module_extra_ua` (module or board), `sensor_rest_ua`, `light_rest_ua` (optional: only for the break-even line) |
| the product | `measure_interval_s`, `changes_per_day`, `heartbeat_s` |
| wake | `wake_ms`, `wake_ma` (boot), `radio_init_ms`, `radio_init_ma` (radio start) |
| measure | `measure_ms`, `cpu_ma`, `sensor_ma` |
| waiting inside a wake | `wait_ma` |
| beacon | `beacon_bursts` (0 = none), `beacon_interval_ms`, `beacon_burst_ms`, `beacon_burst_ma` |
| Link session | `conn_interval_ms`, `conn_burst_ms`, `conn_burst_ma`, `link_adv_ms`, `link_connect_ms`, `link_handshake_ms`, `link_publish_ms`, `link_call_ms`, `link_close_ms` |
| the wait | `bound_ms` (0 = a real wake, 50 = the bounded wait; optional), `bound_rests` (optional: 1 = the bound cuts the rest too), `lswake_ms`, `lswake_ma` (a wake from light sleep) |
| standing connection | `standing_interval_ms` (optional; 0 or missing = none) |

## What it prints

- The average current at the battery of each consumer, in microamps and in percent: sleep, sensor standby, boot, radio start, measure, beacon, link sessions, bounded-wait wake-ups, a standing connection, the regulator, self-discharge.
- The total, and the battery life in days and years, and whether it is at least one year.
- The energy of one wake and of one Link session, step by step (at the load, in mA*s).
- With `light_rest_ua`: the rest time above which deep sleep beats light sleep (the value for the build option `deep_sleep_min_ms`).

## What it leaves out

The awake share of the day (under 1 %) is not taken out of the sleep time. Temperature, the voltage curve and the pulse limits of a battery, the first start and updates are not modelled. Every wake is assumed to be like the others.
