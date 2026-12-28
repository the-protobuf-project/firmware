# Safety and faults: parts 9 and 11

**Status:** draft, step 3 (Depth). Parts 9 and 11 of the design. Parts 1 to 6 are in [shape.md](shape.md), part 10 (power) is in [power.md](power.md), and [design.md](../design.md) is the index. The pico store (the open point of part 2) is in [pico-store.md](pico-store.md). The first draft was changed to agree with the lead's rulings of 27 December: strapping pins as inputs, the refusal statuses, the hold-expiry counter, the log lines in the retained block.

**Nothing here has run on a board.** "Compiled" is not "tested". "Ran on this computer" is not "ran on a board". This file has no code of its own: it is design.

**What was read.** Link as two read-only snapshots: link at `60d1346` (short name lk:) and runtime-cpp at `ae96e81` (rt:). Parts 2, 3 and 4 of shape.md. The notes of step 2 (QH = `docs/notes/Q-hardware.md`). The Pico SDK 2.3.1 (SDK = `src/rp2_common`, `src/rp2350` and `src/boards` of it) and FreeRTOS-Kernel V11.3.3 (FRK) on this computer. Zephyr 4.5.1 headers (ZI). Vendor pages, read through a summarising fetch tool, so a quote is the tool's reading of the page:

| short | page |
|---|---|
| IDF | https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32s3/ (api-reference/peripherals/gpio.html, api-reference/system/sleep_modes.html, api-reference/system/wdts.html, api-guides/bootloader.html, api-guides/memory-types.html) |
| HDG | https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32s3/schematic-checklist.html |
| TP | https://docs.espressif.com/projects/esp-techpedia/en/latest/esp-friends/advanced-development/performance/reduce-boot-time.html |

Marks are those of design.md ("How to read the marks"). A decision has no mark.

**Words** (they are in the Names table of design.md). "Hold time": the time an output may stay away from its safe value without a new write. "Pad hold": the chip feature of ESP32 that latches a pad's level (`gpio_hold_en`). The two are never shortened to "hold". "Fault counters": ours; Link's own event counters are another thing [checked: rt:link/platforms/boards/pico2w/tpp_link.cmake:35, option `TPP_LINK_COUNTERS`].

---

## 9. Pins and safety

**Decision.**

1. **Three lists.** The board's pin table says which pins may be used at all. The wiring in `firmware.yaml` says which pins the project uses. The general pin commands reach wired pins only.
2. **Refused for ever, by the board's table:** flash, PSRAM, USB, Link's own UART pins, and on the Pico 2 W the radio's pins. No wiring and no command can reach them. **A strapping (boot) pin** is refused as an output and for every command, and the wiring may name it as an **input only**: a button on GPIO0 is allowed, read by the application, never reached by a command.
3. **Every wired output has a safe value.** An output marked "needs the link" has also a hold time limit `max_hold_ms`.
4. **`pins: open` is for development.** The pin commands then reach any pin the board's table allows (a strapping pin never, see 2). A release build (`fw build --release`, part 15) refuses it.
5. **A refused pin gets an error, never silence.** The Link status is PERMISSION_DENIED (7) or OUT_OF_RANGE (11). Link has no name for either; the device sends the number with a cast until Link names them (LINK-NEEDS entry 5).
6. **Checked twice.** `firmware.yaml` is checked when building. The same table is checked again on the device.
7. **Hardware first.** Before our code runs a pin is what the chip and the board make it. The safe state of anything that matters is made by a pull resistor on the board, and the safe value in the wiring must be the same level. The build check enforces it.
8. **Hold time** (built in part, see "What is built" below). An output marked "needs the link" is written with a time. Without a new write it returns to safe when the time ends, whether the link is up or not.
9. **Link lost.** Part 4 stays as it is: PING and `safe_after`. The hold time is added beside them.
10. **A load that moves or heats needs a hardware interlock.** Firmware is not the safety device.

### The three lists

| list | says | who writes it | who reads it | default |
|---|---|---|---|---|
| **board's pin table** | which pins exist, which are refused and why, what each pin does at reset (pull), which can do ADC, PWM, wake | us, one per board: `boards/NAME/pins.yaml` in the capability `firmware` of runtime-cpp (part 15) | build check; compiled into the device | none: a pin missing from it does not exist |
| **wiring** (`firmware.yaml`) | which pins the project uses, their role, each output's safe value, the external pull, "needs the link", `max_hold_ms` | the owner | build check; compiled into the device | a pin not named is not wired |
| **general pin commands** | read, write, mode of a pin | the host | the device | reach wired pins only. With `pins: open`: any pin the board's table allows |

Wiring row, as proposed (Blink's row has `part`, `pin`, `safe` [checked: EX:firmware.yaml:10-13]; the other keys are new):

```yaml
wiring:
  heater_relay:
    part: output
    pin: 5
    active: high         # high level switches the load on (default)
    safe: off            # so the safe level is low
    external_pull: down  # the resistor on the board; must be the safe level
    needs_link: true
    max_hold_ms: 10000   # the longest hold time a write may ask for
```

**What the board's table refuses** (the exact S3 board is not known, so the rows are for the chip and the usual modules; a board's own table narrows them):

