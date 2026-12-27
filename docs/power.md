# 10. Power

**Status:** part 10 of the design, written in step 3 (Depth). Nothing in this part has run on a board. The estimate is a calculation, not a measurement. Every number carries a mark ([published], [checked], [estimate], [assumed]) as in "How to read the marks" of `design.md`.

**What was read.** `design.md` parts 2 (the sleep rows), 3 ("The wait today, plainly") and 4; `docs/notes/Q-hardware.md` (QH); `LINK-NEEDS.md` (LN); the Link specification (snapshot of link at 60d1346, `docs/spec.md`, short name SPEC). The two datasheets on this computer were converted with `pdftotext`: ESP32-S3 Series Datasheet v2.2 (pages 5 and 64 to 69 read) and ESP32-C6 Series Datasheet v1.6 (pages 4 and 68 read). Vendor web pages were read through a summarising fetch tool, so a quote is the tool's reading of the page. No PDF was fetched.

The calculation is in `design/power/` (README there): one Rust file, five parameter files. Short names: **DS3** is the ESP32-S3 datasheet v2.2, **DS6** the ESP32-C6 datasheet v1.6.

## Decision

1. **Sleep is not a life state.** Part 4 says so; this part says who decides.
2. **The runner alone decides how deep.** It is the only piece that knows all three inputs: the next alarm, Link's next time (the value Link's pump returns), and the keep-awake holds [checked: design.md:386-411, 477]. Parts, handlers and services never call a sleep function. They may ask for a hold ("keep awake") and give it back.
3. **The rule**, applied each time before the one wait:

   | condition | depth |
   |---|---|
   | the build's highest depth is `none` (bring-up, debugging) | none |
   | a hold is kept, or a Link session is open, or the next due time is not further than `deep_sleep_min_ms` | light |
   | none of these | deep: wake by the next due time and by the wake pins of the pin watches |

   - **Light sleep whenever the runner waits.** `tpp_hw_sleep_allow(light)` is given before the wait; the idle wait goes as deep as the framework can without a restart.
   - **`deep_sleep_min_ms` is a build value, one for each chip.** It is the break-even: the energy of a wake from deep sleep (boot, radio start) divided by the difference of the two resting currents. The calculation prints it: **27 s** on the S3 with ESP-IDF, **about 0.5 s** on the S3 with the prebuilt Arduino libraries (there "light" is the idle task at 32.9 mA), **111 s** on the nRF54L15 [estimate: `power` run on the parameter files; see the README]. The value is reached by the estimate only; a board measurement replaces it.
   - **The latency bound of development is not a due time.** The 50 ms bound of part 3 limits a light-sleep wait only. If it were counted in "the next due time", the next due time would never be further than 50 ms and deep sleep would never begin (the estimate below: 118 days instead of 295). A pin watch does not need the bound in deep sleep: its wake pin ends the sleep.
   - **An open Link session holds deep sleep** (proposal; the brief does not give it). Deep sleep drops the session with no close, and Link has no keep-alive, so the peer finds out only by retry exhaustion [checked: SPEC:463; design.md:484]. A device that wants to sleep deep closes the session first. CLOSE is not acknowledged and not repeated [checked: SPEC:733]; the Bluetooth disconnect follows it.
4. **Deep sleep ends in Boot** (part 2: deep sleep always ends in a restart). What must survive is in the **retained block** (`tpp_hw_retained`, RTC memory on ESP, `__persistent_data` on the Pico) or in the **store** (flash):

   | where | what | why there |
   |---|---|---|
   | retained block (at most 64 bytes [estimate]) | a magic number and a checksum; the clock offset (the planned length of the sleep, added at Boot: `esp_timer` restarts at 0 [checked: QH row 1]); the next due time and period of each alarm the application asked to keep; the small state of the application (the parking sensor: the last published level of both inputs, the time of the last publish, `interval_ms_`); a wake counter | A wake must not read flash: the ESP-IDF store takes 0.5 s per 1000 keys to start [checked: QH row 8], and a flash read costs wake time and so battery |
   | store | the crash count (part 4); settings changed over Link (the interval); the claim | Written rarely: only when a setting changes. A healthy sensor never writes flash [checked: design.md:494] |
   | nowhere (lost) | RAM, stacks, the Link session and its nonce, the Bluetooth connection, the state of Arduino libraries (their `millis`) | A new Boot starts a new Link session and pays the handshake [checked: LN 2] |

   At power on the retained block is invalid: Boot reads the store and fills the block. At a wake from deep sleep Boot trusts the block when its checksum is right.
5. **Wake sources of a deep sleep are two:** the next due time, and the wake pins (all at one level: part 2). Nothing else.

