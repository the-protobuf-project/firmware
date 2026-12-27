# 10. Power

**Status:** part 10 of the design, written in step 3 (Depth). Nothing in this part has run on a board. The estimate is a calculation, not a measurement. Every number carries a mark ([published], [checked], [estimate], [assumed]) as in "How to read the marks" of [`design.md`](../design.md).

**What was read.** Parts 2 (the sleep rows), 3 ("The wait today, plainly"), 4 and 5 (the parking sensor) of [`shape.md`](shape.md): "part N" in this text, with no file named, is a part of `shape.md`. [`../notes/Q-hardware.md`](../notes/Q-hardware.md) (QH); [`../../LINK-NEEDS.md`](../../LINK-NEEDS.md) (LN); [`parking.md`](parking.md) for the rules of the parking sensor; the sketch [`design/parking`](../../design/parking/README.md) (its README: "Deep sleep") for the wake cycle; the Link specification (snapshot of link at 60d1346, `docs/spec.md`, short name SPEC). The two datasheets on this computer were converted with `pdftotext`: ESP32-S3 Series Datasheet v2.2 (pages 5 and 64 to 69 read) and ESP32-C6 Series Datasheet v1.6 (pages 4 and 68 read). Vendor web pages were read through a summarising fetch tool, so a quote is the tool's reading of the page. No PDF was fetched.

The calculation is in [`design/power/`](../../design/power/README.md) (README there): one Rust file, eight parameter files. Short names: **DS3** is the ESP32-S3 datasheet v2.2, **DS6** the ESP32-C6 datasheet v1.6.

## Decision

1. **Sleep is not a life state.** Part 4 says so; this part says who decides.
2. **The runner alone decides how deep.** It is the only piece that knows all three inputs: the next alarm, Link's next time (the value Link's pump returns), and the keep-awake holds [checked: part 3, "The loop"; part 4, "The rules"]. Parts, handlers and services never call a sleep function. They may ask for a hold ("keep awake") and give it back.
3. **The rule**, applied each time before the one wait:

   | condition | depth |
   |---|---|
   | the build's highest depth is `none` (bring-up, debugging) | none |
   | a hold is kept, or a Link session is open, or the next due time is not further than `deep_sleep_min_ms` | light |
   | none of these | deep: wake by the next due time and by the wake pins of the pin watches |

   - **Light sleep whenever the runner waits.** `tpp_hw_sleep_allow(light)` is given before the wait; the idle wait goes as deep as the framework can without a restart.
   - **`deep_sleep_min_ms` is a build value, one for each chip.** It is the break-even: the energy of a wake from deep sleep (boot, radio start) divided by the difference of the two resting currents. The calculation prints it: **27 s** on the S3 with ESP-IDF, **about 0.5 s** on the S3 with the prebuilt Arduino libraries (there "light" is the idle task at 32.9 mA), **111 s** on the nRF54L15 [estimate: `power` run on the parameter files; see the README]. The value is reached by the estimate only; a board measurement replaces it.
   - **The latency bound of development is not a due time.** The 50 ms bound of part 3 limits a light-sleep wait only. If it were counted in "the next due time", the next due time would never be further than 50 ms and deep sleep would never begin (the estimate below: 133 days instead of 298, for a sensor that then rests in light sleep). A pin watch does not need the bound in deep sleep: its wake pin ends the sleep.
   - **An open Link session holds deep sleep**. Deep sleep drops the session with no close, and Link has no keep-alive, so the peer finds out only by retry exhaustion [checked: SPEC:463; part 4, "Three decisions that close three questions"]. A device that wants to sleep deep closes the session first. CLOSE is not acknowledged and not repeated [checked: SPEC:733]; the Bluetooth disconnect follows it.
4. **Deep sleep ends in Boot** (part 2: deep sleep always ends in a restart). What must survive is in the **retained block** (`tpp_hw_retained`, RTC memory on ESP, `__persistent_data` on the Pico) or in the **store** (flash):

   | where | what | why there |
   |---|---|---|
   | retained block (at most **512 bytes** [estimate of the need]; the size of each chip's retained memory is in the notes of its hw implementation) | six pieces. (1) A check value over every byte. (2) The clock offset (the planned length of the sleep, added at Boot: `esp_timer` restarts at 0 [checked: QH row 1]). (3) The alarm table: the due time and period of every alarm that is alive at the sleep, by the order in which they were armed in `started()`. (4) **`kept`**: the one plain struct the application declares, at most 128 bytes (the parking sensor: both deciders, that is the levels, the counts of equal reads and of failed reads, which span wakes because "3 reads in a row" and "10 failed reads in a row" must outlive a sleep; the report number; the report it owes; see [`parking.md`](parking.md)). (5) **A copy of the decoded Settings** (below). (6) The crash record (32 bytes) and the fault counters (about 32 bytes) of part 11 [estimate] ([`safety-and-faults.md`](safety-and-faults.md)) | A wake must not read flash: the ESP-IDF store takes 0.5 s per 1000 keys to start [checked: QH row 8], and a flash read costs wake time and so battery |
   | store | the crash count (part 4); **the settings** changed over Link (the measure interval, for one), which are the truth behind the copy in the block; the claim | Written rarely: only when a setting changes. A healthy sensor never writes flash [checked: part 4, "Three decisions that close three questions"] |
   | nowhere (lost) | RAM, stacks, the Link session and its nonce, the Bluetooth connection, every member of the application but `kept`, the state of Arduino libraries (their `millis`) | A new Boot starts a new Link session and pays the handshake [checked: LN 2] |

   **The size, and the build check.** The sketch's block is **240 bytes** of the 512: a header of 16, four alarm rows of 16, 128 for `kept`, 32 for the settings copy [measured: `design/parking`, test `Retained.BlockIsPlainAndSmall`, on this computer; [`README`](../../design/parking/README.md)]. It has no clock offset, crash record or fault counters: with 8, 32 and about 32 bytes more [estimate] it is about 312 of 512. A static_assert in the generated code fails the build when the pieces of a product do not fit (`kept` trivially copyable and at most 128 bytes; the Settings copy within its place; the sum within the chip's retained memory) [decision; the generator is not written: [`generated.md`](generated.md) 14.3]. Nothing of this ran on a chip: no `esp_deep_sleep_start`, no RTC memory, no wake by pin.

   **The settings copy.** The settings live in the store. A copy of the decoded Settings is in the retained block, so a wake reads no flash. The store is read at power on and when the block fails its check. A `setting_write` writes the store and the copy [checked: [`protos-and-settings.md`](protos-and-settings.md) 8.4].

   **When the block is not trusted.** At power on the block is invalid: Boot reads the store and fills the block, and `kept` is all zero. A block that fails its check is the same: a power-on start, `kept` zero, the settings read from the store again. After an update the block is not trusted either: the new image may lay it out otherwise, so Boot reads the store (see [`updates-and-security.md`](updates-and-security.md), 12.1). At a wake from deep sleep Boot trusts the block when its check is right: the runner puts `kept` and the alarm table back before `started()` runs. On a chip whose deepest sleep keeps RAM nothing is restored and nothing differs for the application.