| chip | refused pins | why | mark |
|---|---|---|---|
| ESP32-S3 | 26 to 32 | SPI flash and PSRAM | [published: IDF gpio.html: GPIO26 to 32 are usually taken by the SPI flash and the PSRAM] |
| ESP32-S3 | 33 to 37 | octal flash or PSRAM, on modules that have it; free on a module with quad flash | [published: IDF gpio.html: with octal flash or PSRAM, GPIO33 to 37 are its upper data lines and strobe] |
| ESP32-S3 | 19, 20 | USB-JTAG; used as GPIO it disables USB-JTAG | [published: IDF gpio.html] |
| ESP32-S3 | 0, 3, 45, 46 | strapping pins: boot mode (0, 46), VDD_SPI voltage (45), 3 is named a strapping pin and the page does not say what it selects. **Input only:** the wiring may name one as an input (a button), no output and no command may | [published: HDG; IDF gpio.html] |
| ESP32-S3 | 43, 44 | the console UART0: ROM log and bootloader log | [checked: rt:link/platforms/boards/esp32s3/board_config.h: UART0_TX 43, UART0_RX 44]; [published: HDG, U0TXD and U0RXD pulled up at reset] |
| ESP32-S3 | the pins of Link's UARTs | Link opens them. Defaults: UART1 17 and 18, UART2 15 and 16 | [checked: rt:link/platforms/boards/esp32s3/board_config.h]. The build check reads them from the same `firmware.yaml` (`transports`), not from a copy |
| RP2350 on the Pico 2 W | 23, 24, 25, 29 | the radio (CYW43): power, data, chip select, clock. 29 is also VSYS for the ADC | [checked: SDK src/boards/include/boards/pico2_w.h:129-155: `CYW43_DEFAULT_PIN_WL_REG_ON 23`, `..._DATA_OUT 24`, `..._CS 25`, `..._CLOCK 29`; :105-115] |
| RP2350 | the debug pads SWCLK, SWD | not user pins | [checked: SDK pads_bank0.h, pads SWCLK and SWD exist beside GPIO0 to 47] |
| RP2350 | the pins of Link's UART and of stdio | Link's default is uart1 on GP4 and GP5; the SDK console is uart0 | [checked: rt:link/platforms/boards/pico2w/board_config.h; SDK stdio_uart.c:25-44] |
| RP2350 | boot pins | none in bank 0: the boot-select input is on the QSPI chip-select pad, not on a GPIO | [assumed: from memory of the Pico documents, not read] |

The wake pins and RTC capability of a pin are columns of the same table (S3: RTC pads are GPIO 0 to 21 [checked: QH row 2, from IDF sleep_modes.html]).

**Strapping pins as inputs (decided).** A button on GPIO0 is common on boards, and reading it after boot is harmless. So the wiring may name a strapping pin as an **input**, and nothing may drive it: the build check refuses a strapping pin wired as an output or as PWM, and the device table has the pin in the mask of pins that no command reaches. The pin is read by the application (a part), never by `pin_read`, `pin_setup` or `pin_watch`. What the pin does at reset is the board's business: the button must not be held at reset.

### What a refusal looks like

Link's status numbers are those of google.rpc.Code [checked: lk:docs/spec.md:573]. A handler may answer any of 0 to 16 [checked: rt:link/include/tpp/link/functions.h:84; rt:link/include/tpp/link/cpp/status.hpp:84]. Link produces only 1, 2, 3, 4, 8, 9, 12, 13 and 14 itself, and gives them its own meaning, so 3 means a message that is too large or malformed, and 9 means a NOT_OPEN answer [checked: rt:link/include/tpp/link/codes.h:102-121]. The device keeps those meanings and uses two that Link never produces.

| case | Link status | log entry |
|---|---|---|
| the pin number is not on the chip | OUT_OF_RANGE (11) | `PIN_REFUSED pin, reason=range` |
| refused by the board's table | PERMISSION_DENIED (7) | `reason=board` (flash, PSRAM, USB, boot, Link's UART or the radio: one code each) |
| not wired, and `pins: wired` | PERMISSION_DENIED (7) | `reason=not_wired` |
| wired, and the request does not fit its role (a write to an input, ADC on a pin with no ADC) | PERMISSION_DENIED (7) | `reason=role` |
| "needs the link" output: hold time missing, 0 or above `max_hold_ms` | OUT_OF_RANGE (11) | `reason=hold` |
| the life state serves no pin commands (part 4: Boot, Unclaimed, Updating, Safe) | UNIMPLEMENTED (12), which Link itself gives when no handler is installed [checked: shape.md part 5, test `BlankAppAnswersUnimplementedToSwitchLed`] | none |

The reason is not in the Link reply. The C function `tpp_link_reply` can carry detail bytes with a status other than OK [checked: rt:link/include/tpp/link/functions.h:84]. The C++ reply cannot: `fail(Rpc)` has "no detail" [checked: rt:link/include/tpp/link/cpp/call.hpp:100-104]. So the reason is in the log ring (part 11) and in the pin list that the device service gives (part 7).

**Link's C++ names (decided).** The enum `Rpc` has names only for the statuses Link produces [checked: rt:link/include/tpp/link/cpp/status.hpp:85-96]. The device sends 7 and 11 with `static_cast<Rpc>(7)` and `static_cast<Rpc>(11)`: `fail` takes the cast and passes it on [checked: call.hpp:104]. The cast was not compiled here. Names for 5, 7, 11 and 16, and a place for the reason, are asked of Link (LINK-NEEDS entry 5); when they exist the casts go.