**Rejected.** A standing Bluetooth connection with a long connection interval, so that no handshake is paid and no restart happens. The numbers (the file `s3-standing-connection.params`): the chip must rest in light sleep with the main crystal on (the 136 kHz RC clock cannot hold a connection [checked: IDF BLE low-power page, summarising tool]), about 1 mA [estimate: DS3 p.68 gives 240 uA for plain light sleep]; at a 1 s connection interval the battery lasts **61 days**; at the longest interval of 4 s, **69 days**; and with a rest as cheap as plain light sleep (250 uA, which the connection forbids) and 4 s, **225 days**. Plain light sleep alone is 0.24 mA, which is 2.1 Ah in a year [estimate: 0.24 mA x 8766 h], of the 2.4 Ah that battery A gives: 0.3 Ah would be left for everything else.

**Why.** Only the runner sees the alarms, Link's next time and the holds together, so only it can choose the depth without a second opinion. A device that rests in deep sleep draws 7 uA on the S3 [published: DS3 p.68 Table 5-10], 30 times less than light sleep (240 uA, same table); the price of each wake is the boot and the radio start, which the estimate shows to be the largest items. A standing connection pays the rest all day to save a reconnect that the estimate prices at 1.3 uAh.

## What stays alive

The three depths are `none` (no sleep: the CPU idles), `light` (RAM kept, the program goes on), `deep` (the program restarts). "Output levels" means a pin driven by `tpp_hw_pin_write`. "Pin watch" means `tpp_hw_pin_watch`. Marks sit in the cells; QH row N is the row N of `Q-hardware.md`.

### ESP-IDF (S3, IDF 5.5 pages; QH read 6.1)

| what | none | light | deep |
|---|---|---|---|
| RAM | kept | kept; clocks gated, supply lowered [checked: IDF system/sleep_modes.html, 5.5, summarising tool] | **lost**, except RTC SLOW and RTC FAST memory (`RTC_DATA_ATTR`): the retained block lives there [checked: same page; QH row 9] |
| Alarms | run | run; the wake is set by the nearest blocked task timeout or the next `esp_timer` wake-up [checked: IDF system/power_management.html, 5.5] | **lost**; the runner arms one wake by time for the next alarm and rebuilds the table at Boot from the retained block |
| Open Link session | alive | alive in RAM, if its transport survives (next row) | **lost**; closed first (decision 3) |
| Bluetooth connection | alive | only with automatic light sleep and Bluetooth modem sleep, and a clock that holds a connection (main crystal, or an external 32 kHz crystal; not the 136 kHz RC) [checked: IDF api-guides low-power-mode-ble, summarising tool]. A manual `esp_light_sleep_start` ends every connection [checked: sleep_modes 5.5] | **lost**; the radio is powered down [checked: sleep_modes 5.5] |
| Beacon | runs | runs with automatic light sleep; legacy advertising also works on the 136 kHz RC [checked: low-power-mode-ble]. A manual light sleep stops it | **stops**; started again after Boot |
| Output levels | kept | kept only while the pad is held [assumed: the hold pages were not read]; the datasheet figure for light sleep is taken with all GPIOs high-impedance [checked: DS3 p.68 Table 5-10] | **not kept** unless an RTC pad is held [assumed]; Boot puts every wired pin at its safe value first (part 4) |
| Pin watch | interrupt, any edge | wake on a **level** only; GPIO interrupts are not generated in light sleep [checked: QH row 2] | wake by ext1: any high or any low, RTC pads only (S3: GPIO 0 to 21); the wake ends in Boot [checked: QH row 2] |
| Enabled by | nothing | `CONFIG_PM_ENABLE`, `CONFIG_FREERTOS_USE_TICKLESS_IDLE`, `esp_pm_configure(light_sleep_enable)` [checked: IDF power_management.html, 5.5; QH row 9] | `esp_deep_sleep_start` [checked: QH row 9] |

**Open (ESP-IDF).** The power-management page, as the summarising tool read it, says that with Bluetooth enabled the power-management hold `ESP_PM_NO_LIGHT_SLEEP` stays kept also with modem sleep on [checked: IDF power_management.html, 5.5; the tool added that the page does not say whether Bluetooth blocks light sleep with modem sleep off]. The BLE page lists clock options for keeping Bluetooth in light sleep, which says the opposite. If the hold is kept, the waits inside a wake run at the idle current, not at light sleep: 22 mA instead of 1 mA in `wait_ma`, and the S3 case falls from 296 to 244 days. Not resolved without a board.

### Arduino (arduino-esp32 4.0, prebuilt libraries)