5. **Wake sources of a deep sleep are two:** the next due time, and the wake pins (all at one level: part 2). Nothing else.

**Rejected.** A standing Bluetooth connection with a long connection interval, so that no handshake is paid and no restart happens. The numbers (the file `s3-standing-connection.params`): the chip must rest in light sleep with the main crystal on (the 136 kHz RC clock cannot hold a connection [checked: IDF BLE low-power page, summarising tool]), about 1 mA [estimate: DS3 p.68 gives 240 uA for plain light sleep]; at a 1 s connection interval the battery lasts **61 days**; at the longest interval of 4 s, **69 days**; and with a rest as cheap as plain light sleep (250 uA, which the connection forbids) and 4 s, **225 days**. Plain light sleep alone is 0.24 mA, which is 2.1 Ah in a year [estimate: 0.24 mA x 8766 h], of the 2.4 Ah that battery A gives: 0.3 Ah would be left for everything else.

**Why.** Only the runner sees the alarms, Link's next time and the holds together, so only it can choose the depth without a second opinion. A device that rests in deep sleep draws 7 uA on the S3 [published: DS3 p.68 Table 5-10], 30 times less than light sleep (240 uA, same table); the price of each wake is the boot and the radio start, which the estimate shows to be the largest items. A standing connection pays the rest all day to save a reconnect that the estimate prices at 1.3 uAh.

## What stays alive

The three depths are `none` (no sleep: the CPU idles), `light` (RAM kept, the program goes on), `deep` (the program restarts). "Output levels" means a pin driven by `tpp_hw_pin_write`. "Pin watch" means `tpp_hw_pin_watch`. Marks sit in the cells; QH row N is the row N of `Q-hardware.md`.

### ESP-IDF (S3, IDF 5.5 pages; QH read 6.1)

| what | none | light | deep |
|---|---|---|---|
| RAM | kept | kept; clocks gated, supply lowered [checked: IDF system/sleep_modes.html, 5.5, summarising tool] | **lost**, except RTC SLOW and RTC FAST memory (`RTC_DATA_ATTR`): the retained block lives there [checked: same page; QH row 9]. The block is in `RTC_NOINIT_ATTR` memory, so that the crash record in it also survives a panic and a watchdog reset; its check value tells garbage from a good block (see [`safety-and-faults.md`](safety-and-faults.md), "Where the retained block lives") |
| Alarms | run | run; the wake is set by the nearest blocked task timeout or the next `esp_timer` wake-up [checked: IDF system/power_management.html, 5.5] | **lost**; the runner arms one wake by time for the next alarm and rebuilds the table at Boot from the retained block |
| Open Link session | alive | alive in RAM, if its transport survives (next row) | **lost**; closed first (decision 3) |
| Bluetooth connection | alive | only with automatic light sleep and Bluetooth modem sleep, and a clock that holds a connection (main crystal, or an external 32 kHz crystal; not the 136 kHz RC) [checked: IDF api-guides low-power-mode-ble, summarising tool]. A manual `esp_light_sleep_start` ends every connection [checked: sleep_modes 5.5] | **lost**; the radio is powered down [checked: sleep_modes 5.5] |
| Beacon | runs | runs with automatic light sleep; legacy advertising also works on the 136 kHz RC [checked: low-power-mode-ble]. A manual light sleep stops it | **stops**; started again after Boot |
| Output levels | kept | kept only while the pad is held [assumed: the hold pages were not read]; the datasheet figure for light sleep is taken with all GPIOs high-impedance [checked: DS3 p.68 Table 5-10] | **not kept** unless an RTC pad is held [assumed]; Boot puts every wired pin at its safe value first (part 4) |
| Pin watch | interrupt, any edge | wake on a **level** only; GPIO interrupts are not generated in light sleep [checked: QH row 2] | wake by ext1: any high or any low, RTC pads only (S3: GPIO 0 to 21); the wake ends in Boot [checked: QH row 2] |
| Enabled by | nothing | `CONFIG_PM_ENABLE`, `CONFIG_FREERTOS_USE_TICKLESS_IDLE`, `esp_pm_configure(light_sleep_enable)` [checked: IDF power_management.html, 5.5; QH row 9] | `esp_deep_sleep_start` [checked: QH row 9] |

**Open (ESP-IDF).** The power-management page, as the summarising tool read it, says that with Bluetooth enabled the power-management hold `ESP_PM_NO_LIGHT_SLEEP` stays kept also with modem sleep on [checked: IDF power_management.html, 5.5; the tool added that the page does not say whether Bluetooth blocks light sleep with modem sleep off]. The BLE page lists clock options for keeping Bluetooth in light sleep, which says the opposite. If the hold is kept, the waits inside a wake run at the idle current, not at light sleep: 22 mA instead of 1 mA in `wait_ma`, and the S3 case falls from 299 to 250 days (445 to 407 with a beacon only on a change). Not resolved without a board.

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