### Checked twice

**When building** (`fw check` of part 15, which uses the reader of `firmware.yaml` that the plugin of part 14 shares; today nothing reads `firmware.yaml` [checked: shape.md part 5, "What is generated"]). Errors, each with the pin and the reason:

1. A wired pin that the board's table does not allow, or refuses. A strapping pin wired as anything but an input.
2. A pin wired twice (a bus may share its pins).
3. An output with no `safe`.
4. A pin of Link's UART in `transports` wired as something else.
5. An output with `needs_link` and no `max_hold_ms`, or no `external_pull`, or an `external_pull` that is not its safe level.
6. Wake pins of mixed levels, or not RTC pads (part 2).
7. `pins: open` in a release build (`fw build --release`, part 15).

A warning: any other output with no `external_pull`. The warning is the rule of this part in small: the safe state is made in hardware.

**On the device.** The build compiles the same table into the device: a mask of refused pins (64 bits are enough: the RP2350B has 48 GPIO pads [checked: SDK pads_bank0.h], and the S3's pin numbers stay below 49 [assumed: from memory]), a mask of wired pins, and a row for each wired pin: role, safe level, `needs_link`, `max_hold_ms` [estimate: 8 bytes a row]. Every pin command and every application write goes through it. Why twice: the build check can be skipped or be wrong (an older tool), and a command comes from a peer that Link does not authenticate (below). The device table has the refusals even if `firmware.yaml` said something else.

### Before our code runs

A pin is what the chip and the board make it until Boot's first act. Boot's first act is to put every wired pin at its safe value (part 4). Where that act sits in time, and what the pin does before it:

| | ESP32-S3 | RP2350 |
|---|---|---|
| reset state of a pad | The "At Reset" column of the pin table: GPIO0 weak pull-up. GPIO45 and 46 weak pull-down. GPIO43 and 44 (UART0) weak pull-up. The flash pins weak pull-up. GPIO1 to 3 input enabled, no pull. For the other GPIOs the table lists nothing, so no pull [published: HDG, "IO Pin Default Configuration"]. A blank is read as "no pull" [assumed]. | Every one of the 48 GPIO pads has the reset value 0x116: isolation on, input off, pull-down on, pull-up off. SWCLK and SWD have 0x5a [checked: SDK pads_bank0.h:32-90 for GPIO0] [measured: `rg -o "PADS_BANK0_GPIO[0-9]+_RESET  _u\(0x[0-9a-f]+\)"` on that header: 48 lines, all 0x00000116; `rg "PADS_BANK0_SWCLK_RESET"` and the same for SWD: 0x5a] |
| what that means | Most pads float. A load on such a pad sees whatever the board's resistor gives. | The register description says the isolation is to be removed once software has configured the pad [checked: pads_bank0.h:34-36]. The SDK clears the bit in `gpio_set_function` [checked: SDK hardware_gpio/gpio.c:49-51]. Until then the weak pull-down is the only thing on the pin. |
| strength of that pull | Not found. | 36 to 113 kΩ at 3.3 V, from a hardware review that cites the datasheet [assumed: second hand, datasheet not read]. |
| glitches | At power-up a low-level glitch of about 60 µs on GPIO1 to 14, 17 and 18. GPIO19 and 20: two high-level glitches of about 60 µs each. A note gives 3.2 ms and 2 ms for the glitch period and the delay, and the reading of which belongs to which pin is the fetch tool's [published: HDG, "Power-Up Glitches on Pins"]. | None found. A known fault: an input with the internal pull-down can latch high (RP2350-E9) [published: arduino-pico rp2350 page, QH row 2]. |
| strapping or boot read | Strapping pins are read after CHIP_PU is high, for at least 3 ms (tH) [published: HDG]. | Not applicable (see the table above). |
| time until Boot's first act | The ESP-IDF 5.2.1 start-up, power on to `app_main`, on an S3: 318.8 ms at 80 MHz [published: TP]. With bootloader and ROM log off, image check skipped, QIO at 80 MHz: 26.9 ms. That needs eFuse burns, which are irreversible, and we never touch eFuses [published: TP; the rule is the firmware prompt's]. So plan on **100 to 320 ms** [estimate]. | The oscillator wait is 6 ms by default (`PICO_XOSC_STARTUP_DELAY_MULTIPLIER 6`, "from 1 ms") [checked: SDK hardware_xosc/include/hardware/xosc.h:19-21]. Boot ROM, flash boot and SDK start-up come on top. No number was read: plan on **10 to 50 ms** [estimate]. |
| where Boot's first act runs | At the start of `app_main`. A hook inside the second stage bootloader could run earlier; the hook API was not read [published: IDF bootloader.html names hooks only]. Not used in the first build. | At the start of `main`, before the scheduler and before the radio starts. |

**The rule.** For anything that matters the pin must be at its safe level through the whole table above, with no help from firmware. That is a resistor on the board to the safe level, and the wiring says which (`external_pull`). The build check compares it with `safe` and with `active`. Two cases to remember:

- An output that is "on" when high: pull-down. The low glitches of the S3 are harmless. The RP2350's own pull-down is the same level, and still the board should have its own resistor, because the internal one is weak and has an erratum.
- An output that is "on" when low (`active: low`, safe is high): pull-up. The S3's 60 µs low glitch **switches it on for 60 µs**. The pull-up cannot help; the load needs a filter or an interlock. The build check warns for this case on an S3 pin that has such a glitch.