The IDF rows of deep sleep apply, because `esp_deep_sleep_start` and `RTC_DATA_ATTR` are the ESP-IDF's [assumed: they work in the prebuilt libraries; QH row 9]. Light sleep differs.

| what | none | light | deep |
|---|---|---|---|
| RAM | kept | **the same as none**: the prebuilt libraries set neither `CONFIG_PM_ENABLE` nor tickless idle, so a blocked `loop()` leaves the idle task running at the idle current [checked: lib-builder configs, QH answer b; assumed: what the idle task does] | lost except RTC memory, as IDF |
| Alarms | run | run (no sleep) | lost; rebuilt from the retained block |
| Open Link session | alive | alive | lost; closed first |
| Bluetooth connection | alive | alive (the radio is never off between its own slots; the CPU never sleeps) | lost |
| Beacon | runs | runs | stops |
| Output levels | kept | kept | as IDF [assumed] |
| Pin watch | interrupt (`attachInterrupt`) | interrupt | ext1 wake, as IDF [checked: QH row 2: wake is SDK-below] |
| Enabled by | nothing | **cannot be enabled** in the prebuilt libraries. Use Arduino as an ESP-IDF component with `menuconfig` (needs `CONFIG_FREERTOS_HZ=1000`), or a custom library build; the build then behaves as the ESP-IDF table [checked: ARD esp-idf_component.html, lib_builder.html] | `esp_deep_sleep_start` (SDK-below) |

A manual `esp_light_sleep_start()` is possible [assumed] and ends Bluetooth like on IDF. The runner does not use it when a Link session is open. `delay()` is `vTaskDelay` and no interrupt can end it, so the runner never calls it above a few milliseconds [checked: design.md:443].

### Pico SDK with FreeRTOS (RP2350, Pico 2 W)

| what | none | light | deep |
|---|---|---|---|
| RAM | kept | kept in `low_power_sleep_until_*` [checked: QH row 9]. **No automatic light sleep today:** tickless idle is "likely non-functional" in the FreeRTOS RP2350 port and off in Link's Pico example [checked: QH row 9; design.md:294]. The runner could call `low_power_sleep_until_timer` around its own wait [assumed] | **Pstate:** RAM off except `__persistent_data`, restart from the start [checked: QH row 9]. Dormant resumes, so it counts as light |
| Alarms | run (the FreeRTOS clock interrupt, 1 kHz) | run only if the sleep keeps the clock interrupt running (dormant stops `millis`) [checked: QH row 9] | lost; the always-on clock wakes by time [checked: QH row 9] |
| Open Link session | alive | alive in RAM, if the transport survives | lost; closed first |
| Bluetooth connection | alive (the CYW43 radio on the Pico 2 W) | [assumed: not read whether the connection survives] | lost |
| Beacon | runs | [assumed: not read] | stops |
| Output levels | kept | kept [assumed] | [assumed: not read] |
| Pin watch | interrupt (one shared callback for each core [checked: QH row 2]) | wake on a pin state `low_power_sleep_until_gpio_pin_state` [checked: QH row 2] | `powman_enable_gpio_wakeup` [checked: QH row 2] |
| Resting current | not stated | 6.9 mA (Pico 2, 3.3 V) [published: SDK `pico/low_power.h` table, via QH row 9] | Pstate 0.08 to 0.14 mA [published: same table] |

**Open (Pico).** Light sleep on the Pico costs milliamps and its resting current in Pstate is 80 to 140 uA, with the store of the Pico not designed [checked: design.md:294]. A year on a battery is not shown for the Pico; it is not modelled here.

## The parking sensor: no standing session

**Decision.** The sensor keeps no Link session between reports.

1. An alarm wakes it (deep sleep ends in Boot, reason "wake").
2. Boot reads the retained block, starts the parts, and the runner runs the measure alarm: both distances are read.
3. The level is compared with the last published level in the retained block. The decision is the one of the sketch (50 mm buckets, a heartbeat) [checked: design.md:610-672].
4. The sensor starts Bluetooth and advertises a **beacon** that carries the bay state, a short run of advertising bursts (3 in the estimate). A gateway that scans all the time hears it. It needs LN 4: `Connect` advertises only the name today [checked: LN 4].
5. **A Link session opens only on a change and at the heartbeat.** The sensor advertises connectable, the gateway connects, the Link handshake runs, the sensor publishes, the gateway may send a new interval (the method `SetInterval`), the sensor closes and disconnects.
6. The runner sets the next alarm, writes the retained block and goes to deep sleep.

**What one reconnect costs, as an estimate** (file `s3-idf-wake.params`, a 30 ms connection interval, 1 mA between bursts):