A manual `esp_light_sleep_start()` is possible [assumed] and ends Bluetooth like on IDF. The runner does not use it when a Link session is open. `delay()` is `vTaskDelay` and no interrupt can end it, so the runner never calls it above a few milliseconds [checked: part 3, "Arduino"].

### Pico SDK with FreeRTOS (RP2350, Pico 2 W)

| what | none | light | deep |
|---|---|---|---|
| RAM | kept | kept in `low_power_sleep_until_*` [checked: QH row 9]. **No automatic light sleep today:** tickless idle is "likely non-functional" in the FreeRTOS RP2350 port and off in Link's Pico example [checked: QH row 9; part 2, "What does not fit one shape, and what we do"]. The runner could call `low_power_sleep_until_timer` around its own wait [assumed] | **Pstate:** RAM off except `__persistent_data`, restart from the start [checked: QH row 9]. Dormant resumes, so it counts as light |
| Alarms | run (the FreeRTOS clock interrupt, 1 kHz) | run only if the sleep keeps the clock interrupt running (dormant stops `millis`) [checked: QH row 9] | lost; the always-on clock wakes by time [checked: QH row 9] |
| Open Link session | alive | alive in RAM, if the transport survives | lost; closed first |
| Bluetooth connection | alive (the CYW43 radio on the Pico 2 W) | [assumed: not read whether the connection survives] | lost |
| Beacon | runs | [assumed: not read] | stops |
| Output levels | kept | kept [assumed] | [assumed: not read] |
| Pin watch | interrupt (one shared callback for each core [checked: QH row 2]) | wake on a pin state `low_power_sleep_until_gpio_pin_state` [checked: QH row 2] | `powman_enable_gpio_wakeup` [checked: QH row 2] |
| Resting current | not stated | 6.9 mA (Pico 2, 3.3 V) [published: SDK `pico/low_power.h` table, via QH row 9] | Pstate 0.08 to 0.14 mA [published: same table] |

**Open (Pico).** Light sleep on the Pico costs milliamps and its resting current in Pstate is 80 to 140 uA (the store of the Pico is in [`pico-store.md`](pico-store.md)). A year on a battery is not shown for the Pico; it is not modelled here.

## The parking sensor: no standing session

**Decision.** The sensor keeps no Link session between reports, and in the on-change variant below no radio is on at a plain wake (the every-wake variant starts the radio at every wake for its beacon). The wake cycle, as the sketch [`design/parking`](../../design/parking/README.md) runs it on a simulated chip (a deep sleep that destroys the application and builds it again; no radio, no board) [checked: its README, "Deep sleep"]:

1. An alarm wakes it. Deep sleep ends in Boot (reason "wake").
2. Boot trusts the retained block when its check is right. The runner puts `kept` and the alarm table back and the settings copy with them, then `started()` runs. **`started()` runs at every Boot**, power on or wake: it arms the same alarms in the same order and does not reset `kept`. An alarm that is due fires right after it. The clock has gone on through the sleep (the hw implementation adds the retained offset), so times in `kept` stay valid.
3. **The transports are not started.** Nothing is sent and no radio is on unless the application asks.
4. The measure alarm reads both distances. The level is compared with the levels in `kept` by the rule of the parking sensor: occupied below 600 mm, free above 900 mm, a change confirmed by 3 reads in a row, a heartbeat of 900 s (see [`parking.md`](parking.md)). Nothing to report: the runner sets the next alarm, writes the block and sleeps. 25 wakes with no change asked for nothing, and the radio stayed off [measured: `design/parking`, test `Link.RadioStaysOffWithoutAChangeUntilTheHeartbeat`, on this computer].
5. **A report is owed** (the start, a change, the heartbeat). The application writes the reason into `kept` and calls `runner().want_link()`.
   - The runner starts the transport (Bluetooth: connectable advertising), holds a keep awake for at most `link_wait_s` (first value **5 s** [assumed]) and calls `link_up()` when the session opens.
   - In `link_up()` the application sends the report it owes. The report number is taken only when a report is really sent, so the host sees no gap for a report that waited.
   - The gateway connects, the Link handshake runs, the report goes, and the gateway may write a setting with the general command `setting_write` (the measure interval is one). Over Bluetooth that write is refused until Link has encryption, unless `dev_open_radio` is on: an owner decision (see [`design.md`](../design.md)).
   - **The session ends** when the host closes it, or when nothing has arrived for `link_quiet_ms` after the application's last send or served request (first value **300 ms** [assumed]). That window is where the host sends a `setting_write` it has ready. The device closes the session first and then stops the transport (decision 3: an open session holds deep sleep). A `setting_write` that comes later waits for the next session, at worst one heartbeat. Then the runner sets the next alarm, writes the block and sleeps.
6. **No session opens in `link_wait_s`** (no gateway in range): the keep awake ends, the device may sleep, and the debt stays in `kept`. It goes out as the next report, at the next ask.
7. **Back-off (designed, not shown).** After a wait that ended with no session the device does not ask again at once: the next ask is not before a back-off that starts at **60 s** and doubles up to the heartbeat [assumed values; build keys `link_backoff_s` and `link_backoff_max_s`, proposed in [`folders-build-flash.md`](folders-build-flash.md) A.3]. The sketch has **no** back-off: it asks at every wake while a report is owed, which with no gateway is 5 s of radio for each 30 s wake [measured: `design/parking`, rig clock, test `Link.NoGatewayTheWaitEndsAndTheReportIsStillOwed`], and a battery cannot pay that (the line "With no gateway" below).
8. **Sent is not delivered.** A report on a topic is best effort: when the session closes before it left, it is lost and its number is used. So every report carries both levels in full, and the next report repairs a lost one at the latest one heartbeat (900 s) later; the host sees the gap in the numbers. A topic with an acknowledgement or a call from the device would tell the device; asked of Link ([`LINK-NEEDS.md`](../../LINK-NEEDS.md) 12). The sketch shows the report that waits (no gateway, then a gateway: number 1, no gap) and the report that is sent; it does not show a report lost in a closing session.