**In the order of Boot.** Write the level first, then enable the output, never the reverse. On the RP2350: `gpio_put`, then `gpio_set_dir`, then `gpio_set_function` (that clears the isolation) [checked: SDK gpio.c:49-51 for the last]. Whether the S3 allows the same order with `gpio_set_level` before the direction is [assumed].

### An output with a hold time

**What is built (28 December 2026).** `max_hold_ms` of the wiring is in the wiring table and the device enforces it: without a new write of the application for that long, an output that is away from its safe level goes there. It does not matter whether the link is up, in which life state the device is, or whether the alarm table is full (the runner looks at the outputs in every round and uses no alarm). It holds for every output that has the key, with or without `needs_link`, in C++ and in C. A repeated write of the same value starts the time again; a refused write does not. For a `Glow` on an RGB LED the write is the call of `to()` or `breathe()`, not its frames. When the chip refuses the safe level, the runner tries again every second. The first run on a simulated chip was on this day; it has not run on a board. **Not built:** a time for each write (`hold_ms` in a command and in the application function), the count of hold expiries, the log entry, the health bit, `output_safe(pin)`, and the BAD_STATE for a write outside Running. The list below is the design; where the two differ, this paragraph is what the code does.

An output marked "needs the link" is written with a time.

- The command and the application function both carry `hold_ms`: 1 to `max_hold_ms` for a write that takes the output **away** from safe. A write to the safe level needs none.
- The runner keeps `expires_at` for each such output and one alarm for the earliest. At expiry the runner writes the safe level, adds one to the count of hold expiries (part 11), writes a log entry, and sets the health bit "outputs forced safe" (below). The application is told if it has an `output_safe(pin)` function.
- To keep a load on, the controlling program writes again before the time ends: at a third of the hold time or sooner [estimate].
- Hold time and part 4 work together. The output goes safe at the first of: the hold time ends, or the link is lost and `safe_after` passes. Part 4's PING stays for the second.
- **What the hold time covers that PING does not.** A PING is answered by Link, not by the controlling program. A program that hangs or is stopped, with its link open, still gets its PINGs answered. Only the hold time stops the load then. That is the reason for it.
- **Writes outside Running** are not served (table above): part 4 keeps these outputs safe in LinkWait, Updating and Safe. A write by the application in those states is refused with Link's code BAD_STATE [checked: rt:link/include/tpp/link/codes.h:33-62, list in shape.md part 2] and a log entry.
- **Accuracy.** The expiry is an alarm of the runner, so it is as late as the pass it waits for. Worst lateness: the longest handler [assumed: 10 ms guide, part 3] plus, on the Pico, a store write that stops the processor for up to about 0.5 s (see pico-store.md) plus any clock slip. Do not use a hold time under 1 s as a safety bound [decision, from the numbers]. A bound shorter than that is the interlock's job.
- **Battery.** The alarm exists only while an output is away from safe, as for PING. A device that sleeps wakes for it.
- **An open pin** (`pins: open`) has no wiring and so no safe value. Its safe state is the board's reset state: input with the pull of the board's table. Every write that takes it away from that state needs `hold_ms`, at most 60 s [assumed], and after it the pin goes back to an input. So even development use cannot leave a pin driven for ever.

### When the link is lost

| what fails | what stops the load | after how long |
|---|---|---|
| The controlling program hangs; Link is open and PINGs are answered | the hold time | at most `hold_ms`, plus lateness |
| The cable or radio is gone | Link's retries run out, `Lost`, then `safe_after`; or the hold time, whichever is first | PING period + 12.4 s + `safe_after` = 2.5 s + 12.4 s + 5 s = 19.9 s with the first values of part 4 [estimate: arithmetic on part 4's numbers; Link's retry time: checked, lk:docs/spec.md:461] |
| The device software hangs | the watchdog restarts the chip; the pull resistor holds the safe level at once; Boot makes it safe | the watchdog time (8 s as a first value, part 11) + boot time |
| The device restarts for any reason | the pull resistor | at once |
| The load's own supply is cut | nothing needed | |
| The program on the device writes a wrong level | nothing in firmware | needs the interlock |

### Deep sleep and restart: what holds a level