| step | what happens | time | mean current | at the load |
|---|---|---|---|---|
| 1 advertise until connected | connectable advertising every 20 ms until the gateway's scan hits and connects | 100 ms | 10.9 mA | 1.09 mA*s |
| 2 connect | connection parameters, MTU, subscribe: 5 intervals | 150 ms | 7.6 mA | 1.14 mA*s |
| 3 handshake | four HELLOs [checked: SPEC:685], then SETUP and its ACK: 5 dependent packets of one interval | 150 ms | 7.6 mA | 1.14 mA*s |
| 4 publish | the state message and its acknowledgement: 2 intervals | 60 ms | 7.6 mA | 0.46 mA*s |
| 5 call | the gateway sends a new interval, one call and its reply | 60 ms | 7.6 mA | 0.46 mA*s |
| 6 close | CLOSE (no ACK) and the disconnect | 60 ms | 7.6 mA | 0.46 mA*s |
| **one session** | | **580 ms** | | **4.74 mA*s = 1.3 uAh** |

All times and mean currents are [estimate]; the burst currents come from the published peaks of DS3 p.67 (Table 5-8: 176 mA TX and 93 mA RX at 0 dBm). The handshake is five dependent hops because the two sides alternate; if a HELLO is lost the schedule repeats it after 500 ms [checked: SPEC:454], which at 7.6 mA adds 3.8 mA*s and takes the S3 case from 296 to 288 days. A publish on a standing connection is 0.46 mA*s: the reconnect costs about 10 times that, which is what the standing connection buys back and pays for in its rest. The S3 with the prebuilt Arduino libraries pays 21.9 mA*s for the same session (idle current between bursts); the nRF54L15 0.18 mA*s.

**Open.** The outline of the parking sensor has `kHeartbeatMs = 60'000` [checked: design.md:633]. With 60 s the sessions cost 237 days on the S3 instead of 296. The estimate uses 600 s. The heartbeat for a battery product is the owner's value.

## The estimate

**Product.** A parking sensor, one bay, a year on one battery. The module, not a dev board: an ESP32-S3 module (ESP32-S3-WROOM-1 or MINI-1 class; the module datasheets were not read [checked: espressif.com module page, summarising tool: lists variants, no current figures]) on a board of our own with a regulator and a load switch for the sensor.

**What a dev board adds.** A linear regulator with milliamps of quiescent current, a USB-to-serial chip, a power LED, pull-ups [estimate: no dev board datasheet was read]. With 3 mA more (`module_extra_ua=3000`) the S3 case lasts **23 days**. Every number of a dev board is a number of the wrong board. The estimate must be repeated on the real module and board.

**The sensor is open.** The estimate uses an ultrasonic module (2.2 mA [published: adafruit.com/product/4007, summarising tool]) behind a load switch, 40 ms for each measurement [estimate]. A time-of-flight class sensor (20 mA for 50 ms [estimate]) gives 262 days on the S3 and 2046 on the nRF54L15. The sensor is a parameter (`sensor_ma`, `measure_ms`, `sensor_rest_ua`).

**Model.** Average current = sleep + sensor standby + (occurrences per day x energy of one occurrence) for wake, radio start, measure, beacon, link sessions, + regulator quiescent + self-discharge, each divided by the regulator efficiency. Life = capacity x usable fraction / average current. The awake share of the day (under 1 %) is not taken out of the sleep time. Not in the model: temperature, battery voltage curve, pulse limits of the battery, the first start, updates. The calculation is `design/power/power.rs` (193 lines, 7 tests that passed on this computer).

### Batteries (choices)

| choice | cells | capacity (mAh) | regulator | life on the S3 case |
|---|---|---|---|---|
| **A** (used in the cases) | 2 x Energizer Ultimate Lithium AA (Li-FeS2), in series, 3.0 V nominal | 3000 [published: en.wikipedia.org/wiki/AA_battery: 2700 to 3400 mAh at 50 mA drain] | buck-boost, 85 % at load, 75 % at 10 uA, 0.1 uA quiescent [estimate]: the pair falls below the 3.0 V minimum of the chip [checked: DS3 p.64 Table 5-2] | 296 days |
| **B** | 1 x AA lithium thionyl chloride (ER14505 class), 3.6 V | 2600 [estimate: the manufacturer page was not readable] | buck TPS62840 class, 90 %, 0.06 uA quiescent [published: ti.com/product/TPS62840: 60 nA, 1.8 to 6.5 V in, 750 mA out]. The cell cannot give 176 mA peaks alone: a capacitor on the cell is needed [estimate] | 271 days |
| **C** | 1 x CR123A (Li-MnO2), 3.0 V | 1500 [published: en.wikipedia.org/wiki/CR123A] | buck-boost as A | 149 days |