**On demand is a key.** `link: on_demand` in the power block of `firmware.yaml` (a proposal; the keys are in [`folders-build-flash.md`](folders-build-flash.md) A.3). The generated entry sets it, because only the build knows whether the chip keeps a session through its sleep. With `link: standing` (the default for a mains device) the transports start at Boot as in part 4. On a chip that keeps RAM and holds a session open, `want_link()` does nothing and the same source works [checked: `design/parking`, test `Link.WantLinkDoesNothingWhereTheSessionStands` and the same scenario on a standing session, 8 reports as with sleeps]. In the sketch the runner is told by the rig; in the design the build tells it.

**The beacon** (the sensor starts Bluetooth and advertises the bay state in a short run of advertising bursts; 3 in the estimate; a gateway that scans all the time hears it). It needs LN 4: `Connect` fills the advertising data with Flags and the service UUID itself, and the application has no call for bytes of its own [checked: LN 4]. **When it is sent is the owner's choice, not settled** (next section). The sketch has no beacon.

**What the sketch does not show.** A real chip, a real radio and a real clock; the store (the settings copy has no store behind it); the crash record and fault counters in the block; the back-off; a report lost in a closing session. Its 5 s and 300 ms are the sketch's own values [assumed]. The sketch's radio is "on" about 800 ms for each report on the rig's clock; that is not a measurement of a radio, and the 580 ms of the estimate below is an estimate, not a reading of the sketch.

### The beacon: on every wake, or only on a change (the owner's choice)

Not settled. Both numbers are shown; each is a parameter file.

| | **Every wake**: a beacon on every wake | **On change**: a beacon only on a change and at the heartbeat |
|---|---|---|
| file | `s3-idf-wake.params` | `s3-idf-wake-on-change.params` (`beacon_bursts = 0`) |
| radio starts a day | 2880 (every wake) | 136 (40 changes and 96 heartbeats) |
| what the gateway hears | the state every 30 s, also of an unchanged bay | the state on a change, and every 900 s otherwise |
| a lost sensor is noticed | within about 30 s | within about 900 s |
| battery life, S3, ESP-IDF, real wake | **299 days** (0.82 years) | **445 days** (1.22 years) |

In the on-change case the connectable advertising of the session is the beacon: its first 100 ms carry the state, so a plain wake only measures. A separate three-burst beacon sent in front of each of those 136 sessions would add 1.2 uA and take it from 445 to about 442 days [estimate: 136 x 0.654 mA*s / 86400 s / 0.85]. The change reaches the gateway equally fast in both (after the third read in a row). What the on-change case gives up is the proof of life every 30 s. Whether a gateway needs that is for the owner; the hardware side is only the number above.

**What one reconnect costs, as an estimate** (file `s3-idf-wake.params`, a 30 ms connection interval, 1 mA between bursts):

| step | what happens | time | mean current | at the load |
|---|---|---|---|---|
| 1 advertise until connected | connectable advertising every 20 ms until the gateway's scan hits and connects | 100 ms | 10.9 mA | 1.09 mA*s |
| 2 connect | connection parameters, MTU, subscribe: 5 intervals | 150 ms | 7.6 mA | 1.14 mA*s |
| 3 handshake | four HELLOs [checked: SPEC:685], then SETUP and its ACK: 5 dependent packets of one interval | 150 ms | 7.6 mA | 1.14 mA*s |
| 4 publish | the state message and its acknowledgement: 2 intervals | 60 ms | 7.6 mA | 0.46 mA*s |
| 5 call | the gateway writes a setting (`setting_write`): one call and its reply | 60 ms | 7.6 mA | 0.46 mA*s |
| 6 close | CLOSE (no ACK) and the disconnect | 60 ms | 7.6 mA | 0.46 mA*s |
| **one session** | | **580 ms** | | **4.74 mA*s = 1.3 uAh** |

All times and mean currents are [estimate]; the burst currents come from the published peaks of DS3 p.67 (Table 5-8: 176 mA TX and 93 mA RX at 0 dBm). The handshake is five dependent hops because the two sides alternate; if a HELLO is lost the schedule repeats it after 500 ms [checked: SPEC:454], which at 7.6 mA adds 3.8 mA*s and takes the every-wake case from 299 to 293 days (on change: 445 to 431). A publish on a standing connection is 0.46 mA*s: the reconnect costs about 10 times that, which is what the standing connection buys back and pays for in its rest. The S3 with the prebuilt Arduino libraries pays 21.9 mA*s for the same session (idle current between bursts); the nRF54L15 0.18 mA*s.

**The heartbeat.** The battery default is 900 s [checked: part 5, "The parking sensor"]. With a heartbeat of 60 s the sessions cost 237 days on the S3 instead of 299 (every wake), and 284 instead of 445 (on change).

**With no gateway** (an [estimate], not in the table). The estimate assumes a gateway that answers. A wait for a session that never opens is 5 s of connectable advertising at 10.9 mA (the mean of step 1 above: 2 ms at 100 mA every 20 ms, 1 mA between) and one radio start (50 ms at 45 mA): 54.5 + 2.25 = 56.75 mA*s at the load, 66.8 mA*s at the battery with the 85 % regulator, 18.5 uAh. Asked at every 30 s wake, as the sketch does, that adds 2.23 mA to the 224.8 uA of the on-change case: about **41 days** instead of 445 (an upper bound on the damage: the sessions of the base case would not happen). With the back-off (60 s, doubling up to the 900 s heartbeat; designed, not shown) the steady state is one wait in 900 s, 96 a day: 74 uA more, about **334 days**. So the back-off turns 41 days into 334, and a sensor whose gateway is gone for good still falls short of a year [estimate: 2400 mAh usable, arithmetic on the assumption table].

## The estimate

**Product.** A parking sensor, one bay, a year on one battery. The module, not a dev board: an ESP32-S3 module (ESP32-S3-WROOM-1 or MINI-1 class; the module datasheets were not read [checked: espressif.com module page, summarising tool: lists variants, no current figures]) on a board of our own with a regulator and a load switch for the sensor.