| situation | ESP32-S3 | RP2350 |
|---|---|---|
| light sleep, wait for interrupt | CPU and RAM stay. A level set before stays [assumed: the page says that digital peripherals keep their internal state in light sleep, IDF sleep_modes.html]. PWM (LEDC) stops unless it is set to keep alive [checked: QH row 4]. | Sleep keeps the pads [assumed]. PWM stops where its clock is gated [assumed]. |
| deep sleep | The chip restarts on wake. A digital pad loses its level unless the **pad hold** is on: for an RTC pad (GPIO 0 to 21) `rtc_gpio_hold_en`; for the others `gpio_hold_en` and `gpio_deep_sleep_hold_en` [published: IDF gpio.html, sleep_modes.html; the pages do not agree on the names, and the tool's reading is not final]. USB pads cannot be held low after a wake [published: IDF gpio.html]. | Dormant: not a reset, the pads are not stated to change [assumed]; the clocks stop, so PWM freezes at the level of that instant [assumed]. Pstate: the program restarts and all non-persistent data is lost [checked: SDK pico_low_power/include/pico/low_power.h:45-50]; the state of the pads is not stated there [assumed: back to the reset state]. |
| the SDK helper for low leakage | not applicable | `low_power_set_pins_low_leakage_exclude_mask` turns pulls and inputs off and makes every pin an input [checked: low_power.h:135-145]. It would float an output. The exclude mask must name every wired output. |
| restart (software, panic, watchdog, brown-out) | The pad goes back to the reset row of the table above. A pad hold does not survive the ROM boot: the warning of `gpio_force_hold_all` says that the ROM boot cancels the hold state of all pads [published: IDF gpio.html; the tool's reading]. What a pin does after `esp_restart` before the ROM runs is not in what was read, and `esp_restart` does not reset all peripherals [checked: QH row 10]: [assumed: unknown]. | Back to 0x116 for every pad: input off, isolated, pull-down [checked: pads_bank0.h reset values]. That a watchdog reset restores the pad bank is [assumed]. |

Rules that follow:

- **Before any deep sleep** (and dormant, and Pstate) the runner writes every wired output to its safe value, then turns on the pad hold (ESP) or lists the outputs in the exclude mask (RP2350). Only then does it sleep.
- **After a wake**, Boot sets the mode **and** the level first, then releases the pad hold. The page warns that releasing first lets a pin held high fall low if it is still in its default input mode [published: IDF gpio.html].
- **Never depend on the pad hold** across a restart. It is for the chip's sleep. The restart case is the pull resistor's.
- A needs-the-link output away from safe keeps the chip out of deep sleep (keep awake), so the load is not left to a restart.

**Open (pad hold and the ROM).** The one sentence about the ROM is about `gpio_force_hold_all`. Whether a hold set for a deep sleep survives the ROM boot that follows the wake is not settled by what was read. The rules above do not need the answer: Boot sets the level before the release, and the pull resistor is there.

**Open (RP2350 pads in dormant and Pstate).** The SDK text says nothing on the pads. Not found in what was read.

### What Link cannot promise

For anything that moves or heats, the facts about Link today:

| the fact | where it comes from |
|---|---|
| **No bound on delivery time.** A message may be retried for up to 12.4 s (14 s when both ends are RELIABLE) before the session is lost. A command can arrive late, after the host gave up. The hold time bounds how long it acts, not when it starts. | [checked: lk:docs/spec.md:461] |
| **No keep-alive.** A dead peer is found by retry exhaustion or an application PING. | [checked: lk:docs/spec.md:463] |
| **A PING shows that Link is alive, not that the controlling program is.** | [checked: lk:docs/spec.md:717: a PING is answered by Link with a final ACK] |
| **No proof of who the peer is.** Without Link's protected session Link has no confidentiality, no authentication and no replay protection and relies on the transport. | [checked: lk:docs/spec.md:806; lk:README.md:86-89] |
| **No encryption in any runtime today.** The spec defines it; no runtime implements it. The Bluetooth option `encrypted` only makes the characteristics require an encrypted link; it has no option for bonding, passkey or secure-connections-only. | [checked: lk:README.md:86-89; rt:link/drivers/bluetooth/bluetooth.hpp:22-24; lk:docs/api.md:1799-1802] |
| **A restart at any moment.** A restart is a new session. Open calls end UNAVAILABLE. Link never sends a request again in a new session, but a program that retries after UNAVAILABLE can run a command twice. | [checked: lk:docs/spec.md:577-581] |
| **A command may run zero or one time when the answer is lost.** | [checked: lk:docs/spec.md:580] |

**The rule, in plain words.** A load that moves or heats needs a hardware interlock. Firmware is not the safety device. The interlock acts without the processor: a limit switch or an emergency stop in series with the enable of the power stage; a thermal fuse or a thermostat in the heater's own circuit; a hardware dead-man circuit that drops the load unless something keeps re-arming it. [assumed: these are common practice, named as examples; no standard was read.] The firmware's parts of this design (safe values, hold time, `safe_after`, watchdog) lower the chance of harm. They do not replace the interlock. A product that moves or heats and has none is not covered by this design.

**Rejected.** Every pin reachable by command by default.

**Why.** The link has no authentication today. A device with every pin reachable is a remote GPIO for anyone who can open the link. One mistyped pin number would then toggle a flash pin, a strapping pin or the radio's. With three lists the worst a peer can do is limited to what the owner wired, and a wired output has a safe value, a hold time and a pull resistor. The cost is one more thing to write (the wiring), which the owner writes anyway for parts. `pins: open` gives the freedom back for development, in the open and not in a release.

**Open (summary of part 9).** Pad hold across the ROM. RP2350 pads in dormant and Pstate. Whether the quiet 5 s of `safe_after` is right for a given load (a first value, part 4). Settled and no longer open: strapping pins as inputs (decision 2), the C++ names of 7 and 11 (LINK-NEEDS entry 5), the place of the board's pin table and the mark of a release build (part 15).

---
## 11. When things go wrong

**Decision.**

1. **The watchdog guards handlers, not sleep.** The runner arms it for a pass (the handlers that are due) and disarms it before the wait. A wait longer than a watchdog can count is then no problem.
2. **A crash record:** a small fixed struct, one of the pieces of the retained block (at most 512 bytes in all; the pieces are in [power.md](power.md), decision 4). It is copied to the store at the next Boot.
3. **Fault counters** are the other piece of it, kept in the retained block, and copied to the store when a crash is saved.
4. **After a restart the device reports once**, on the first open link: reset reason, crash count and the record.
5. **A bounded log ring in RAM**, read by a command.
6. **Health is one byte in the beacon,** so a device that cannot be reached by cable or by Link still shows a fault.
7. **Safe state stays reachable.**

### The watchdog, framework by framework

What each framework's watchdog does, and what the runner does about it. The maxima are those of QH row 11.

| | what it is | light sleep | deep sleep | longest wait it allows | what the runner does |
|---|---|---|---|---|---|
| **ESP-IDF** | The task watchdog: tasks subscribe and must call `esp_task_wdt_reset`. By default it watches the idle tasks and, on expiry, prints a warning and goes on, unless `CONFIG_ESP_TASK_WDT_PANIC` is set [published: IDF wdts.html]. The interrupt watchdog panics [published: same]. A separate RTC watchdog covers boot until the user's `main` and is then off by default [published: same; IDF bootloader.html: 9 s, `CONFIG_BOOTLOADER_WDT_TIME_MS`]. | The page does not describe it [published: IDF wdts.html: the tool found no description of it for light or deep sleep]. | The chip restarts at the wake; nothing of the watchdog is kept [assumed: a restart]. | The page gives no minimum or maximum [published: same]. The default is `CONFIG_ESP_TASK_WDT_TIMEOUT_S` (value not given there). | The build sets the panic option (part 2). The runner task subscribes (`esp_task_wdt_add`) when a pass starts, resets at each handler, and unsubscribes (`esp_task_wdt_delete`) before the wait. Boot subscribes too, because a store mount can take long: NVS init takes 0.5 s per 1000 keys [checked: QH row 8]. |
| **arduino-esp32** | The same calls. The library builder sets the panic option; `loopTask` is not subscribed [checked: QH row 11, from the library builder configs and `main.cpp` 4.0.0]. | No automatic light sleep in the prebuilt libraries, so a blocked `loop()` leaves the idle task running [checked: QH answer b; the shipped sdkconfig was not read]. | As ESP-IDF. | As ESP-IDF. | The runner subscribes `loopTask` itself, per pass, as for ESP-IDF. |
| **arduino-pico** | `rp2040.wdt_begin(ms)`, at most 8300 ms. **Cannot be disabled once started** [published: arduino-pico rp2040.html, QH row 11]. | Not found. | Dormant stops the clock; whether the watchdog counts is not found. | 8.3 s. | A build that cannot disarm cuts every wait into slices of half the timeout (4 s) and feeds between them. That wakes a sleeping device about every 4 s [estimate: 1 / 4 s]. A battery build on arduino-pico is not designed here (part 10). |
| **Pico SDK + FreeRTOS** | The hardware watchdog. Expiry reboots. `watchdog_enable` sets scratch register 4. Maximum 8388 ms on the RP2040, 16777 ms on the RP2350 [checked: SDK hardware_watchdog/include/hardware/watchdog.h:78-86]. `watchdog_disable` exists [checked: watchdog.h:100]. There is no task watchdog in the SDK or in FreeRTOS [assumed: QH row 11]. | Not found. | Dormant stops the oscillators; the RP2350 keeps `clk_ref` running from the low-power oscillator to run its wake-up counter [checked: SDK pico_low_power/include/pico/low_power.h:68-69]. Whether the watchdog counts then is not found. In Pstate the program restarts [checked: :45-50]. | 16.7 s (RP2350). | `watchdog_enable(wd_ms)` at the start of a pass, `watchdog_update` at each handler, `watchdog_disable` before the wait. `wd_ms` is a build option: 8000 as a first value [assumed], at most the maximum. |
| **Zephyr** (paper) | A hardware watchdog with the option `WDT_OPT_PAUSE_IN_SLEEP`, which pauses it while the CPU sleeps [checked: ZI/drivers/watchdog.h:40-41]. The task watchdog sits on top of it [checked: QH row 11]. | Paused by the option. | Chip dependent (part 2). | Chip dependent. | As the Pico: arm per pass. The option gives a second safety net while the chip sleeps. |

**What the runner does, in one rule.** Never leave the watchdog armed across the wait. The ESP-IDF page does not say what the task watchdog does across light sleep, the Pico SDK text does not say what the hardware watchdog does in dormant, and the maxima are far shorter than a battery device's waits (minutes). With the watchdog off during the wait, none of these answers is needed.

What the rule costs: a handler that hangs is caught after `wd_ms`, not at once. A hang **inside the wait** is not caught (the runner's wait always has an end: the next alarm or Link's deadline, and "only something from outside" when nothing is due, part 3). A lost wake is the OS port's problem and Link's (LINK-NEEDS entry 1).

Each handler is fed before it runs. A handler that legitimately takes long (a store write of up to about 0.5 s on the Pico, a long erase of the update service) feeds the watchdog between its pieces.

**Open (task watchdog and automatic light sleep).** If a build sleeps in automatic light sleep, the idle-task check of the task watchdog may count the sleep as a hang. The page does not say. The first build avoids it by turning off the idle check in battery builds (`CONFIG_ESP_TASK_WDT_CHECK_IDLE_TASK_CPU0` and `..._CPU1`, both on by default [published: IDF wdts.html]); the runner's own subscription then does the guarding. Not tested.

### The crash record

A fixed struct of 32 bytes [estimate], a piece of the retained block (`tpp_hw_retained`, part 2; 512 bytes at most in all, with the pieces of part 10). The runner writes the fields below as it goes. At the next Boot, if the reset reason was a crash, the record is copied to the store (key "last crash") and the retained copy is cleared.

| field | size | what |
|---|---|---|
| `magic` | 4 | marks the struct; random RAM after a power-on fails the check |
| `version` | 1 | of this struct, 1 |
| `reset_reason` | 1 | from `tpp_hw_reset_reason`, **written by Boot from the chip's register**, not by the crashed code |
| `life_state` | 1 | 0 to 7, the state of part 4 at the last pass |
| `running_kind` | 1 | 0 none, 1 method, 2 alarm, 3 part, 4 Link pump, 5 store, 6 Boot |
| `running_id` | 2 | the method id (Link ids are 32 to 16383 [checked: rt:link/include/tpp/link/codes.h:96; rt:link/include/tpp/link/cpp/base_table.hpp:29]), the alarm number, or the part's row in the wiring |
| `flags` | 2 | bit 0: this record was complete when the crash came |
| `uptime_s` | 4 | seconds since this Boot, at the last pass |
| `fw_version` | 4 | major 8 bits, minor 8 bits, patch 16 bits, from the build |
| `boot_count` | 4 | Boots since the last power-on |
| `fault_address` | 4 | where the chip says it faulted, or 0. Zero when the framework does not give it. The first build does not fill it [decision] |
| `check` | 4 | a sum of the other words |

**How it is kept current.** Before each handler the runner writes `running_kind` and `running_id` and the check: three stores [estimate: under 20 cycles]. After it returns it writes "none". The crash then leaves the id of what was running. A crash in the middle of those stores spoils the check, and the record is dropped; the reset reason is still known. No flash is touched.

**What else is in the retained block.** Part 10 ([power.md](power.md), decision 4) lists the pieces of the one block, at most **512 bytes** in all [estimate of the need]: a check value, the clock offset, the alarm table, `kept` (the application's own struct, at most 128 bytes), a copy of the decoded Settings, and two pieces of this part: the crash record (32) and the fault counters (about 32), with `report_pending` (one byte) [estimate]. The sizes of the sketch's block are in power.md: 240 bytes without the clock offset, the crash record and the counters, about 312 with them [measured and estimate: [`design/parking`](../../design/parking/README.md)]. The build check of part 10 (a static_assert in the generated code) fails the build when the pieces of a product do not fit. Inside the block the crash record and the counters keep a check of their own [proposal], so a record cut by a crash spoils only itself.

**Where the retained block lives.** On ESP-IDF the crash record is in `RTC_NOINIT_ATTR` memory (it must survive a panic and a watchdog reset, not only a deep sleep; the block is one piece of memory, so the pieces of part 10 are in `RTC_NOINIT_ATTR` memory too). The IDF page says only that such values keep their value after a wake from deep sleep [published: IDF memory-types.html]. Threads of the ESP-IDF repository say they also survive software, panic and watchdog resets, and that a power-on clears them, and that a brown-out is uncertain [published: GitHub issues 2973 and 7718 of espressif/esp-idf, read through a search summary, not opened]. On the Pico in `__uninitialized_ram`, which keeps its value across a reset [checked: SDK pico_platform_sections/include/pico/platform/sections.h:167-173]; the Pstate sleep needs `__persistent_data` [checked: low_power.h:51-52]. The magic and the check decide whether to trust it.

**Open (retention by reset reason).** The official page is silent on each reset reason. If a reason clears the block, the record is "reset reason only", still reported.

### Fault counters

In the retained block, 16-bit, saturating, about 32 bytes [estimate]. They are copied to the store when a crash is saved, never at other times, so a healthy device never writes flash for them (as part 4 says for the crash count). **A power loss loses what has not been copied.** That is accepted: the store copy is the state at the last crash.

| counter | what |
|---|---|
| restarts by reason | one for each value of `tpp_hw_reset_reason`: power on, reset pin, software, watchdog, brown-out, wake from deep sleep, crash, unknown [checked: shape.md part 2, "reset"] |
| link losses | one for each Link reason: retries, close, peer restart, transport down, setup timeout, MTU [checked: rt:link/include/tpp/link/codes.h:148-158] |
| dropped posts | records that a full queue dropped (part 3) |
| store failures | a put or get that did not succeed |
| slow handlers | handlers that took more than `slow_ms` (10 ms as a first value [assumed, part 3]); with the longest time in ms and its `running_id`. The clock is milliseconds, so a handler under 1 ms is not seen [checked: rt:link/platforms/os/os.h:26-47, millisecond clock] |
| faulty parts | a bit for each part that failed Check or failed several times in a row |
| hold expiries | an output went safe because its hold time ended (part 9) |
| refusals | a call that the radio rule of part 13 refused (PERMISSION_DENIED), counted for each radio transport |
| idle closes | a session that the device closed because no call was accepted for `idle_close_s` (part 13) |

### After a restart: report once

At Boot, for every reset reason except "wake from deep sleep" (a normal wake of a battery device), the runner sets `report_pending` in the retained block. On the first open link it publishes one message: reset reason, crash count (the count of part 4), and the crash record when there is one. The proto is part 7's. The content is this part's.

- **Acknowledged.** The runner clears `report_pending` when the send ends with final ACK OK [checked: lk:docs/spec.md:582: an acknowledged publish is exactly once when the sender sees final ACK OK, and unknown when the session is lost first].
- **Why "once" is "at least once, with a number".** If the link is lost before the ACK, the report goes again at the next open link. The message carries `boot_count` so that the host drops a duplicate.
- **Another restart before the first open link.** The new reason is added, the older record is already in the store. The report says "restarts since the last report" and the count by reason.
- Battery: the report is one small message after a restart. A device that restarts every few minutes is the thing to find, not to optimise.

### The log ring

A ring of 32 entries of 8 bytes in RAM: 256 bytes [estimate]. It is not retained: the crash record is the post-mortem, the ring is the live view.

| field | size |
|---|---|
| `seq` (16 bits, so a gap shows what was overwritten) | 2 |
| `code` | 1 |
| `arg` (a pin, a part, an id, a reason) | 2 |
| `time` (uptime, in 100 ms) | 3 |

Codes: Boot, state change, link open, link lost with reason, pin refused with reason (part 9), hold expired, part fault, store failure, slow handler, post dropped. It is read by one command with a `since` cursor, in pieces that fit one Link message (the size bound is part 7's). Writing an entry is a few stores and never blocks. A full ring overwrites the oldest.

**Later option, not now.** Keep the last 4 entries in the retained block too, so a crash leaves a short tail. It costs 32 retained bytes, and the retained block holds only the pieces that part 10 lists (the crash record and the counters are two of them).

### Health: one byte in the beacon

| bits | meaning |
|---|---|
| 0 to 2 | life state: Boot 0, Check 1, Unclaimed 2, LinkWait 3, Running 4, LinkLost 5, Updating 6, Safe 7 (the order of part 4's table) |
| 3 | a crash was seen since the last power-on |
| 4 | a part is faulty |
| 5 | a store failure was seen |
| 6 | an output was forced safe (hold time or lost link) and has not been written since |
| 7 | reserved, 0 |

The layout is a proposal for the beacon's owner: the beacon is part of the parking sensor and of part 10 ([power.md](power.md)); whether the beacon goes on every wake or only on a change and at the heartbeat is the owner's decision, with both numbers in part 10. **Open:** with `bluetooth::Connect` Link owns the advertising: the service UUID in the advertising data (21 bytes) and the name (1 to 29 bytes) in the scan response [checked: lk:docs/api.md:1803-1804]. There is no room for our own byte there. The application's own advertising is possible with `bluetooth::Use`, never run on a radio and never tried beside a beacon [checked: rt:link/drivers/bluetooth/bluetooth.hpp:80-83]. So the health byte depends on LINK-NEEDS entry 4. On a transport with no beacon (serial, UDP) it is only in the device information.

### How to find a fault in a device that cannot be reached by cable

From the cheapest way to see the device to the most expensive:

| reach | what you can see | needs |
|---|---|---|
| beacon only (a gateway or a phone in range) | the health byte: state Safe or LinkLost, crash seen, part faulty, store failed, output forced safe | the beacon (LINK-NEEDS entry 4) |
| Link over Bluetooth or UDP | the restart report, the device information with the counters and the crash reason, the log ring, the last crash record from the store | an open link; in Safe too |
| a power cycle | the store keeps the last crash record and the counters of the last crash, and the crash count | the store |
| cable | the same as Link, plus the framework's own console (panic output) | access |

A device that can reach nobody still has the safe state of part 9: its pins are safe by the pull resistors.

### Safe state stays reachable

The state Safe (part 4) must not be a way to lose the device.

- In Safe the runner still runs the pass, with the watchdog armed, so a hang in Safe restarts the chip.
- In Safe the transports are open and the beacon runs with the health byte (state 7). The device information, restart, settings reset and update are served (part 4). The pin commands are not.
- A crash in Safe leads to Boot, and Boot goes straight to Safe again because the crash count is still 3 or more (part 4). So a crashing application cannot take the device out of reach: Safe runs a small amount of code, none of the application's.
- Safe leaves by a restart command, an update, a power cycle, a button hold, or by itself after `safe_retry` (part 4).

**Rejected.** A full core dump sent over Link.

**Why.** It is large. The ESP32-S3 has 512 kB of internal RAM [assumed: from memory of the datasheet, not read]. A dump would go over a link whose messages are at most 1024 bytes by default (`max_message` [checked: lk:docs/generator.md:87, 687]) and from a device that is already faulty. It holds the settings, keys and everything in RAM, and Link has no confidentiality or authentication without its protected session [checked: lk:docs/spec.md:806]: anyone in range could read it. It needs a dump partition and flash writes in a crash. The record answers the usual question ("what was running, how often, since when") in 32 bytes, and the cable is there when a full dump is needed.

**Open (summary of part 11).** The task watchdog in automatic light sleep. The retention of the retained block by reset reason (above). Settled: part 10's pieces and this part's are one block of at most 512 bytes. The RP2350 watchdog in dormant. The beacon's room (LINK-NEEDS entry 4). 

**Decided since the first draft** (rulings of 27 December): the hold time stays beside the PING of part 4; the hold-expiry counter is in the list; the last log lines in the retained block are a later option, not now; a strapping pin may be wired as an input only; refusals are PERMISSION_DENIED (7) and OUT_OF_RANGE (11), sent with a cast until Link names them; a release build is `fw build --release` and the pin table is `boards/NAME/pins.yaml` (part 15).