Usable fraction 0.8 and self-discharge 1 % a year for all [estimate]. The Energizer page lists up to 25 years of shelf life [published: energizer.com page, summarising tool].

### Parameters (the S3 case with a real wake: `s3-idf-wake.params`)

Every assumption is a named parameter. Each row is a line of the file; the other files differ only where the next lists say so.

| parameter | value | unit | source |
|---|---|---|---|
| `battery_mah` | 3000 | mAh | [published: en.wikipedia.org/wiki/AA_battery: Li-FeS2 AA 2700-3400 mAh at 50 mA]. Choice A: two Energizer L91 class AA cells in series (series keeps the mAh) |
| `battery_usable` | 0.8 | fraction | [estimate: regulator cut-off voltage, cold, ageing, pulse load] |
| `selfdischarge_pct_year` | 1 | % a year | [estimate] |
| `reg_eff` | 0.85 | fraction at 5 to 100 mA | [estimate: buck-boost class; the pair of AA cells runs from 3.6 V down to below the 3.0 V minimum of the chip, so a buck-boost is needed] |
| `reg_eff_rest` | 0.75 | fraction at a 10 uA load | [estimate] |
| `reg_iq_ua` | 0.1 | uA from the battery | [estimate: nanoamp buck-boost class; the buck TPS62840 is 0.06, published ti.com/product/TPS62840, but a buck cannot run from the weak end of two AA cells] |
| `rest_ua` | 7 | uA | [published: ESP32-S3 datasheet v2.2 p.68 Table 5-10: deep sleep, RTC memory on, RTC peripherals off; wake by time only] |
| `module_extra_ua` | 3 | uA | [estimate: flash power-down and leakage of a module; the module datasheet was not read] |
| `sensor_rest_ua` | 0.1 | uA | [estimate: the sensor sits behind a load switch and is off between measurements] |
| `light_rest_ua` | 240 | uA | [published: ESP32-S3 datasheet v2.2 p.68 Table 5-10: light sleep, radio off]. Only for the break-even line |
| `measure_interval_s` | 30 | s | [estimate: an owner value; the gateway can change it with SetInterval] |
| `changes_per_day` | 40 | a day | [estimate: 20 cars arrive and leave] |
| `heartbeat_s` | 600 | s | [estimate: the outline of the parking sensor uses 60 s, which is ten times dearer] |
| `wake_ms` | 100 | ms | [estimate: ROM, second stage, app start, hw start, read of the retained block; logs off] |
| `wake_ma` | 40 | mA | [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 160 MHz, one core running, 39.9 mA] |
| `radio_init_ms` | 50 | ms | [estimate: Bluetooth controller and host start] |
| `radio_init_ma` | 45 | mA | [estimate: CPU running plus the radio clocks] |
| `measure_ms` | 40 | ms | [estimate: echo of 4.5 m is 26 ms, plus start-up] |
| `cpu_ma` | 22 | mA | [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 80 MHz, WAITI, peripheral clocks off] |
| `sensor_ma` | 2.2 | mA | [published: adafruit.com/product/4007, ultrasonic module, 2.2 mA typical, through a summarising fetch tool] |
| `wait_ma` | 1 | mA | [estimate: automatic light sleep with Bluetooth modem sleep; open, see power.md] |
| `beacon_bursts` | 3 | bursts per wake | [estimate] |
| `beacon_interval_ms` | 20 | ms | [estimate: the shortest the gateway scan sees quickly] |
| `beacon_burst_ms` | 2 | ms | [estimate: three advertising frequencies] |
| `beacon_burst_ma` | 100 | mA average over the burst | [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-8: 176 mA peak at 0 dBm] |
| `conn_interval_ms` | 30 | ms | [estimate: chosen by the gateway] |
| `conn_burst_ms` | 2 | ms | [estimate] |
| `conn_burst_ma` | 100 | mA average over the burst | [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-8: 176 mA TX peak, 93 mA RX] |
| `link_adv_ms` | 100 | ms | [estimate: connectable advertising until the gateway scan hits and connects] |
| `link_connect_ms` | 150 | ms | [estimate: 5 rounds of 30 ms: parameters, MTU, subscribe] |
| `link_handshake_ms` | 150 | ms | [estimate: 5 dependent packets of one 30 ms interval each: four HELLOs [checked: link spec.md section 8.2, last item, snapshot 60d1346], then SETUP and its ACK]. A lost HELLO adds 500 ms [checked: same section] |
| `link_publish_ms` | 60 | ms | [estimate: publish and acknowledge, 2 intervals] |
| `link_call_ms` | 60 | ms | [estimate: the gateway sends a new interval, one call] |
| `link_close_ms` | 60 | ms | [estimate: close and disconnect] |
| `bound_ms` | 0 | ms | 0 = a real wake from Link (LINK-NEEDS 1); 50 = the bounded wait of development |
| `lswake_ms` | 0.5 | ms | [estimate: resume from light sleep] |
| `lswake_ma` | 30 | mA | [estimate] |