**What a dev board adds.** A linear regulator with milliamps of quiescent current, a USB-to-serial chip, a power LED, pull-ups [estimate: no dev board datasheet was read]. With 3 mA more (`module_extra_ua=3000`) the S3 case lasts **23 days**. Every number of a dev board is a number of the wrong board. The estimate must be repeated on the real module and board.

**The sensor is open.** The estimate uses an ultrasonic module (2.2 mA [published: adafruit.com/product/4007, summarising tool]) behind a load switch, 40 ms for each measurement [estimate]. A time-of-flight class sensor (20 mA for 50 ms [estimate]) gives 264 days on the S3 (case A) and 2051 on the nRF54L15. The sensor is a parameter (`sensor_ma`, `measure_ms`, `sensor_rest_ua`).

**Model.** Average current = sleep + sensor standby + (occurrences per day x energy of one occurrence) for wake, radio start, measure, beacon, link sessions, + regulator quiescent + self-discharge, each divided by the regulator efficiency. Life = capacity x usable fraction / average current. The awake share of the day (under 1 %) is not taken out of the sleep time. Not in the model: temperature, battery voltage curve, pulse limits of the battery, the first start, updates. The calculation is `design/power/power.rs` (193 lines, 7 tests that passed on this computer).

### Batteries (choices)

| choice | cells | capacity (mAh) | regulator | life, S3, ESP-IDF, real wake, beacon on every wake |
|---|---|---|---|---|
| **A** (used in the cases) | 2 x Energizer Ultimate Lithium AA (Li-FeS2), in series, 3.0 V nominal | 3000 [published: en.wikipedia.org/wiki/AA_battery: 2700 to 3400 mAh at 50 mA drain] | buck-boost, 85 % at load, 75 % at 10 uA, 0.1 uA quiescent [estimate]: the pair falls below the 3.0 V minimum of the chip [checked: DS3 p.64 Table 5-2] | 299 days |
| **B** | 1 x AA lithium thionyl chloride (ER14505 class), 3.6 V | 2600 [estimate: the manufacturer page was not readable] | buck TPS62840 class, 90 %, 0.06 uA quiescent [published: ti.com/product/TPS62840: 60 nA, 1.8 to 6.5 V in, 750 mA out]. The cell cannot give 176 mA peaks alone: a capacitor on the cell is needed [estimate] | 274 days |
| **C** | 1 x CR123A (Li-MnO2), 3.0 V | 1500 [published: en.wikipedia.org/wiki/CR123A] | buck-boost as A | 150 days |

Usable fraction 0.8 and self-discharge 1 % a year for all [estimate]. The Energizer page lists up to 25 years of shelf life [published: energizer.com page, summarising tool].

### Every assumption

One table, each parameter once. The value column is the case `s3-idf-wake` (the S3 module on ESP-IDF, a real wake from Link, a beacon on every wake). The last column lists the other parameter files only where they differ, with their own source. Every line is a line of a file in [`design/power/`](../../design/power/README.md). Every name that `power.rs` reads, the optional ones too, is in it [measured: the names found in `power.rs` compared with the first column; none is missing].