**`s3-idf-bound50.params`** differs from it in:

| parameter | value | unit | source |
|---|---|---|---|
| `bound_ms` | 50 | ms | 0 = a real wake from Link (LINK-NEEDS 1); 50 = the bounded wait of development |

**`s3-arduino.params`** (prebuilt libraries: no automatic light sleep; a real wake from Link is assumed so that only the sleep differs) differs in:

| parameter | value | unit | source |
|---|---|---|---|
| `light_rest_ua` | 32900 | uA | [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, WAITI, 32.9 mA]. On the prebuilt libraries "light" is the idle task, not light sleep. Only for the break-even line |
| `wake_ms` | 250 | ms | [estimate: ROM, second stage, Arduino core start, setup(); logs on by default] |
| `wake_ma` | 45 | mA | [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, one core running, 51.2 mA; 160 MHz 39.9 mA] |
| `radio_init_ms` | 120 | ms | [estimate: the Bluedroid based BLE library; NimBLE-Arduino is faster] |
| `cpu_ma` | 32.9 | mA | [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, WAITI, peripheral clocks off; the Arduino core default clock] |
| `wait_ma` | 32.9 | mA | [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, WAITI. The prebuilt libraries do not enable automatic light sleep, so a blocked loop() leaves the idle task running] |

**`nrf54l15.params`** (Zephyr; Link has no board for it [checked: LN 5]) differs in:

| parameter | value | unit | source |
|---|---|---|---|
| `reg_eff` | 1.0 | fraction | [estimate: no external regulator; the chip runs from the cells and its published currents at 3 V include its own converter; the supply range was not read] |
| `reg_eff_rest` | 1.0 | fraction | [estimate: as above] |
| `reg_iq_ua` | 0 | uA | [estimate: no external regulator] |
| `rest_ua` | 2.0 | uA | [published: nordicsemi.com/Products/nRF54L15: sleep modes 0.7 to 2.9 uA at 3 V, System OFF with the global RTC 0.8 uA; 2.0 is [estimate] for System OFF with a small retained block] |
| `module_extra_ua` | 1 | uA | [estimate: leakage; no external flash] |
| `light_rest_ua` | 2.9 | uA | [published: nordicsemi.com/Products/nRF54L15: top of the sleep range, System ON idle]. Only for the break-even line |
| `wake_ms` | 10 | ms | [estimate: reset, startup, hw start, read of the retained block; no boot loader] |
| `wake_ma` | 3.0 | mA | [estimate from published: nordicsemi.com/Products/nRF54L15: 128 MHz CPU 503 CoreMark at 193 CoreMark/mA is 2.6 mA] |
| `radio_init_ms` | 20 | ms | [estimate: Bluetooth controller and host start] |
| `radio_init_ma` | 3.5 | mA | [estimate: CPU plus radio clocks] |
| `cpu_ma` | 2.6 | mA | [published: nordicsemi.com/Products/nRF54L15: 503 CoreMark / 193 CoreMark/mA, derived] |
| `wait_ma` | 0.003 | mA | [published: nordicsemi.com/Products/nRF54L15: sleep range up to 2.9 uA; the CPU sleeps between radio bursts] |
| `beacon_burst_ma` | 4.8 | mA | [published: nordicsemi.com/Products/nRF54L15: radio TX 4.8 mA at 0 dBm, 3 V] |
| `conn_burst_ma` | 4.0 | mA | [published: nordicsemi.com/Products/nRF54L15: TX 4.8 mA, RX 3.4 mA at 3 V; 4.0 is the mean, [estimate]] |
| `lswake_ms` | 0.1 | ms | [estimate] |
| `lswake_ma` | 2.6 | mA | [estimate] |

**`s3-standing-connection.params`** (the rejected alternative) differs in:

| parameter | value | unit | source |
|---|---|---|---|
| `rest_ua` | 1000 | uA | [estimate: light sleep 240 uA published (ESP32-S3 datasheet v2.2 p.68) plus the main crystal that stays on to keep a connection; the 136 kHz RC cannot keep one (ESP-IDF BLE low-power page, through a summarising fetch tool)] |
| `wake_ms` | 0.5 | ms | [estimate: resume from light sleep, no restart] |
| `radio_init_ms` | 0 | ms | no radio start: the connection stays |
| `beacon_bursts` | 0 | bursts per wake | no beacon: the open connection carries the state |
| `link_adv_ms` | 0 | ms | no advertising: the connection is open |
| `link_connect_ms` | 0 | ms | no connect |
| `link_handshake_ms` | 0 | ms | no handshake |
| `link_call_ms` | 0 | ms | no call on a publish |
| `link_close_ms` | 0 | ms | no close |
| `standing_interval_ms` | 1000 | ms | the connection interval of the standing connection; [estimate: 1 s is a long interval; the gateway sets it] |

### Result

| case | file | average current | battery life | one year? |
|---|---|---|---|---|
| S3, ESP-IDF, real wake from Link | `s3-idf-wake` | 337.6 uA | 296 days (0.81 years) | **no** |
| S3, ESP-IDF, 50 ms bounded wait | `s3-idf-bound50` | 338.6 uA | 295 days (0.81 years) | **no** |
| S3, Arduino (prebuilt libraries) | `s3-arduino` | 873.1 uA | 115 days (0.32 years) | **no** |
| nRF54L15, Zephyr | `nrf54l15` | 17.6 uA | 5682 days (15.57 years) | **yes**, by a wide margin; the cell's own shelf life, not the load, is the limit |
| (rejected) S3, standing connection, 1 s | `s3-standing-connection` | 1633.8 uA | 61 days (0.17 years) | no |

All with battery A, a 30 s measure interval, 40 changes a day, a 600 s heartbeat. Average current at the battery, by consumer (uA):

| consumer | S3 IDF, wake | S3 IDF, 50 ms | S3 Arduino | nRF54L15 |
|---|---|---|---|---|
| sleep: chip and module | 13.3 | 13.3 | 13.3 | 3.0 |
| sensor standby | 0.1 | 0.1 | 0.1 | 0.1 |
| wake: boot | 156.9 | 156.9 | 441.2 | 1.0 |
| radio start | 88.2 | 88.2 | 211.8 | 2.3 |
| measure | 38.0 | 38.0 | 55.1 | 6.4 |
| beacon | 25.6 | 25.6 | 93.2 | 1.0 |
| link sessions | 11.9 | 11.9 | 54.9 | 0.4 |
| bounded wait wake-ups | 0.0 | 1.0 | 0.0 | 0.0 |
| regulator quiescent | 0.1 | 0.1 | 0.1 | 0.0 |
| battery self-discharge | 3.4 | 3.4 | 3.4 | 3.4 |
| TOTAL | 337.6 | 338.6 | 873.1 | 17.6 |

Interval and battery (days of life; same order of cases):

| measure interval | S3 IDF wake | S3 IDF 50 ms | S3 Arduino | nRF54L15 |
|---|---|---|---|---|
| 10 s | 105 | 104 | 40 | 2564 |
| 30 s | 296 | 295 | 115 | 5682 |
| 60 s | 546 | 544 | 212 | 8163 |
| 120 s | 943 | 938 | 367 | 10444 |

| battery | S3 IDF wake | S3 IDF 50 ms | S3 Arduino | nRF54L15 |
|---|---|---|---|---|
| A (3000 mAh) | 296 | 295 | 115 | 5682 |
| B (2600 mAh) | 271 | 271 | 105 | 5056 |
| C (1500 mAh) | 149 | 148 | 57 | 3147 |

### The wake from Link, shown twice

| | real wake (LN 1 done) | 50 ms bounded wait |
|---|---|---|
| battery life, S3 ESP-IDF | 296 days | 295 days |
| what differs | nothing wakes the CPU except the radio and the alarm | the CPU wakes every 50 ms while the runner waits inside a wake: 0.3 % of the current |