| parameter | value (`s3-idf-wake`) | unit | source | other cases: value, source |
|---|---|---|---|---|
| `battery_mah` | 3000 | mAh | [published: en.wikipedia.org/wiki/AA_battery: Li-FeS2 AA 2700-3400 mAh at 50 mA]. Choice A: two Energizer L91 class AA cells in series (series keeps the mAh) | same |
| `battery_usable` | 0.8 | fraction | [estimate: regulator cut-off voltage, cold, ageing, pulse load] | same |
| `selfdischarge_pct_year` | 1 | % a year | [estimate] | same |
| `reg_eff` | 0.85 | fraction at 5 to 100 mA | [estimate: buck-boost class; the pair of AA cells runs from 3.6 V down to below the 3.0 V minimum of the chip, so a buck-boost is needed] | `nrf54l15`: 1.0, [estimate: no external regulator; the chip runs from the cells and its published currents at 3 V include its own converter; the supply range was not read] |
| `reg_eff_rest` | 0.75 | fraction at a 10 uA load | [estimate] | `nrf54l15`: 1.0, [estimate: as above] |
| `reg_iq_ua` | 0.1 | uA from the battery | [estimate: nanoamp buck-boost class; the buck TPS62840 is 0.06, published ti.com/product/TPS62840, but a buck cannot run from the weak end of two AA cells] | `nrf54l15`: 0, [estimate: no external regulator] |
| `rest_ua` | 7 | uA | [published: ESP32-S3 datasheet v2.2 p.68 Table 5-10: deep sleep, RTC memory on, RTC peripherals off; wake by time only] | `nrf54l15`: 2.0, [published: nordicsemi.com/Products/nRF54L15: sleep modes 0.7 to 2.9 uA at 3 V, System OFF with the global RTC 0.8 uA; 2.0 is [estimate] for System OFF with a small retained block]<br>`s3-standing-connection`: 1000, [estimate: light sleep 240 uA published (ESP32-S3 datasheet v2.2 p.68) plus the main crystal that stays on to keep a connection; the 136 kHz RC cannot keep one (ESP-IDF BLE low-power page, through a summarising fetch tool)]<br>`s3-idf-light`, `s3-idf-light-bound50`: 240, [published: ESP32-S3 datasheet v2.2 p.68 Table 5-10: light sleep, radio off]. The chip rests in light sleep and never restarts |
| `module_extra_ua` | 3 | uA | [estimate: flash power-down and leakage of a module; the module datasheet was not read] | `nrf54l15`: 1, [estimate: leakage; no external flash] |
| `sensor_rest_ua` | 0.1 | uA | [estimate: the sensor sits behind a load switch and is off between measurements] | same |
| `light_rest_ua` | 240 | uA | [published: ESP32-S3 datasheet v2.2 p.68 Table 5-10: light sleep, radio off]. Only for the break-even line | `s3-arduino`: 32900, [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, WAITI, 32.9 mA]. On the prebuilt libraries "light" is the idle task, not light sleep. Only for the break-even line<br>`nrf54l15`: 2.9, [published: nordicsemi.com/Products/nRF54L15: top of the sleep range, System ON idle]. Only for the break-even line<br>`s3-idf-light`, `s3-idf-light-bound50`: not set |
| `measure_interval_s` | 30 | s | the battery default of the parking sensor; it is a setting, written over Link with the general command setting_write | same |
| `changes_per_day` | 40 | a day | [estimate: 20 cars arrive and leave] | same |
| `heartbeat_s` | 900 | s | the battery default of the parking sensor (a decision of the design, part 5 of shape.md; not a measured value) | same |
| `wake_ms` | 100 | ms | [estimate: ROM, second stage, app start, hw start, read of the retained block; logs off] | `s3-arduino`: 250, [estimate: ROM, second stage, Arduino core start, setup(); logs on by default]<br>`nrf54l15`: 10, [estimate: reset, startup, hw start, read of the retained block; no boot loader]<br>`s3-standing-connection`: 0.5, [estimate: resume from light sleep, no restart]<br>`s3-idf-light`, `s3-idf-light-bound50`: 0.5, [estimate: resume from light sleep, no restart, no read of the retained block] |
| `wake_ma` | 40 | mA | [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 160 MHz, one core running, 39.9 mA] | `s3-arduino`: 45, [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, one core running, 51.2 mA; 160 MHz 39.9 mA]<br>`nrf54l15`: 3.0, [estimate from published: nordicsemi.com/Products/nRF54L15: 128 MHz CPU 503 CoreMark at 193 CoreMark/mA is 2.6 mA]<br>`s3-idf-light`, `s3-idf-light-bound50`: 30, [estimate] |
| `radio_init_ms` | 50 | ms | [estimate: Bluetooth controller and host start] | `s3-arduino`: 120, [estimate: the Bluedroid based BLE library; NimBLE-Arduino is faster]<br>`nrf54l15`: 20<br>`s3-standing-connection`: 0, no radio start: the connection stays<br>`s3-idf-light`, `s3-idf-light-bound50`: 0, no radio start: the Bluetooth controller stays started in light sleep (RAM is kept) |
| `radio_init_ma` | 45 | mA | [estimate: CPU running plus the radio clocks] | `nrf54l15`: 3.5, [estimate: CPU plus radio clocks] |
| `measure_ms` | 40 | ms | [estimate: echo of 4.5 m is 26 ms, plus start-up] | same |
| `cpu_ma` | 22 | mA | [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 80 MHz, WAITI, peripheral clocks off] | `s3-arduino`: 32.9, [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, WAITI, peripheral clocks off; the Arduino core default clock]<br>`nrf54l15`: 2.6, [published: nordicsemi.com/Products/nRF54L15: 503 CoreMark / 193 CoreMark/mA, derived] |
| `sensor_ma` | 2.2 | mA | [published: adafruit.com/product/4007, ultrasonic module, 2.2 mA typical, through a summarising fetch tool] | same |
| `wait_ma` | 1 | mA | [estimate: automatic light sleep with Bluetooth modem sleep; open, see power.md] | `s3-arduino`: 32.9, [published: ESP32-S3 datasheet v2.2 p.67 Table 5-9: 240 MHz, WAITI. The prebuilt libraries do not enable automatic light sleep, so a blocked loop() leaves the idle task running]<br>`nrf54l15`: 0.003, [published: nordicsemi.com/Products/nRF54L15: sleep range up to 2.9 uA; the CPU sleeps between radio bursts] |
| `beacon_bursts` | 3 | bursts per wake | [estimate] | `s3-idf-wake-on-change`: 0, no beacon on a plain wake: a wake that sees a change, and the heartbeat, open a session, and its connectable advertising carries the state (the owner's choice, see power.md)<br>`s3-standing-connection`: 0, no beacon: the open connection carries the state |
| `beacon_interval_ms` | 20 | ms | [estimate: the shortest the gateway scan sees quickly] | same |
| `beacon_burst_ms` | 2 | ms | [estimate: three advertising frequencies] | same |
| `beacon_burst_ma` | 100 | mA average over the burst | [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-8: 176 mA peak at 0 dBm] | `nrf54l15`: 4.8, [published: nordicsemi.com/Products/nRF54L15: radio TX 4.8 mA at 0 dBm, 3 V] |
| `conn_interval_ms` | 30 | ms | [estimate: chosen by the gateway] | same |
| `conn_burst_ms` | 2 | ms | [estimate] | same |
| `conn_burst_ma` | 100 | mA average over the burst | [estimate from published: ESP32-S3 datasheet v2.2 p.67 Table 5-8: 176 mA TX peak, 93 mA RX] | `nrf54l15`: 4.0, [published: nordicsemi.com/Products/nRF54L15: TX 4.8 mA, RX 3.4 mA at 3 V; 4.0 is the mean, [estimate]] |
| `link_adv_ms` | 100 | ms | [estimate: connectable advertising until the gateway scan hits and connects] | `s3-standing-connection`: 0, no advertising: the connection is open |
| `link_connect_ms` | 150 | ms | [estimate: 5 rounds of 30 ms: parameters, MTU, subscribe] | `s3-standing-connection`: 0, no connect |
| `link_handshake_ms` | 150 | ms | [estimate: 5 dependent packets of one 30 ms interval each: four HELLOs [checked: link spec.md section 8.2, last item, snapshot 60d1346], then SETUP and its ACK]. A lost HELLO adds 500 ms [checked: same section] | `s3-standing-connection`: 0, no handshake |
| `link_publish_ms` | 60 | ms | [estimate: publish and acknowledge, 2 intervals] | same |
| `link_call_ms` | 60 | ms | [estimate: the gateway writes a setting with setting_write, one call and its reply] | `s3-standing-connection`: 0, no call on a publish |
| `link_close_ms` | 60 | ms | [estimate: close and disconnect] | `s3-standing-connection`: 0, no close |
| `bound_ms` | 0 | ms | 0 = a real wake from Link (LINK-NEEDS 1); 50 = the bounded wait of development | `s3-idf-bound50`, `s3-idf-light-bound50`: 50 |
| `bound_rests` | not set (0) | 0 or 1 | optional. 1 = the 50 ms bound also cuts the rest into 50 ms pieces (the bound read as a due time); only a sensor that rests in light sleep wakes then | `s3-idf-light-bound50`: 1, 1 = the bound also cuts the rest into 50 ms pieces: a device that rests in light sleep wakes 20 times a second, a deep sleeper does not |
| `lswake_ms` | 0.5 | ms | [estimate: resume from light sleep] | `nrf54l15`: 0.1, [estimate] |
| `lswake_ma` | 30 | mA | [estimate] | `nrf54l15`: 2.6 |
| `standing_interval_ms` | not set (0) | ms | optional. 0 or missing = no standing connection | `s3-standing-connection`: 1000, the connection interval of the standing connection; [estimate: 1 s is a long interval; the gateway sets it] |

### Result

| case | file | average current | battery life | one year? |
|---|---|---|---|---|
| S3, ESP-IDF, real wake from Link, **beacon on every wake** | `s3-idf-wake` | 334.5 uA | 299 days (0.82 years) | **no** |
| S3, ESP-IDF, real wake from Link, **beacon only on a change and at the heartbeat** (the owner's choice) | `s3-idf-wake-on-change` | 224.8 uA | 445 days (1.22 years) | **yes**, by the estimate (see below) |
| S3, ESP-IDF, 50 ms bounded wait, beacon on every wake | `s3-idf-bound50` | 335.4 uA | 298 days (0.82 years) | **no** |
| S3, Arduino (prebuilt libraries), beacon on every wake | `s3-arduino` | 858.7 uA | 116 days (0.32 years) | **no** |
| nRF54L15, Zephyr, beacon on every wake | `nrf54l15` | 17.5 uA | 5714 days (15.66 years) | **yes**, by a wide margin; the cell's own shelf life, not the load, is the limit |
| (rejected) S3, standing connection, 1 s | `s3-standing-connection` | 1633.5 uA | 61 days (0.17 years) | no |

All with battery A, a 30 s measure interval, 40 changes a day, a 900 s heartbeat. The two S3 rows with a real wake differ only in `beacon_bursts` (3 or 0); whether the beacon goes out on every wake is **the owner's choice**, not settled (the section on the parking sensor). Average current at the battery, by consumer (uA):

| consumer | S3 IDF, every wake | S3 IDF, on change | S3 IDF, 50 ms | S3 Arduino | nRF54L15 |
|---|---|---|---|---|---|
| sleep: chip and module | 13.3 | 13.3 | 13.3 | 13.3 | 3.0 |
| sensor standby | 0.1 | 0.1 | 0.1 | 0.1 | 0.1 |
| wake: boot | 156.9 | 156.9 | 156.9 | 441.2 | 1.0 |
| radio start | 88.2 | 4.2 | 88.2 | 211.8 | 2.3 |
| measure | 38.0 | 38.0 | 38.0 | 55.1 | 6.4 |
| beacon | 25.6 | 0.0 | 25.6 | 93.2 | 1.0 |
| link sessions | 8.8 | 8.8 | 8.8 | 40.6 | 0.3 |
| bounded wait wake-ups | 0.0 | 0.0 | 0.9 | 0.0 | 0.0 |
| regulator quiescent | 0.1 | 0.1 | 0.1 | 0.1 | 0.0 |
| battery self-discharge | 3.4 | 3.4 | 3.4 | 3.4 | 3.4 |
| TOTAL | 334.5 | 224.8 | 335.4 | 858.7 | 17.5 |

Interval and battery (days of life; same order of cases):

| measure interval | S3 IDF, every wake | S3 IDF, on change | S3 IDF, 50 ms | S3 Arduino | nRF54L15 |
|---|---|---|---|---|---|
| 10 s | 105 | 163 | 105 | 41 | 2571 |
| 30 s | 299 | 445 | 298 | 116 | 5714 |
| 60 s | 555 | 785 | 553 | 218 | 8230 |
| 120 s | 971 | 1272 | 967 | 388 | 10552 |

| battery | S3 IDF, every wake | S3 IDF, on change | S3 IDF, 50 ms | S3 Arduino | nRF54L15 |
|---|---|---|---|---|---|
| A (3000 mAh) | 299 | 445 | 298 | 116 | 5714 |
| B (2600 mAh) | 274 | 407 | 273 | 107 | 5085 |
| C (1500 mAh) | 150 | 224 | 150 | 58 | 3167 |

### With the wake, and with the 50 ms wait

The 50 ms wait is for development only; a battery product rests on a real wake from Link (LINK-NEEDS 1). The same S3 on ESP-IDF, both ways (days of life, [estimate]):

| the sensor | with the wake from Link | with the 50 ms wait |
|---|---|---|
| rests in deep sleep, beacon on every wake (`s3-idf-wake`, `s3-idf-bound50`) | **299 days** | **298 days** |
| rests in deep sleep, beacon on a change (`s3-idf-wake-on-change`, the same with `bound_ms=50`) | **445 days** | **444 days** |
| waits in light sleep, never restarts (`s3-idf-light`, `s3-idf-light-bound50`) | **250 days** | **133 days** |

A sensor that sleeps deep and far apart is awake for about 0.25 s of every 30 s, and the 50 ms wait acts only inside that wake, so it costs 0.9 uA of 334.5 uA and the two numbers are close. A sensor that waits in light sleep is inside the wait all day: the wait wakes the chip 20 times a second (0.35 mA at the battery, more than the 0.32 mA of its own rest), so its life falls from 250 to 133 days.

**Assumed.** The light-sleep sensor keeps its Bluetooth controller started (no radio start on a wake); that is the open point of the ESP-IDF section above. Besides the cost, the wait notices a post (a data-ready line) up to 50 ms late: the second reason for LN 1.


### The three parameters that dominate

Each halved and doubled alone, on the S3 with a real wake (days of life, from 299 with a beacon on every wake and from 445 with a beacon only on a change):

| parameter | every wake: halved | every wake: doubled | on change: halved | on change: doubled |
|---|---|---|---|---|
| `measure_interval_s` (30 s) | 155 | 555 | 238 | 785 |
| `wake_ms` (100 ms): the boot | 391 | 204 | 683 | 262 |
| `radio_init_ms` (50 ms): the radio start | 344 | 237 | 449 | 437 |

(The battery capacity, the usable fraction and the regulator efficiency scale the result and are not counted.) Next come `measure_ms` (317 and 269 days, every wake) and the number of beacon bursts (311 and 278). The sleep current of the chip is not among the big ones: 13.3 uA of 334.5. With a beacon only on a change the boot is 70 % of the current, so `wake_ms` decides that case.

### Is a year reachable on the S3?

**Not with a beacon on every wake.** With a 30 s interval the estimate gives 299 days, 0.82 years. The prebuilt Arduino libraries give 116 days. The estimate is made of [estimate] numbers: the two largest, `wake_ms` and `radio_init_ms`, are guesses within a factor of two, and the result moves between 204 and 391 days with the first alone.

**With a beacon only on a change and at the heartbeat, yes, by the estimate:** 445 days, 1.22 years. The margin is thin against the boot time: that case keeps a year while `wake_ms` stays below about 130 ms (100 ms is the guess), and falls to 262 days at 200 ms; it keeps a year down to a 24 s interval. Only a measurement on a module decides. The choice between the two is the owner's (the parking sensor section).

**What would reach a year on the S3** (each alone, from the case with a beacon on every wake; days):

| change | days |
|---|---|
| a beacon only on a change and at the heartbeat: no radio start on a plain wake (`beacon_bursts=0`) | 445 |
| a 45 s interval instead of 30 s | 432 |
| a 60 s interval | 555 |
| a faster boot (50 ms) and radio start (30 ms) | 453 |
| both: no beacon on a plain wake, fast boot | 691 |

The first row is the on-change case, and it changes what the gateway sees: an unchanged bay is heard with the heartbeat, not with each measurement. The Arduino build with the same change gives 177 days: it needs `menuconfig` (automatic light sleep), a faster boot, or a longer interval. What does **not** help: a bigger deep-sleep saving (the sleep is 4 % of the current); and a standing connection (rejected).

**The nRF54L15** is the chip that reaches a year with room: 5714 days in the model, 17.5 uA, 19 times less than the S3. Its boot and radio start are cheap (10 ms at 3 mA, 20 ms at 3.5 mA [estimate]) and its radio takes 4.8 mA at 0 dBm against 176 mA [published: nordicsemi.com/Products/nRF54L15, summarising tool; DS3 p.67]. With the sensor at 20 mA it still gives 2051 days, with a 60 s measure interval 3599 days. Its numbers are mostly [estimate]; the supply range and the current tables of the datasheet were not read (the Nordic documentation page did not return its tables). Link has no board for it (it has `nrf52840dk`) [checked: LN 7], so using it is a Link task first. The ESP32-C6 does not help: its deep sleep is also 7 uA and its light sleep 180 uA [checked: DS6 p.68 Table 5-11].

## Open

- **Open:** whether an enabled Bluetooth controller lets automatic light sleep begin on the S3 (the hold `ESP_PM_NO_LIGHT_SLEEP`), see ESP-IDF above. 250 days if it does (hold kept) in the every-wake case, 407 in the on-change case.
- **Open:** the prebuilt Arduino libraries give no automatic light sleep. The decision "light sleep whenever it waits" holds only for ESP-IDF and for Arduino built as an ESP-IDF component.
- **Open:** the Pico's light sleep is milliamps and its tickless idle is not working; the Pico is not modelled.
- **Open:** every current and time except those marked [published] is an estimate, and the published ones are for the chip, not for a module or a board. The boot time (100 ms) and the radio start (50 ms) are the two that matter most.
- **Open:** time across deep sleep: the clock offset depends on the accuracy of the RTC clock, which was not read [assumed]. A sensor that wakes by time every 30 s drifts the way that clock does.
- **Open (the owner):** a beacon on every wake or only on a change and at the heartbeat: 299 or 445 days on the S3 [estimate]. Both are shown; this part does not choose.
- Settled by the lead (rulings of 27 December 2026): the latency bound is not a due time; an open Link session holds deep sleep; `deep_sleep_min_ms` is a build value per chip; the retained block is at most 512 bytes and holds the six pieces of decision 4. The last log lines are not kept in the retained block now (a later option).
- **Open:** the back-off after a wait with no session is designed and not shown: the sketch asks at every wake. Its values (60 s, doubling to the heartbeat) and the keys `link_backoff_s` and `link_backoff_max_s` are [assumed] and proposed.
- **Open:** sent is not delivered. A report lost in a closing session is repaired by the next one, at the latest one heartbeat later; a topic with an acknowledgement is asked of Link (LINK-NEEDS 12) and not tried.
- **Open:** the cost of one session and of starting and stopping the transport on demand (`link_wait_s` 5 s, `link_quiet_ms` 300 ms, the 580 ms of the estimate) are estimates and assumed values; nothing was measured on a radio (LINK-NEEDS 13). The retained block of 512 bytes is an estimate of the need; the sketch measured 240 on this computer, without the clock offset, the crash record and the fault counters.

## Not checked

- Nothing ran on a board. No current, boot time or wake time was measured.
- The ESP32-S3 module datasheets, the dev board schematics, the Nordic nRF54L15 datasheet tables (only the product page figures), the battery manufacturers' pages (Energizer and Saft pages gave no capacity; Saft's certificate failed), the regulator TPS63900 class (not read).
- The ESP-IDF pages read were version 5.5 through a summarising tool; QH read 6.1. The RTC-clock accuracy, `gpio_hold` pages, and the Pico 2 W Bluetooth in sleep were not read.
- Link's Bluetooth transport was not read for the real number of dependent packets in a handshake; the five are from SPEC (four HELLOs, then SETUP and its ACK).