The bound costs almost nothing **for a device that rests in deep sleep**, because it applies only inside the short wake (about 0.25 s of every 30 s, and 0.6 s more for a Link session). It costs a lot for a device that rests in light sleep: 20 wake-ups a second is 0.3 mA [estimate: 20 x 0.5 ms x 30 mA / 0.85 efficiency = 0.35 mA] on top of 0.24 mA. The estimate where the bound is counted as a due time, so that deep sleep never starts (`bound_rests=1`, rest in light sleep): **118 days**. So LN 1 is needed for a battery product for two reasons that this calculation cannot separate from the rest: a device with a short interval or a standing connection rests in light sleep, and a post (a sensor's data-ready line) is noticed up to 50 ms late with the bound. It does not by itself decide the year of the parking sensor.

### The three parameters that dominate

Each halved and doubled alone, on the S3 case with a real wake (days of life, from 296):

| parameter | halved | doubled |
|---|---|---|
| `measure_interval_s` (30 s) | 155 | 546 |
| `wake_ms` (100 ms), with `wake_ma` (40 mA): the boot | 386 | 202 |
| `radio_init_ms` (50 ms), with `radio_init_ma` (45 mA): the radio start | 341 | 235 |

(The battery capacity, the usable fraction and the regulator efficiency scale the result and are not counted.) Next come `measure_ms` with `cpu_ma` (314 and 266 days) and the number of beacon bursts (308 and 275). The sleep current of the chip is not among the big ones: 13.3 uA of 337.6.

### Is a year reachable on the S3?

**Not as designed.** With a beacon on every wake and a 30 s interval the estimate gives 296 days, 0.81 years. The prebuilt Arduino libraries give 115 days. The estimate is made of [estimate] numbers: the two largest, `wake_ms` and `radio_init_ms`, are guesses within a factor of two, and the result moves between 202 and 386 days with the first alone. Only a measurement on a module decides.

**What would reach a year on the S3** (each alone, from the case with a real wake; days):

| change | days |
|---|---|
| no radio start on a wake with no change: the connectable advertising of a session carries the state, and a plain wake only measures (`beacon_bursts=0`) | 436 |
| a 45 s interval instead of 30 s | 426 |
| a 60 s interval | 546 |
| a faster boot (50 ms) and radio start (30 ms) | 447 |
| both: no beacon, fast boot | 673 |

The first row is a **proposal**, not the decision of the brief (a beacon that carries the bay state on every wake). It changes what the gateway sees: the state of an unchanged bay arrives with the heartbeat, not with each measurement. The Arduino build with the same change gives 172 days: it needs `menuconfig` (automatic light sleep), a faster boot, or a longer interval. What does **not** help: a bigger deep-sleep saving (the sleep is 4 % of the current); and a standing connection (rejected).

**The nRF54L15** is the chip that reaches a year with room: 5682 days in the model, 17.6 uA, 19 times less than the S3. Its boot and radio start are cheap (10 ms at 3 mA, 20 ms at 3.5 mA [estimate]) and its radio takes 4.8 mA at 0 dBm against 176 mA [published: nordicsemi.com/Products/nRF54L15, summarising tool; DS3 p.67]. With the sensor at 20 mA it still gives 2046 days, with a 60 s heartbeat 4935 days. Its numbers are mostly [estimate]; the supply range and the current tables of the datasheet were not read (the Nordic documentation page did not return its tables). Link has no board for it (it has `nrf52840dk`) [checked: LN 5], so using it is a Link task first. The ESP32-C6 does not help: its deep sleep is also 7 uA and its light sleep 180 uA [checked: DS6 p.68 Table 5-11].

## Open

- **Open:** whether an enabled Bluetooth controller lets automatic light sleep begin on the S3 (the hold `ESP_PM_NO_LIGHT_SLEEP`), see ESP-IDF above. 244 days if it does not.
- **Open:** the prebuilt Arduino libraries give no automatic light sleep. The decision "light sleep whenever it waits" holds only for ESP-IDF and for Arduino built as an ESP-IDF component.
- **Open:** the Pico's light sleep is milliamps and its tickless idle is not working; the Pico is not modelled.
- **Open:** every current and time except those marked [published] is an estimate, and the published ones are for the chip, not for a module or a board. The boot time (100 ms) and the radio start (50 ms) are the two that matter most.
- **Open:** time across deep sleep: the clock offset depends on the accuracy of the RTC clock, which was not read [assumed]. A sensor that wakes by time every 30 s drifts the way that clock does.
- Proposals that the brief does not give: the latency bound is not a due time; an open Link session holds deep sleep; `deep_sleep_min_ms` per chip; the retained block's contents; a beacon only on a change (to reach a year on the S3).

## Not checked

- Nothing ran on a board. No current, boot time or wake time was measured.
- The ESP32-S3 module datasheets, the dev board schematics, the Nordic nRF54L15 datasheet tables (only the product page figures), the battery manufacturers' pages (Energizer and Saft pages gave no capacity; Saft's certificate failed), the regulator TPS63900 class (not read).
- The ESP-IDF pages read were version 5.5 through a summarising tool; QH read 6.1. The RTC-clock accuracy, `gpio_hold` pages, and the Pico 2 W Bluetooth in sleep were not read.
- Link's Bluetooth transport was not read for the real number of dependent packets in a handshake; the five are from SPEC (four HELLOs, then SETUP and its ACK).
