# Firmware: design

**Status:** draft after step 2 of 4. Parts 1 to 6, the payload code and Blink are written. Parts 7 to 15 and the parking sensor in full follow in step 3.

**What was read.** Link as two read-only snapshots: runtime-cpp at `18bf2f6` and link at `403cb23`. Also the notes of today (Q-hardware, L-link-delta, P-payload; copies are in `docs/notes/`), the sketch `design/blink`, the measured comparison `design/commands`, `design/editions`, `examples/blink`, and some vendor files on this computer. Yesterday's notes are not kept: a fact that rests only on them is marked [assumed: from yesterday's notes]. Link moves fast, so every claim about Link below is checked in the snapshots.

**Nothing in this document has run on a board.** "Compiled" is not "tested". "Ran on this computer" is not "ran on a board". Link says the same about itself: nothing of Link has run on hardware [checked: rt:link/platforms/README.md:236].

## Goals

1. First command in under an hour for someone who knows C++.
2. The same application source on every board and framework.
3. About 80% of device code comes from the proto, the plugins and the shared library. Test: a new sensor = a proto change + a wiring change + one function.
4. The application is testable on a computer.
5. A battery device sleeps. No loop is always running.

## Names

The table is fixed. Use these words and no others for these things.

| word | meaning here | why this word |
|---|---|---|
| application | The owner's code in `app/`. Link uses the word the same way. | Same word as Link. |
| service | A proto service, as in Link. "Standard services" are the ones every device has: device information, pins, settings, update. Their protos are step 3. | Same word as Link. |
| part | The code for one thing wired to the chip: an LED, a button, a distance sensor. | The brief and the owner say "driver". In Link a driver is a transport (`link/drivers/udp` ...), so "driver" is not used here. |
| wiring | Which part is on which pin or bus. It is written in `firmware.yaml`. Link's "board" keeps Link's meaning: the folder `link/platforms/boards/NAME` with the pins of the Link UART, the nonce source and the build files. `firmware.yaml` names that board and adds the wiring. | "Board" is taken by Link. |
| hw | The hardware functions a framework must give. Header `tpp/hw.h`, prefix `tpp_hw_`. | The brief says "port". In Link a port is an OS port or a stack port, and TopicPort and UnaryPort are generated classes. |
| hw implementation | The one folder per framework that implements hw: `hw/esp-idf`, `hw/arduino`, `hw/pico`, `hw/sim`, later `hw/zephyr`. | Not "backend": in this project a backend is a server program. Not "platform": that is Link's word. |
| framework | ESP-IDF, Arduino, Pico SDK with FreeRTOS, Zephyr. | Same meaning as in Link's api.md [checked: lk:docs/api.md:1850-1858, 2032]. |
| build | One board with one framework. | Not "target": that is an output language of Link's plugin. |
| runner | The piece of the firmware library that owns the one wait and calls the application. Namespace `tpp::fw`. | Not "core" (Link's C core). Not "loop". |
| alarm | A time at which the application asked to be called, once or every period. | Not "timer" (Link's ack and call timers). Not "tick" (Link's entry point `tpp_link_tick`). Not "deadline" (a call's). |
| post | Hand a small record from an interrupt or another task to the runner task. | Same meaning as Link's `tpp_bt_post` [checked: rt:link/platforms/README.md:219]. |
| handler | A function that is called when something arrives. | Same meaning as in Link. |
| settings | Values stored on the device that can be changed over Link (step 3). | Not "config": that is `tpp_link_config`, `Config` and `link.yaml`. |
| keep awake | A hold that stops deep sleep while something must finish (step 3). | Not "lock": that is `link.lock`. |
| life state names | Boot, Check, Unclaimed, LinkWait, Running, LinkLost, Updating, Safe. | Not "setup": that is Link's SETUP packet and state, and Arduino's `setup()`. Not Open, Closed or Hello: those are Link's session states [checked: rt:link/include/tpp/link/cpp/types.hpp:149-154]. |
| application API | What the owner writes against. | The brief says "application contract". In Link the contract is the generated table and the contract JSON. |
| Words of Link | tick, event (Ev), driver, port, board, platform, config, role, target, codec, channel, topic, call, contract, lock, item, step, core, frame, transport, Connection, Storage, pump, wait, Serve, Reply, Rpc. | Used with Link's meaning and never another. So: an ADC has an "input", not a channel. PWM has an "output". A list has a "row", not an "entry" (an entry is Link's table entry). |

## How to read the marks

Every fact has a mark in brackets.

- **[checked: file:line]** or **[checked: URL]**: someone opened that place and read it.
- **[measured: command]**: a command was run on this computer.
- **[published: URL]**: a number from a vendor.
- **[assumed]**, **[estimate]**: not read, not run.
- A decision or a rule of this design has no mark. It is a choice, not a fact.
- "Open:" under a decision means a source does not agree with it, or the evidence is missing.

Short names for places. All are read-only.

| short | place |
|---|---|
| rt: | the repository runtime-cpp at commit 18bf2f6. Paths start at `link/`. |
| lk: | the repository link at 403cb23. |
| QH | `docs/notes/Q-hardware.md`. Its pages were read through a summarising fetch tool, so a quote is the tool's reading of the page. |
| LD | `docs/notes/L-link-delta.md`. |
| PP | `docs/notes/P-payload.md`. It keeps its own marks (CHECKED, MEASURED, PUBLISHED, ASSUMED, ESTIMATE). |
| SK | the sketch `design/blink` (paths from `embedded/firmware/`). |
| CM, ED | `design/commands` and `design/editions`. CM [M1] to [M8] are the commands listed at the end of its README. |
| EX | `examples/blink` (the proto and `firmware.yaml`). |
| LN | `LINK-NEEDS.md`. |
| SDK | `embedded/.toolchains/pico/pico-sdk/src/rp2_common` (Pico SDK 2.3.1). FRK: `embedded/.toolchains/pico/FreeRTOS-Kernel/portable/ThirdParty` (V11.3.3). |
| ZI, ZS | `embedded/.toolchains/zephyr/zephyr/include/zephyr` and `embedded/.toolchains/zephyr/zephyr` (Zephyr 4.5.1). |
| IDF | https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32s3/api-reference/ (S3 pages). |
| ARD, AGH | https://docs.espressif.com/projects/arduino-esp32/en/latest/ and https://github.com/espressif/arduino-esp32/blob/ (tag 4.0.0 `cores/esp32/main.cpp`, master `esp32-hal-misc.c`). |
| APICO, API, AVR | https://arduino-pico.readthedocs.io/en/latest/ , https://github.com/arduino/ArduinoCore-API/blob/master/api/Common.h , https://github.com/arduino/ArduinoCore-avr/blob/master/ |

In the tables of part 2, a row has the mark in its last line "Marks:". A cell with [assumed] is the exception. These lines were opened again and agree with the notes: SDK `hardware_watchdog/.../watchdog.h:78-81`, `hardware_flash/.../flash.h:17-26`, `pico_flash/flash.c:13-22`, `hardware_gpio/.../gpio.h:503`, `hardware_pwm/.../pwm.h:332`; ZI `drivers/gpio.h:1128`, `drivers/hwinfo.h:135`, `kernel.h:2214`, `kernel.h:3816` [checked: those lines]. The other lines of the notes were not opened again.

## 1. Layers

**Decision.** Five layers. Calls go down only. A layer knows the layers below it and nothing above it.

![Five layers of the firmware. A call goes down from the application to the hw implementation, never up.](assets/layers.svg)

Link is not one of the five. It stands beside them. The wiring table is data, not code.

| # | layer | calls | never calls |
|---|---|---|---|
| 5 | **application** (`app/`) | services (through the generated base), parts, the runner's alarms | hw, a framework header, Link's pump or wait |
| 4 | **firmware library** (namespace `tpp::fw`): the services, and the runner | Link, Link's os layer, parts, hw | a framework header |
| 3 | **parts** (`parts/`) | hw only | Link (except the error codes that `tpp/hw.h` brings), the runner, a framework header |
| 2 | **hw**: one C header, `tpp/hw.h`. The same on every board. | (it is only a header; it includes Link's error codes header and nothing else of Link) | |
| 1 | **hw implementation**: one folder per framework. The only place that includes a framework header. | the framework | anything above |

Layer 4 holds the Link-generated service classes, the generated application base and the standard services. The application base is written in step 3. The service classes come from the Link plugin: one `STEM.service.hpp` per service [checked: lk:plugin/README.md:126-128].

Beside the five, not ours:

- **Link** (runtime-cpp): the core, the transports, the os layer, the stack ports and the boards.
- **The payload code**: the encode and decode functions of the messages.

### Same on every board, or different

| thing | same on every board | differs |
|---|---|---|
| layers 5, 4, 3 | yes | |
| the hw header `tpp/hw.h` | yes | |
| the hw implementation | | one per framework |
| the wiring table (generated from `firmware.yaml`) | | one per board |
| Link's board folder | | one per board |
| the build files | | one per build |

### Who may include what

| folder | may include | may not include |
|---|---|---|
| `app/` | the generated base, the runner, the parts' headers, the standard library, and the headers of the libraries listed under `libraries:` in `firmware.yaml` (Arduino only, see below) | `tpp/hw.h`, any framework header, the Link drivers (`link/drivers/...`) |
| `parts/` | `tpp/hw.h` (it brings one header of Link: the error codes, `tpp/link/codes.h`), the standard library, and the headers of the libraries listed under `libraries:` (the project's own parts only) | any other header of Link, the runner, any framework header |
| `hw/*/` | `tpp/hw.h` (and so `tpp/link/codes.h`), Link's `os.h`, its own framework | the other frameworks |

`tpp/hw.h` takes one thing from Link: the header of its error codes, `tpp/link/codes.h`. Each hw function returns 0 or one of Link's codes [checked: SK:hw/tpp/hw.h:1-3, 9]. Nothing else of Link is included in hw, and time is not in hw (part 2). The check of the sketch lets that one include through and refuses every other header that starts with `tpp/link` or `link/` in the low layers (`fw/parts.hpp`, `hw/`, `sim/`) [checked: SK:tools/check_layers.sh:4, 13-14].

### How CI checks "nothing below knows what is above"

Check (a) exists in a first form: `design/blink/tools/check_layers.sh`, POSIX sh, 50 lines, nothing to install. It covers the low layers and `app/`. It does not yet cover `fw/runner.hpp` or the generated folders. [measured: `sh design/blink/tools/check_layers.sh` prints "check_layers: ok (4 low-layer files, 2 app files)" and exits 0. On a copy of the sketch in the scratch folder with `#include "tpp/hw.h"` added to `app/app.hpp`, it prints "app layer must not include tpp/hw.h" with the file and line, then "check_layers: FAILED", and exits 1.] Checks (b), (c) and (d) are not written. There are four.

- **(a) An include check.** Each folder has a list of the header prefixes it may include (the table above). A script of under 200 lines greps every `#include` and fails on one that is not in the list. It looks at the direct includes of a file only (see part 5, "What the owner never sees").
- **(b) A macro check.** No `#if` on `ESP_PLATFORM`, `ARDUINO`, `PICO_*`, `__ZEPHYR__` or `FREERTOS` outside `hw/*/`.
- **(c) A link check.** Each layer is a static library. A test program links parts with `hw/sim` alone. Another links `hw/sim` alone. So a call upward is an undefined symbol.
- **(d) The same application sources are compiled for every build in CI.** An `#ifdef` in `app/` then shows up as a difference. A project that lists Arduino libraries (below) is compiled for Arduino builds only.

**Arduino libraries (decision).** `firmware.yaml` gets a list `libraries:` of the Arduino libraries the project uses, for example `libraries: [Servo]` (the format is a proposal; no tool reads it yet). Listing one marks the project "Arduino only". Check (a) then allows exactly those headers in `app/` and in the project's own parts, and no others. Check (d) compiles that project for Arduino builds only. **Such a project gives up goal 2:** its application builds on no other framework. A library that is used only inside a part of the project keeps the application file free of it. Then only that part is Arduino only, and the project builds on another framework as soon as that part has a second implementation on `tpp_hw_` functions. Blink lists no library, so it is not Arduino only [checked: EX:firmware.yaml:1-13].

**Rejected.** C++ abstract classes chosen at run time: a virtual Pin, a virtual Bus, as Arduino's Stream or Mbed does. That costs a vtable and a pointer for every pin. It also chooses the framework at run time, when the build already knows it. Link made the same choice: one source per OS, chosen by the build, and no table of function pointers [checked: rt:link/platforms/os/os.h:3-5]. The Link platform layer also says "each layer knows only the one below it" [checked: rt:link/platforms/README.md:11].

**Why.**

- Goal 2: the application never names a framework, so one source builds on every board. Check (d) proves it. A project that lists an Arduino library is the one exception, and it says so in `firmware.yaml`.
- Goal 4: parts call only hw, and `hw/sim` is a hw implementation for a computer. So a part runs on a computer with no change. Check (c) proves that nothing needed is missing.
- A new framework costs one folder (layer 1) and build files. Nothing above changes.

## 2. hw (the brief's "port")

**Decision.** hw is about twenty C functions with the prefix `tpp_hw_`. Each returns `int32_t`: 0, or one of Link's negative error codes. A framework or board that cannot do a function answers `UNSUPPORTED`.

Time and the wait are **not** in hw. They are Link's os layer, used unchanged: `tpp_os_now_ms`, `tpp_os_signal_wait`, `tpp_os_signal_wake`, `tpp_os_signal_wake_from_isr` [checked: rt:link/platforms/os/os.h:26-47]. Two reasons.

- Link's timers and the application's alarms then use one clock.
- The os layer is already written for posix, for FreeRTOS (with an ESP-IDF flavour) and for Zephyr [checked: rt:link/platforms/README.md:140-142; rt:link/platforms/os/freertos/flavour.h:14-23]. Today the posix port has tests that ran. The FreeRTOS and Zephyr ports ran only in QEMU on a Cortex-M3. The ESP-IDF flavour and the Pico (plain FreeRTOS) build only compile [checked: rt:link/platforms/README.md:247-252, 241-242].

**Error codes (decision).** No new code is asked of Link. Link's codes are WOULD_BLOCK, INVALID_ARGUMENT, BUFFER_TOO_SMALL, ABI_MISMATCH, BAD_STATE, NOT_OPEN, UNKNOWN_ID, TOO_LARGE, NO_CODEC, NOT_FOUND, BUSY, NO_HANDLER, UNSUPPORTED and IO [checked: rt:link/include/tpp/link/codes.h:33-62]. There is no TIMEOUT and no code for "not ready". In hw:

- "Not ready yet" (`tpp_hw_random` while no true source is ready) is WOULD_BLOCK.
- A bus timeout or fault is IO.

**Open:** the comments of those two codes describe Link's own uses. WOULD_BLOCK is "No free slot or entry, or an acknowledged message already in flight; retry after TPP_LINK_EV_CAN_SEND", and IO is "From a driver factory ...: the operating system refused to open the transport" [checked: rt:link/include/tpp/link/codes.h:32, 61]. hw uses both more widely ("try again later", "the bus failed"). Link's own board code already answers "no value now" from its nonce function with 0, and the conn step turns that into IO [checked: rt:link/platforms/README.md:54, 221]. The code values do not change. Link has not said that the wider use is fine.

**Rejected.** Wrapping time and wait in our own functions. That means two clocks to keep in step, and a second port per OS to write.

**Why.** One short list of functions is easy to implement again for a new framework. Each function is one that the four frameworks give in some form, except where the next sections say it does not fit [checked: QH Summary]. The list stops where frameworks differ too much.

### The functions

The last column says whether an interrupt may call it. Only two functions may be called from an interrupt. Every other function may block, or the vendor does not say [checked: QH rows 2 to 12].

| function | what it does | from an interrupt |
|---|---|---|
| **pins** | | |
| `tpp_hw_pin_setup(pin, mode, start_level)` | Sets the mode: input, input pull-up, input pull-down, output, open-drain output. Sets the first level. | no |
| `tpp_hw_pin_write` | Sets an output level. | yes |
| `tpp_hw_pin_read` | Reads a level. | yes |
| `tpp_hw_pin_watch(pin, edge, record)` | Makes the interrupt post a record. The interrupt never calls application code. | no |
| **analog** | | |
| `tpp_hw_adc_read_mv(input, *millivolts)` | Reads an ADC input in millivolts. Resolution and attenuation stay inside. | no |
| `tpp_hw_pwm_setup(pin, hertz)` | Sets the PWM output frequency. | no |
| `tpp_hw_pwm_write(pin, ratio)` | Sets the duty. The ratio is 0..65535. | no |
| **buses** | | |
| `tpp_hw_i2c_transfer(bus, address, tx, tx_len, rx, rx_len, timeout_ms)` | Write, read and write-then-read are this one function. A bus timeout or fault answers IO. | no |
| `tpp_hw_spi_transfer(bus, select_pin, tx, rx, len)` | One SPI transfer with a chip-select pin. | no |
| **storage** | | |
| `tpp_hw_store_get(key, buffer, *len)` | Reads a value. | no |
| `tpp_hw_store_put(key, bytes, len)` | Writes a value. | no |
| `tpp_hw_store_erase(key)` | Removes a value. | no |
| **sleep** | | |
| `tpp_hw_sleep_allow(depth)` | Depth is none, light or deep. It says how deep the idle wait may go. | no |
| `tpp_hw_sleep_deep(until_ms, pins, count, level)` | Wake on `count` pins, all at the one `level`. The build check of `firmware.yaml` refuses wake pins of mixed levels. Always ends in a restart. | no |
| `tpp_hw_retained(*block, *len)` | A small block that survives deep sleep. | no |
| **reset** | | |
| `tpp_hw_restart` | Does not return. | no |
| `tpp_hw_reset_reason` | Power on, reset pin, software, watchdog, brown-out, wake from deep sleep, crash, unknown. | no |
| **watchdog** | | |
| `tpp_hw_watchdog_start(timeout_ms)` | Expiry always restarts the chip. | no |
| `tpp_hw_watchdog_feed` | Feeds it. | no |
| **random** | | |
| `tpp_hw_random(buffer, len)` | Random bytes. WOULD_BLOCK while no true source is ready. | no |

The second UART is not in the first set. Step 3 decides between a row in Link's board table (`tpp_board_uarts`) and two hw functions [checked: rt:link/platforms/stacks/uart/uart.h:27-30; rt:link/platforms/README.md:55]. Link has its own UART stack port `tpp_uart_*` for four stacks, none for Arduino [checked: rt:link/platforms/stacks/uart/uart.h:27-37; rt:link/platforms/README.md:92]. Whether a UART that Link does not use can be opened that way is [assumed]; Zephyr also needs the devicetree node enabled [checked: rt:link/platforms/zephyr/Kconfig:23].

Rules of the functions:

- Keys of the store are small numbers. After a power loss in the middle of a put, a get returns the old value or the new one, never a mix.
- `tpp_hw_pin_watch` posts a record. The interrupt never calls application code (part 3).
- Interrupt-safe write and read need care on ESP-IDF: `gpio_set_level` in an interrupt with the cache off works only with `CONFIG_GPIO_CTRL_FUNC_IN_IRAM` [checked: IDF peripherals/gpio.html]. For the other frameworks the pages do not say [assumed that they work].

### Side by side: the real calls

An Arduino "core" is Arduino's word for the support code of one chip family. It is not Link's C core.

Columns: ESP-IDF 6.1 | Arduino | Pico SDK 2.3.1 with FreeRTOS | Zephyr 4.5.1 (on paper only). "Arduino" means arduino-esp32 4.0, arduino-pico, and the API-only cores (the portable Arduino API, for example AVR). The Pico column carries header line numbers. Nothing here was built for Zephyr as a hw implementation.

**Time and wait (not in hw; Link's os layer covers them)**

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| time | `esp_timer_get_time` (`esp_timer.h`). After deep sleep the count restarts at 0. | `millis`, `micros` (`esp_timer` under, on arduino-esp32). AVR: 32-bit millis, wraps in 49.7 days [assumed]. | `time_us_64` (`hardware/timer.h:242`); `xTaskGetTickCount`. `to_ms_since_boot` is 32-bit (`time.h:87`). | `k_uptime_get` (`kernel.h:2214`, int64 ms). |
| timed wait that an interrupt can end | `ulTaskNotifyTake` / `xTaskNotifyWait`; wake: `xTaskNotifyFromISR`. | `delay` is `vTaskDelay` on arduino-esp32: no interrupt can end it. API-only cores: no timed wait; `delay` busy-waits. | `ulTaskNotifyTakeIndexed`; wake: `xTaskNotifyIndexedFromISR`. | `k_sem_take(timeout)` :3816; `k_sem_give` :3828. |
| Link's os port | `os/freertos`, IDF flavour (compiles only) | none for Arduino (see Arduino below) | `os/freertos`, plain flavour (compiles only) | `os/zephyr` (QEMU only) |

Marks: QH row 1 and answer a [checked: IDF system/esp_timer.html; rt:link/platforms/os/freertos/flavour.h:20-23; rt:link/platforms/os/freertos/os.c:44-55; FRK/GCC/RP2040/include/portmacro.h:147; ZI/kernel.h, sleep.h; rt:link/platforms/os/zephyr/os.c:1-10, 34-110].

**Pins**

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| mode, pull | `gpio_config`, `gpio_set_direction`, `gpio_set_pull_mode` | `pinMode` (INPUT, OUTPUT, INPUT_PULLUP, INPUT_PULLDOWN). API-only cores: no pull-down guarantee. | `gpio_init` :850, `gpio_set_dir` :1375, `gpio_pull_up` :310 | `gpio_pin_configure` :1128 (pin number at run time) |
| write, read | `gpio_set_level`, `gpio_get_level` | `digitalWrite`, `digitalRead` | `gpio_put` :1180, `gpio_get` :894 | `gpio_pin_set_dt` :1887, `gpio_pin_get_dt` :1796 |
| interrupt | `gpio_install_isr_service`, `gpio_isr_handler_add` (the handler runs in an ISR) | `attachInterrupt`, `attachInterruptArg`, `detachInterrupt`. arduino-esp32: mark ISR code `ARDUINO_ISR_ATTR`. | `gpio_set_irq_enabled_with_callback` :536. One shared callback per core (`gpio.h:503`). | `gpio_pin_interrupt_configure_dt` :1106, `gpio_init_callback` :1935, `gpio_add_callback` :1963 |
| wake | light: `gpio_wakeup_enable` + `esp_sleep_enable_gpio_wakeup`; deep: `esp_sleep_enable_ext0/ext1_wakeup` | arduino-esp32: the IDF calls below it. arduino-pico: `sleepUntilPin`, `dormantUntilPin` (LOW, HIGH, RISING, FALLING; CHANGE refused). API-only: none. | light: `low_power_sleep_until_gpio_pin_state` (`low_power.h:227`); dormant: `gpio_set_dormant_irq_enabled` :548; Pstate: `powman_enable_gpio_wakeup` (`powman.h:313`) | flag `GPIO_INT_TRIG_WAKE*` (`gpio.h:836-846`). Needs driver support and a devicetree flag. |
| traps | Light-sleep wake: levels only. Deep wake on S3: RTC GPIO 0-21, ext1 any-high or any-low, no per-pin mix. C6 ext1: GPIO 0-7. Strapping pins 0, 3, 45, 46; pins 19, 20 are USB-JTAG; 26-32 are flash. GPIO interrupts are not generated in light sleep. | RP2350-E9: an input with pull-down can latch high; RISING wake may stop working (arduino-pico). | Pstate wake restarts the program. | Pico 2 W: no GPIO wake code found (rg: none). |

Marks: QH row 2 [checked: IDF peripherals/gpio.html, system/sleep_modes.html, esp32c6 sleep_modes.html, system/power_management.html; ARD api/gpio.html; APICO digital.html, lowpower.html, rp2350.html; API; SDK/hardware_gpio/include/hardware/gpio.h; SDK/pico_low_power/include/pico/low_power.h:25-45; ZI/drivers/gpio.h; ZS/soc/raspberrypi/rpi_pico/rp2350/power.c]. Open-drain output is not in the notes for any column [assumed: ESP-IDF, Zephyr have it; the Pico SDK needs a direction toggle; the Arduino API has no such mode].

**Analog**

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| ADC | `adc_oneshot_new_unit`, `adc_oneshot_config_channel`, `adc_oneshot_read` | arduino-esp32: `analogRead`, `analogReadMilliVolts`, `analogReadResolution` (1-16), `analogSetAttenuation`. arduino-pico: `analogRead`, default 10 bit. API-only: `analogRead(pin)` -> int, scale set by the core, no millivolt call. | `adc_init` :85, `adc_gpio_init` :94, `adc_select_input` :117, `adc_read` :174 (12-bit result [assumed]) | `adc_channel_setup_dt` :1101, `adc_read_dt` :1149, `adc_raw_to_millivolts_dt` :1514 |
| ADC traps | "ADC2 is also used by Wi-Fi": a busy read returns `ESP_ERR_TIMEOUT` and the value is invalid. Reading lowers RNG quality. | S3 default is 13 bit (0-8191). Pico W and 2 W: GPIO29 (ADC3) is VSYS and the CYW43 clock. | `pico2_w.h:105-115`: VSYS pin 29 is shared with CYW43; wrap in `cyw43_thread_enter/exit`. | `-EBUSY` if the interval is too short. The pad comes from the devicetree. |
| PWM | `ledc_timer_config`, `ledc_channel_config`, `ledc_set_duty` + `ledc_update_duty` | arduino-esp32: `ledcAttach`, `ledcWrite`, `analogWrite` (0-255), `analogWriteFrequency`; no default given, so set both. arduino-pico: `analogWrite`, `analogWriteResolution`, `analogWriteFrequency`; default 1 kHz. API-only: `analogWrite(pin, int)`, resolution and frequency undefined. | `pwm_gpio_to_slice_num` :126, `pwm_set_wrap` :312, `pwm_set_chan_level` :332, `pwm_set_gpio_level` :379, `pwm_set_enabled` :552 | `pwm_set_dt` :706, `pwm_set_pulse_dt` :727, `pwm_set_cycles` :610 |
| PWM traps | Frequency trades against resolution (5 kHz gives 13 bit). Light sleep stops the output unless KEEP_ALIVE with the RC_FAST clock. Deep sleep: the page is silent. | arduino-pico: range is cut when frequency and range cannot both be met; "significant restrictions" on pin pairs. AVR is 8 bit [assumed]. | 12 slices on RP2350 (`platform_defs.h:30`), two outputs per slice (`pwm.h:28-30`). Level is `uint16_t` (:332). | The pad comes from the devicetree pinctrl. |

Marks: QH rows 3, 4 [checked: IDF peripherals/adc/adc_oneshot.html, peripherals/ledc.html; ARD api/adc.html, api/ledc.html; APICO analog.html; API; SDK/hardware_adc/include/hardware/adc.h; SDK/hardware_pwm/include/hardware/pwm.h; embedded/.toolchains/pico/pico-sdk/src/boards/include/boards/pico2_w.h; ZI/drivers/adc.h, pwm.h].

**Buses**

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| I2C | `i2c_new_master_bus`, `i2c_master_bus_add_device`, `i2c_master_transmit`, `i2c_master_receive`, `i2c_master_transmit_receive`. Timeout in ms per call. | `Wire`: `begin(sda, scl, freq)`, `setTimeOut` (default 50 ms, arduino-esp32), `beginTransmission`, `endTransmission(sendStop)`, `requestFrom`. Write-then-read is `endTransmission(false)` then `requestFrom` (the page is not explicit). arduino-pico: `Wire`, `Wire1`, no `setTimeout` on the page. AVR: `setWireTimeout` only where the core adds it; buffer 32 bytes. | `i2c_init` :114, `i2c_write_timeout_us` :312, `i2c_read_timeout_us` :331 (use the timeout form), `i2c_write_blocking` :349, `i2c_read_blocking` :377 (nostop = repeated start). NACK gives `PICO_ERROR_GENERIC`. | `i2c_write_dt` :1560, `i2c_read_dt` :1605, `i2c_write_read_dt` :1662, `i2c_transfer` :1004. Bus and address come from the devicetree. |
| SPI | `spi_bus_initialize`, `spi_bus_add_device`, `spi_device_transmit`. SPI0 and SPI1 are refused. DMA buffers: internal RAM, 32-bit aligned, else copied. | arduino-esp32: `SPI.begin`, `beginTransaction`, `transfer`, `endTransaction`. The chip select is yours ("does not pull SS low"). arduino-pico and API: not read. | `spi_init` :205, `spi_set_format` :282, `spi_write_read_blocking` :378. No chip-select call in `spi.h`: a GPIO by hand. | `spi_transceive_dt` :1098, `spi_transceive` :1066. Bus and CS pin come from the devicetree. |
| UART (beside Link's) | `uart_driver_install`, `uart_param_config`, `uart_set_pin`, `uart_write_bytes`, `uart_read_bytes`; 3 UARTs on S3 | `Serial`, `Serial1`, `Serial2` (arduino-esp32 has no UART page [assumed]). arduino-pico: Serial = USB, Serial1 = UART0, Serial2 = UART1. | `uart_init` :299, `uart_putc` :526, `uart_getc` :568, `uart_write_blocking` :478. Keep Link off the stdio UART (`PICO_DEFAULT_UART`, `uart.h:37-43`). | poll: `uart_poll_in` :358, `uart_poll_out` :396; IRQ: `uart_irq_rx_enable` :585; async: `uart_callback_set` :750 |

Marks: QH rows 5, 6, 7 [checked: IDF peripherals/i2c.html, spi_master.html, uart.html; ARD api/i2c.html, api/spi.html; AGH 4.0.0 main.cpp; APICO wire.html, serial.html; AVR libraries/Wire/src/Wire.h; SDK/hardware_i2c, hardware_spi, hardware_uart; ZI/drivers/i2c.h, spi.h, uart.h]. The second UART is not in the first set (see above). Link has its UART port for four stacks and none for Arduino [checked: rt:link/platforms/stacks/uart folders: esp-idf, pico, termios, zephyr].

**Storage of small named values, safe against power loss**

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| calls | `nvs_flash_init`, `nvs_open`, `nvs_set_*`, `nvs_get_*`, `nvs_commit` | arduino-esp32: `Preferences` (NVS): `putBytes`, `getBytes`, `remove`. arduino-pico: `EEPROM` (`begin`, `put`, `commit`), LittleFS. API-only: none. | **none.** Raw flash: `flash_range_erase` :100, `flash_range_program` :114 (sector 4096, page 256), `flash_safe_execute` (`pico_flash/flash.h:87`). | NVS: `nvs_mount`, `nvs_write` :120, `nvs_read` :145 (16-bit id). ZMS. Settings. |
| traps | Key at most 15 characters. A power cut costs only the pair being written. Init takes 0.5 s per 1000 keys (watchdog). | arduino-esp32: namespace and key at most 15 characters. arduino-pico EEPROM: one 4 KB sector is rewritten on commit; the page is silent on power loss, so a cut can lose all values [assumed]. | Erase and program stop XIP: interrupts off and the other core out of flash (`flash.h:17-26`). `flash_safe_execute` answers `PICO_ERROR_NOT_PERMITTED` unless FreeRTOS SMP with 2 cores and core affinity, or multicore with core init (`flash.c:13-22`). | Data is written, then metadata with a CRC; an entry without valid metadata is ignored at init (`nvs.rst:20-40`). Needs a flash area, usually a devicetree partition [assumed]. |

Marks: QH row 8 [checked: IDF storage/nvs_flash.html; ARD api/preferences.html; APICO eeprom.html; SDK/hardware_flash, pico_flash; ZI/kvss, settings; ZS/doc/services/storage/nvs/nvs.rst].

**Sleep**

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| calls | `esp_light_sleep_start`, `esp_deep_sleep_start`, `esp_sleep_enable_timer_wakeup`, `esp_sleep_get_wakeup_cause`. Automatic light sleep: `esp_pm_configure`, needs `CONFIG_PM_ENABLE` and `CONFIG_FREERTOS_USE_TICKLESS_IDLE`. | arduino-esp32: the same `esp_sleep_*` and `RTC_DATA_ATTR` (the Arduino deep sleep page is "work in progress"). arduino-pico: `sleepFor`, `sleepUntilPin`, `dormantFor`, `dormantUntilPin`. API-only: none. | `low_power_sleep_until_irq` :170, `_until_timer` :184, dormant :272, :300, Pstate :320, :339 (`pico/low_power.h`) | `pm_policy_state_lock_get` (`pm/policy.h:127`); states `PM_STATE_*`; `sys_poweroff` (`sys/poweroff.h:52`) |
| what is kept | Light keeps CPU and RAM. Deep keeps only the RTC controller, ULP and RTC FAST memory (+ SLOW on S3). C6: RTC FAST only. Variables in `RTC_DATA_ATTR` survive. Wi-Fi and Bluetooth links are not kept unless automatic light sleep + modem sleep. | arduino-pico: light sleep keeps the timer (millis runs); dormant stops it. RP2350 Pstate is not wrapped (wake = reboot). | Dormant wakes only by the AON timer or a dormant GPIO IRQ. Pstate: RAM off except `__persistent_data`, restart from the start. | `SUSPEND_TO_RAM` keeps RAM; `SOFT_OFF` loses it. |
| traps | Stack must be in internal RAM. Power management raises interrupt latency by about 0.2 to 40 us. | The build files of the prebuilt arduino-esp32 libraries set neither `CONFIG_PM_ENABLE` nor tickless idle. The shipped sdkconfig was not read (part 3). | Pico 2, 3V3: sleep 6.9 mA, dormant 3.7 mA, Pstate 0.08-0.14 mA [published: `pico/low_power.h:62-66`]. FreeRTOS ports: "Tickless idle has not currently been tested, and is likely non-functional" (RP2040 README:43, RP2350 README:65). | Pico 2 W: WFI light sleep and S2RAM only (`power.c:1-12`); S2RAM brings GPIO and UART back reset (:60-62); no `z_sys_poweroff` in `soc/raspberrypi` (rg: none). |

Marks: QH row 9 [checked: IDF system/sleep_modes.html, esp32c6 sleep_modes.html, system/power_management.html; ARD api/deepsleep.html; APICO lowpower.html; SDK/pico_low_power/include/pico/low_power.h; FRK/GCC/RP2040/README.md; FRK/Community-Supported-Ports/GCC/RP2350_ARM_NTZ; ZI/pm; ZS/soc/raspberrypi/rpi_pico/rp2350/power.c]. The idea that our code would call `low_power_*` from the weak `vPortSuppressTicksAndSleep` is [assumed] (QH).

**Reset, watchdog, random**

| | ESP-IDF | Arduino | Pico SDK + FreeRTOS | Zephyr |
|---|---|---|---|---|
| restart | `esp_restart` (does not reset all peripherals) | arduino-esp32: IDF call. arduino-pico: `rp2040.reboot`. API-only: none (AVR: watchdog [assumed]). | `watchdog_reboot` :54 | `sys_reboot` (`sys/reboot.h:23-35`) |
| reset reason | `esp_reset_reason`: POWERON, SW, PANIC, INT_WDT, TASK_WDT, WDT, DEEPSLEEP, BROWNOUT | arduino-esp32: no helper, use the IDF call. arduino-pico: `rp2040.getResetReason`. | No single call. `watchdog_caused_reboot` :109. RP2350: read `powman_hw->chip_reset` bits (HAD_POR, HAD_RUN_LOW, HAD_BOR, HAD_WATCHDOG_RESET_*). | `hwinfo_get_reset_cause` :135 (RESET_PIN, SOFTWARE, BROWNOUT, POR, WATCHDOG, ...) |
| watchdog | `esp_task_wdt_init`, `_add`, `_reset`. Expiry is a warning only, unless `CONFIG_ESP_TASK_WDT_PANIC`. | arduino-esp32: IDF calls; `loopTask` is not subscribed. arduino-pico: `rp2040.wdt_begin(ms, max 8300)`; cannot be disabled once started. | `watchdog_enable` :94, `watchdog_update` :68. Expiry reboots. Max 8388 ms on RP2040, 16777 ms on RP2350 (`watchdog.h:78-81`). | `wdt_install_timeout` :228, `wdt_setup` :181, `wdt_feed` :246; `task_wdt_*` |
| random | `esp_random`, `esp_fill_random`. True random only while Wi-Fi or Bluetooth is on, or after `bootloader_random_enable`. No call says "fed now". | arduino-esp32: `esp_random`. arduino-pico: `rp2040.hwrand32` (ROSC-based; "may not pass the most stringent" tests). API-only: none [assumed]. | `get_rand_32` :216 (`pico/rand.h`). A PRNG fed from the TRNG (RP2350) and the timer. Not documented as cryptographic. | `sys_csrand_get` :68 (secure); `sys_rand_get` :53 is not cryptographic |

Marks: QH rows 10, 11, 12 [checked: IDF system/misc_system_api.html, system/wdts.html, system/random.html; AGH 4.0.0 main.cpp, esp32-hal-misc.c; esp32-arduino-lib-builder configs; APICO rp2040.html; SDK/hardware_watchdog, pico_rand/include/pico/rand.h; SDK/rp2350/hardware_structs/.../powman.h:113; ZI/sys/reboot.h, drivers/hwinfo.h, drivers/watchdog.h, task_wdt/task_wdt.h, random/random.h, drivers/entropy.h]. Link's own esp32s3 board code already shows how it lives with the random problem: it answers "no value" unless the build says that a radio is on or an entropy source was started [checked: rt:link/platforms/boards/esp32s3/board.h:7-17].

### What does not fit one shape, and what we do

| topic | what differs | what we do |
|---|---|---|
| **storage** | The Pico SDK has no named-value store [checked: QH row 8]. arduino-pico's EEPROM rewrites a whole sector on commit [assumed to lose all values on a power cut]. The Arduino API has no storage call. | The Pico store is not designed yet; it is step 3. One idea is a small two-sector key-value store of our own, on the SDK's flash calls [estimate: about 200 lines]. ESP-IDF uses NVS. arduino-esp32 uses Preferences. Zephyr uses settings or NVS. |
| **deep sleep** | ESP restarts the program and keeps only RTC memory. Pico dormant resumes. Pico Pstate restarts. Zephyr depends on the chip. Arduino has no call [checked: QH row 9]. | The rule: **deep sleep always ends in a restart.** A mode that resumes counts as light sleep. |
| **pin wake** | ESP wakes on a level only. Pico can wake on an edge. [checked: QH row 2] | `tpp_hw_sleep_deep` takes one level for all its wake pins. |
| **reset reason** | On the RP2350 it is a register read. There is no single call [checked: QH row 10]. | The hw implementation reads the register. The value "unknown" exists. |
| **watchdog** | Expiry is only a warning on ESP unless set to panic. The longest timeout differs: 8.3 s on RP2040 and 16.7 s on RP2350 [checked: SDK/hardware_watchdog/include/hardware/watchdog.h:78-81]. | The implementation sets the panic option. The runner feeds the watchdog. The timeout is at most 8 s. |
| **ADC and PWM scale** | Arduino's scale is set by the core. Resolution and attenuation differ [checked: QH rows 3, 4]. | Millivolts for the ADC. A 16-bit ratio for PWM. |
| **time across deep sleep** | The clock starts again: `esp_timer` restarts at 0, and arduino-pico dormant stops `millis` [checked: QH row 1, 9]. | The retained block keeps the offset. Detail in step 3. |

**Pin wake (decision).** On the ESP32-S3 the deep-sleep wake (ext1) is "any high" or "any low" for all pins together. There is no per-pin mix [checked: QH row 2; IDF system/sleep_modes.html]. So `tpp_hw_sleep_deep` takes one level for all its wake pins, and the build check of `firmware.yaml` refuses a mix. The wake pad must also be an RTC pin (S3: GPIO 0-21; C6: GPIO 0-7) [checked: same pages]. A pin that is not one answers INVALID_ARGUMENT [assumed: nothing is written].

**Open (watchdog on ESP).** The notes say the panic action is a build option (`CONFIG_ESP_TASK_WDT_PANIC`) [checked: IDF system/wdts.html]. "The implementation sets it" then means a line in the build files of `hw/esp-idf`. A run-time field may exist; the notes did not read it [assumed]. Also arduino-esp32 does not subscribe its `loopTask` to the task watchdog [checked: AGH 4.0.0 main.cpp]. The implementation must subscribe the runner task itself.

**Open (store on the Pico).** The flash-safe call `flash_safe_execute` works only with FreeRTOS SMP on two cores with core affinity, or with multicore initialised [checked: SDK/pico_flash/flash.c:13-22]. Link's Pico example uses the port `RP2350_ARM_NTZ` [checked: rt:link/platforms/boards/pico2w/build.sh:19]. Its example `FreeRTOSConfig.h` sets `configNUMBER_OF_CORES 1` and `configUSE_TICKLESS_IDLE 0` [checked: rt:link/platforms/boards/pico2w/examples/config/FreeRTOSConfig.h:12, 22]. With one core the FreeRTOS SMP path of `flash_safe_execute` is not used. So the Pico build must choose two cores with affinity, or initialise multicore and use the lockout, or the store cannot write. Tickless idle is also off in Link's own Pico setting, so the Pico sleeps only as deep as the idle task goes. The store code is not written [estimate]. **Storage on the Pico is not designed yet; it is step 3.**

### Arduino

Arduino is a full framework of its own. It is not an ESP-IDF add-on.

- `hw/arduino` uses the Arduino API only: `pinMode`, `digitalWrite`, `digitalRead`, `attachInterrupt`, `analogRead`, `analogWrite`, `Wire`, `SPI`. It builds on any core.
- What the Arduino API does not have is in one small file per core (esp32, rp2040), or the function answers UNSUPPORTED. That is: storage, sleep, watchdog, reset reason and true random [checked: QH rows 8 to 12; API].
- arduino-pico's EEPROM is not safe against power loss (see the table above). So the rp2040 file needs a store of its own, as `hw/pico` does. The Pico store is not designed yet (step 3).
- Arduino libraries stay usable. The owner lists them under `libraries:` in `firmware.yaml` (part 1).
- **A project that lists an Arduino library builds only with Arduino. It gives up goal 2.**
- Time and wait on a core without an RTOS (AVR, the plain RP2040 core) need a fifth os port in Link: a flag, wait-for-interrupt, and `millis` widened to 64 bits. This is a need for Link. It is not built [checked: QH answer a; rt:link/platforms/os/ has critical, freertos, posix and zephyr only].

**Open (Link has no Arduino build).** Link says "Arduino on ESP32: not built" [checked: rt:link/platforms/README.md:256; lk:docs/api.md:1951]. Link has four boards: `host`, `esp32s3`, `pico2w` and `nrf52840dk`. No Link board exists for the ESP32-C6 or for any Arduino build [checked: rt:link/platforms/boards, listing]. This is need 5 of `LINK-NEEDS.md`. Link's C++ layer needs C++20, and "some ESP-IDF and Arduino toolchains default lower" [checked: lk:docs/api.md:2028]. So today `hw/arduino` can be written, but the firmware cannot link to Link on Arduino.

**Open (versions).** The Arduino page says core 4.0.0 is built on ESP-IDF 5.5 [checked: ARD esp-idf_component.html]. The release is named "based on ESP-IDF v6.1.1" [assumed: from yesterday's notes]. Link's esp32s3 board was built with ESP-IDF 6.1.0 [checked: rt:link/platforms/README.md:241]. Which of the first two is right is not settled.

### Where the code for parts comes from on the Pico

- The bus calls are the Pico SDK's `hardware_*` libraries [checked: QH answer c].
- A sensor is a part of ours on `tpp_hw_i2c_transfer`. Or it is a vendor C library that takes read and write callbacks: ST's `STMems_Standard_C_drivers` and Sensirion's `embedded-i2c-*` (both BSD-3-Clause, READMEs read) [checked: QH answer c]. Bosch's BME280_SensorAPI is BSD-3-Clause and uses callbacks [assumed for the callback style].
- Zephyr's sensor drivers cannot be reused outside Zephyr. They need devicetree and Kconfig. There are 85 driver folders [measured: `cd embedded/.toolchains/zephyr/zephyr/drivers/sensor && ls -d */ | wc -l` gives 85].

### Zephyr as a fourth framework, on paper

Nothing here is built. The paragraph is a list of what a fourth framework would touch.

**What it touches**

- A new folder `hw/zephyr`.
- Build glue: a west module, and a devicetree overlay and a Kconfig fragment generated from `firmware.yaml`. I2C, SPI, UART, ADC and PWM pin routing is fixed at build time in Zephyr. Plain GPIO can come from the wiring table at run time, because `gpio_pin_configure` takes a pin number [checked: QH answer d; ZI/drivers/gpio.h:1128].
- Link's Zephyr module. It exists. Its Kconfig gate names the nRF52840 DK: `TPP_LINK_BOARD_NRF52840DK` is `def_bool BOARD_NRF52840DK`, and the serial and Bluetooth drivers depend on it [checked: rt:link/platforms/zephyr/Kconfig:12-13, 18-20, 39-41]. Any other Zephyr board builds only the core, the conn layer, the hand-over queue and the OS port [checked: rt:link/platforms/zephyr/Kconfig:1-2]. So a Zephyr board other than the nRF52840 DK needs a new Link board folder. About 60 lines [assumed: from yesterday's notes]. UDP is not supported on the nRF52840 DK either [checked: rt:link/platforms/README.md:35].

**What it does not touch:** `app/`, the services, the parts, `tpp/hw.h`.

**Blocks found:** none on paper. Every group of calls above has a Zephyr call [checked: QH answer d].

**Risks**

- Pin wake on some boards: the Pico 2 W has no GPIO wake code [checked: QH row 2].
- The storage partition comes from the overlay [assumed].
- Nothing of Link's Zephyr Bluetooth or UART port has run on a radio. Nothing of Link has run on hardware [checked: rt:link/platforms/README.md:236-243].
- Channel Sounding on the nRF54L15 needs Nordic's nRF Connect SDK and would live beside Link, not in it [assumed: from yesterday's notes; the Nordic page https://nrfconnectdocs.nordicsemi.com/ncs/latest/nrfxlib/softdevice_controller/doc/channel_sounding.html was not opened for this document]. Plain Zephyr 4.5.1 has no Nordic CS controller [assumed: from yesterday's notes].

### Review check: for every function, is there a framework that cannot give it?

Yes, for every function in the list. This is the result, from the tables above.

| function | answers UNSUPPORTED (or a limit) where |
|---|---|
| pin_setup | Open-drain output: Arduino API cores with no such mode; Pico SDK until a direction toggle is written [assumed]. Pull-down: API-only cores have no guarantee [checked: QH row 2]. |
| pin_write, pin_read | None on the four frameworks. On ESP-IDF in an interrupt with the cache off, only with the IRAM option. |
| pin_watch | None. On the Pico there is one shared callback per core, so `hw/pico` owns it [checked: gpio.h:503]. |
| adc_read_mv | API-only cores have no millivolt call and no known reference [checked: QH row 3]. Pico: needs the reference voltage [assumed]. |
| pwm_setup, pwm_write | A second pin on the same Pico slice cannot have another frequency (two outputs per slice) [checked: pwm.h:28-30]. Zephyr: only pins that are in the overlay. |
| i2c_transfer | arduino-pico: no timeout call on the page, so `timeout_ms` cannot be kept. AVR: buffer of 32 bytes, so a longer transfer answers UNSUPPORTED [checked: QH row 5]. |
| spi_transfer | Zephyr: chip-select pins come from the devicetree, so a free `select_pin` is UNSUPPORTED. arduino-pico: not read [checked: QH row 6]. |
| store_get, put, erase | Arduino API-only cores with no file for them; arduino-pico EEPROM (not power-safe) [assumed]; the Pico until our store exists. |
| sleep_allow | Pico + FreeRTOS: light sleep in the idle task is untested and "likely non-functional" [checked: RP2040 README:43]. Arduino API-only: none. |
| sleep_deep | Zephyr on the Pico 2 W (no poweroff); Arduino API-only. A mix of wake levels cannot be asked: the build check refuses it. |
| retained | Zephyr on the Pico 2 W: the board yaml lists no `retained_mem` [assumed: from yesterday's notes]. C6: RTC FAST only, so a smaller block [checked: QH row 9]. |
| restart | Arduino API-only cores: no call (AVR: through the watchdog [assumed]). |
| reset_reason | None, because "unknown" is a value. Pico gives only a register read. |
| watchdog_start, feed | Arduino API-only cores: no call. Any timeout above the chip's maximum answers INVALID_ARGUMENT. |
| random | ESP-IDF cannot say whether the source is fed [checked: QH row 12]; the build must say it. Arduino API-only: none. |

No function is UNSUPPORTED on all four frameworks. ESP-IDF gives every function, with the build options named above (power management for light sleep, the panic option for the watchdog, a radio or an entropy source for random). The gaps are on the Pico SDK (store, light sleep), on Zephyr for the Pico 2 W, and on the Arduino API-only cores.

## 3. Running

**Decision.** An event model with one task. The application is called only when something happened, or when an alarm it set is due. There is no tick function.

There is one task of ours: the **runner task**. It owns Link, and it runs every handler of the application. Link has a rule: a link belongs to the task that made its signal, so make the link and run its loop in one task [checked: rt:link/platforms/README.md:225]. So application code may publish and reply directly, and it needs no mutex. The frameworks keep their own tasks: the Bluetooth host, Wi-Fi, lwIP. Link says the same about a Bluetooth stack: its callbacks run on the stack's own task, thread or interrupt [checked: rt:link/platforms/README.md:219].

### Who may call what

| caller | may call |
|---|---|
| the runner task | everything |
| an interrupt | `tpp_hw_pin_read`, `tpp_hw_pin_write`, post. Nothing else. |
| another task (a framework callback, an Arduino library's task) | post only |

### From an interrupt to the application: post

- **Post** puts a fixed-size record into Link's hand-over queue, and wakes the signal. The record holds: who, a 32-bit value, the time.
- The queue is Link's type. It is a bounded queue of fixed-size records, many producers and one consumer, in caller memory [checked: rt:link/drivers/shared/handover.h:3-4]. Our code makes its own queue over its own memory [checked: rt:link/drivers/shared/handover.h:34-38]. A record is 1 to 65535 bytes [checked: handover.h:29-32].
- In Link's words, it is lock-free where the CPU has a lock-free 32-bit compare-and-swap. It has a "lock variant" for CPUs without it (Cortex-M0 and M0+, RISC-V without the A extension) [checked: rt:link/drivers/shared/handover.h:5-10; rt:link/platforms/README.md:144-150].
- The lock variant on M0+ and rv32imc was compiled and linked only. It never ran, not even in QEMU [checked: rt:link/platforms/README.md:176-179, 188-191]. The hook for the Pico SDK without an RTOS "is not compiled: no Pico SDK on the machine that wrote it" [checked: rt:link/platforms/README.md:172].
- A put never blocks. A producer must wake the consumer after the put. From an interrupt it calls `tpp_os_signal_wake_from_isr`, from a task `tpp_os_signal_wake` [checked: rt:link/drivers/shared/handover.h:3-6; rt:link/platforms/README.md:219].
- When every slot is taken the put answers WOULD_BLOCK. Nothing is lost or overwritten, and the record is the caller's to keep or drop [checked: rt:link/drivers/shared/handover.h:40-45]. **A full queue drops the newest record and counts it.** The count is readable in the device information (step 3).
- The runner takes the records and calls the handler for each. Records of one producer arrive in the order it put them [checked: rt:link/drivers/shared/handover.h:59].

### The loop

There is one loop. It is in the firmware library. It blocks.

```
for (;;) {
    now  = tpp_os_now_ms();
    next = run_due(now);
    wait until next;        // the only place that blocks
}
```

![The runner loop: take posted records, run due alarms, pump each Connection, feed the watchdog, then wait until the next time.](assets/running.svg)

`run_due` does five things:

1. Takes the posted records and calls their handlers.
2. Runs the alarms that are due.
3. Pumps each Connection.
4. Feeds the watchdog.
5. Returns the earliest of the next alarm and what Link's pump returned.

`UINT64_MAX` means "only something from outside". An idle open link asks for nothing: Link has no keep-alive [checked: lk:docs/spec.md:463]. Link's pump returns the next deadline, or `UINT64_MAX` for "only an event" [checked: rt:link/include/tpp/link/cpp/pump.hpp:88; rt:link/include/tpp/link/cpp/base.hpp:127-131].

Time is a parameter of `run_due`, as it is in Link: `Connection::pump(now)` and `tpp_link_tick(l, now_ms)` [checked: rt:link/drivers/conn/conn.hpp:168; rt:link/include/tpp/link/functions.h:60]. So a test drives the runner with its own clock (goal 4). Link's own tests do it: they step both ends a millisecond at a time with a clock they own [checked: rt:link/tests/service/rig.hpp:20-27].

### The wait today, plainly

- Link's `Connection::wait` sleeps per transport. Nothing can end it from outside. There is no `Connection::wake` [checked: rt:link/drivers/conn/conn.hpp:177-181; grep of `wake` in that file: no hit].
- UDP waits on its socket. Serial waits on the UART. Bluetooth waits on an OS signal that `tpp_bt_post` wakes [checked: rt:link/drivers/udp/connect.c:60-66; rt:link/drivers/serial/connect.c:37-43; rt:link/drivers/bluetooth/hooks.c:28-37; rt:link/drivers/bluetooth/post.c:33-35].
- On an ESP-IDF UART that the application opened, the wait looks at the buffer every 5 ms (`TPP_LINK_UART_POLL_MS`) [checked: rt:link/platforms/boards/esp32s3/tpp_link/Kconfig:120-125].
- The memory transport has no wait at all. `wait` answers UNSUPPORTED and nothing sleeps [checked: rt:link/drivers/conn/step.c:17-24; rt:link/drivers/memory/connect.c: no hook].

The design wants **one signal** for Link and for posted records. Link does not give that yet. It is need 1 of `LINK-NEEDS.md`. Until it does, the runner bounds the wait by a **latency**. The latency is a build option, with 50 ms as a first value [assumed]. The bound applies whenever a pin watch or another post source exists. With none (Blink) the wait is unbounded. The cost: such a device wakes 20 times a second [estimate: 1000 / 50]. **This is the main open point for goal 5.**

The wait is Link's. The runner waits with `Connection::wait(until)` where the transport has a wait. Where it has none (the memory transport), the runner sleeps on its own signal, which post wakes [checked: SK:fw/runner.hpp:131-138]. A post of ours cannot end Link's wait on UDP or serial, because those transports do not wake our signal. That is why the bound is needed: when a pin watch or another post source exists, the runner bounds `Connection::wait` by the latency. With none (Blink) the wait is not bounded. Item 1 of `LINK-NEEDS.md` says the same [checked: LN:11]. The sketch has no latency bound: it has no pin watch and runs on the memory wire only. Its test `RunSleepsUntilAPostWakesIt` shows the sleep on the signal [measured: 7 of 7 tests passed; `./blink_test` of the review build folder in the scratch area, run on this computer].

### Tick against events

The build prompt has four functions: `start`, `tick`, `on_command`, `on_event`.

| | tick model (the four functions) | event model (chosen) |
|---|---|---|
| wake-ups | The chip wakes every period, with nothing to do. | The chip wakes when something happened or an alarm is due. |
| a period | The tick is the period. | The application sets an alarm: `every(period)`. |
| the other way | An event cannot be made from a tick without waking. | A tick is one alarm with `every(period)`. The reverse cannot be built. |
| deep sleep (goal 5) | Fights it. | Fits it. |
| the words | "tick" and "event" are Link's words [checked: rt:link/include/tpp/link/functions.h:60; rt:link/include/tpp/link/cpp/types.hpp:157]. | "alarm" and "handler" are free. |

Goal 5 decides: events.

### Arduino

`setup()` calls `tpp::fw::start`. `loop()` calls `tpp::fw::run_once()`. That is one pass of the loop above, and it blocks in the wait. So our code sits under `setup()` and `loop()` and still sleeps. `setup()` and `loop()` run in one FreeRTOS task on arduino-esp32 (the `loopTask`), so the signal made in `start` is the one that `run_once` waits on [checked: AGH 4.0.0 main.cpp; rt:link/platforms/os/freertos/os.c:44-55, 75-80]. The facts to know [all from QH answer b, with its marks]:

- **Does the chip really sleep on arduino-esp32?** Automatic light sleep is not on in the prebuilt libraries. Their build files set neither `CONFIG_PM_ENABLE` nor tickless idle [checked: esp32-arduino-lib-builder `configs/defconfig.common`, `.esp32s3`, `.esp32c6` (master)]. ESP-IDF says the power-management call then answers `ESP_ERR_NOT_SUPPORTED` [checked: IDF system/power_management.html]. The shipped sdkconfig was not read, and the IDF default for `PM_ENABLE` was not read [assumed: not set]. A blocked `loopTask` then leaves the idle task running, not a sleeping chip [assumed]. Deep sleep is still there: `esp_deep_sleep_start` and `esp_light_sleep_start` work in the prebuilt libraries [assumed]. To get automatic light sleep: use Arduino as an ESP-IDF component with `menuconfig` (it needs `CONFIG_FREERTOS_HZ=1000`), or build a custom library [checked: ARD esp-idf_component.html, lib_builder.html].
- **A library that must be polled** (a debouncer, `sensor.update()`) runs only when `loop()` runs. It forces a wake at its poll rate. The application sets `every(period)` for it. The library's `millis` state is lost across deep sleep [checked: QH answer b].
- **`delay()` stops everything, Link included.** It is `vTaskDelay`, and no interrupt can end it [checked: AGH esp32-hal-misc.c]. The rule: no `delay()` above a few milliseconds.
- **A blocked `loop()` and the task watchdog.** `loopTask` is not subscribed to the task watchdog. Its priority is 1 and its stack is 8192 bytes by default. The watchdog watches the idle tasks: a blocked `loop()` keeps them fed, a spinning `loop()` starves them and resets the chip. `yield()` does nothing for a blocked task. `serialEvent` runs only after `loop()` returns, so while we block it does not run [checked: AGH 4.0.0 main.cpp; QH answer b].

### Handlers must return soon

A handler must return soon. A guide value is under 10 ms [assumed]. Long work is cut into alarms. The watchdog catches a handler that hangs.

**Rejected.** A task for each part or each service, with queues between them. That is an RTOS habit. Each task needs its own stack [estimate: 2 to 4 kB each]. Shared state needs mutexes. And Link is single-task anyway [checked: rt:link/platforms/README.md:225]. C++ coroutines were considered and left out: they need heap for the coroutine state, and support in Arduino toolchains is uneven [assumed].

**Why.** Goal 5: nothing runs unless something is due. Goal 4: `run_due(now)` takes the time as a parameter. No mutexes: one task runs all handlers.

## 4. Life of a device

**Decision.** One state machine, in the runner. It has eight states.

![The life states of a device: Boot, Check, Unclaimed, LinkWait, Running, LinkLost, Updating and Safe, and the ways between them.](assets/life.svg)

"Needs the link" is a mark on an output in `firmware.yaml`. Such an output has a safe value in the wiring. "Pins safe" means every wired pin is at its safe value.

| state | what the pins do | what is accepted over Link | how it leaves |
|---|---|---|---|
| **Boot** | The first act is to put every wired pin at its safe value. Reads the reset reason and the crash count. | Nothing. | To **Safe** when the crash count reached 3. Else to **Check**. |
| **Check** | Pins safe. | Nothing. | To **Safe** when storage is broken. To **Unclaimed** when the build has the claim option and the device has no owner. Else to **LinkWait**. The application's `started()` runs on leaving Check, so an application runs with or without a link. |
| **Unclaimed** (the build prompt's "setup" mode; only in builds with the claim option) | Pins safe. | Only the claim service. | To **LinkWait** when claimed. A battery device sleeps after a time and comes back through Boot. Holding a button brings a claimed device back here. |
| **LinkWait** | Opens the transports of `firmware.yaml` and waits for a peer. Outputs marked "needs the link" stay safe. The other outputs belong to the application. | The handshake only. | To **Running** when Link reports Open. |
| **Running** | The pins belong to the application and the commands. | Everything that is served. | To **LinkLost** on Link's Lost. To **Updating** when an update starts. To **Boot** on a restart command. |
| **LinkLost** | The application keeps running: alarms, measuring. Calls fail as Link defines. When Link raises Lost, a time `safe_after` starts (from the wiring; 5 s as a first value [assumed]). When it passes, outputs marked "needs the link" go to their safe value and stay there until commanded again. | The handshake. | To **Running** on Open. |
| **Updating** | Outputs marked "needs the link" are safe. Application alarms are paused. | Only the update service and the device information. | To **Boot**, by a restart, when the new image is verified. Back to **Running** or **LinkLost** when the update fails, is cancelled, or the link is lost for too long. **Reserved:** Link has no update capability yet, so nothing enters this state today. |
| **Safe** | All pins safe. The application and the parts are not started. | The device information with the crash reason, restart, settings reset and update. | To **Boot** on a restart command, an update, a power cycle, a button hold, or by itself after `safe_retry` (1 hour [assumed]) with one more try allowed. |

### The rules

- **What Check checks.** Storage is readable. Settings are valid (else defaults). Each part answers. A part that fails is marked faulty and the device goes on, because it must stay reachable to say so.
- **Crash.** A crash is a watchdog, panic or brown-out restart within the first 10 minutes of running [assumed values]. After 3 crashes in a row the next Boot goes to Safe. The count clears after 10 healthy minutes [assumed value].
- **Sleep is not a state.** The device may sleep in any state when nothing is due. A deep sleep ends in Boot with the reason "wake", and Check is then short.
- **Link's words.** Running is entered on Link's `Ev::Open` and left on `Ev::Lost` [checked: rt:link/include/tpp/link/cpp/types.hpp:158-159]. Link runs the handshake in its state Hello, and in Established it accepts control only [checked: rt:link/include/tpp/link/cpp/types.hpp:149-154]. That is the "handshake only" of LinkWait. When the link is lost, open calls end with the call status Unavailable (a Link status, not an hw code) [checked: rt:link/include/tpp/link/cpp/base.hpp:45-46].
- **A local close raises no Lost.** If the firmware closes the link itself, no `Ev::Lost` comes [checked: rt:link/include/tpp/link/codes.h:125; rt:link/include/tpp/link/cpp/base.hpp:47]. The machine must treat its own close as its own transition.
- **Updating is reserved.** Link has no update service. It knows "nothing update-specific". Its spec only says that an update could use a large acknowledged transfer, or chunks as the items of a client-stream call [checked: lk:docs/spec.md:1010].

### Three decisions that close three questions

**No keep-alive (decision).** Link v1 has no keep-alive. "A dead peer is found by retry exhaustion of an acknowledged message or by an application PING" [checked: lk:docs/spec.md:463]. So the runner sends Link's PING [checked: rt:link/include/tpp/link/cpp/base.hpp:70-72]:

- every `safe_after` / 2,
- only while the link is open,
- and only while at least one output marked "needs the link" is away from its safe value.

A device with no such output, or with all of them at safe, sends nothing and is never woken for this. When the PING runs out of retries, Link raises Lost [checked: lk:docs/spec.md:448; rt:link/include/tpp/link/codes.h:147-148], the state becomes LinkLost, and `safe_after` starts. So the real time to safe is the PING period, plus Link's retry time, plus `safe_after` [not measured]. Link's retry time is 400 + 800 + 1600 + 3200 + 3200 + 3200 = 12,400 ms when progress ACKs are used, and 14,000 ms when both sides are RELIABLE [checked: lk:docs/spec.md:461]. With `safe_after` at 5 s [assumed], a worst case is 2.5 s + 12.4 s + 5 s = 19.9 s [estimate: arithmetic on the numbers above]. Nothing of this is in the sketch.

**Unclaimed on a mains device (accepted).** It waits for a person. This is accepted, by design.

**Where the crash count lives (decision).** The crash count is kept with `tpp_hw_store`. It is written only on a boot whose reset reason is watchdog, crash or brown-out. It is cleared (one write) after 10 healthy minutes, and only when it is not zero. So a healthy device never writes flash for it. On the Pico this waits for the store, which is step 3.

### Check yourself

**Exits without a person.** A "person" means a human. A peer program is not a person.

| state | an exit that needs no person |
|---|---|
| Boot | to Check, or to Safe (crash count) |
| Check | to Safe, to Unclaimed, or to LinkWait |
| Unclaimed | **battery build:** the sleep time ends in Boot. **Mains build: none.** Only a claim, which is a person. |
| LinkWait | to Running when a peer opens the link (a peer program). The device runs the application meanwhile. There is no exit by time. |
| Running | to LinkLost on Lost (the PING of "No keep-alive" makes Lost come while an output needs the link; with no such output nothing is at stake), to Boot on a restart command from a peer |
| LinkLost | to Running on Open |
| Updating | to Boot, or back to Running or LinkLost, by itself (verified, failed, or link lost too long) |
| Safe | to Boot after `safe_retry` |

**Result.** Every state has at least one exit that needs no person, **except Unclaimed on a mains build**. That one waits for a person: accepted, by design. No state can be entered that has no exit: every state in the table has at least one way out. Updating cannot be entered today.

**Rejected.** No machine: each service keeps its own flags, as ESPHome components do with set-up priorities. Then nobody owns the question "what do the outputs do when the link is lost". [assumed: how ESPHome orders its components was not read]

**Why.** One place owns the pins in every moment of the life of the device. The safe values are in the wiring, and the machine applies them. A crash loop ends in Safe, where the device is still reachable.

## 5. What the application writes

**Decision.** The owner writes three things. Nothing else.

1. The proto: the messages and the service.
2. `firmware.yaml`: the wiring and the build.
3. One struct that derives from a generated base. It has one member function for each method it serves.

This is the application API of Names (the brief's "application contract"). The sketch `design/blink` was built and run on this computer to show it: **compiled and run on this computer, never on a board** [checked: SK:README.md:5].

### The two files of the sketch

`app/blank.hpp`: 4 lines, 2 of them code. An application with no method at all. It builds, opens the link and is idle [checked: SK:app/blank.hpp:1-4; test `BlankAppOpensTheLinkAndIsIdle`, SK:test/blink_test.cpp:122-133].

```cpp
// blank.hpp: an application with no method at all. It builds and runs: the device answers the handshake and sleeps; a request for either method is answered Unimplemented (the device finds no handler, and Link gives the host that status).
#include "blink.app.hpp"

struct BlankApp : blink::v1::BlinkApp<BlankApp> {};
```

`app/app.hpp`: **20 lines, 14 of them code** (without blank lines and comments: lines 2, 5, 7 to 11 and 14 to 20) [measured: counted by script and by hand; the sketch README says 14, SK:README.md:34]. It is **all** the C++ the owner writes for Blink.

```cpp
// app.hpp: ALL the code the owner writes for Blink.
#include "blink.app.hpp"

/// The owner's application: it answers the two methods of Blink with the LED part.
struct App : blink::v1::BlinkApp<App> {
  /// Answers GetLed: says whether the LED is on.
  tpp::link::Rpc GetLed(const blink::v1::GetLedRequest&,
                        blink::v1::Led& led) {
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }

  /// Answers SwitchLed: switches the LED as asked, then says whether it is on.
  tpp::link::Rpc SwitchLed(const blink::v1::SwitchLedRequest& request,
                           blink::v1::Led& led) {
    parts.led.set(request.on);
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }
};
```

A method that is not written is answered Unimplemented: Link finds no handler and gives the host that status [checked: SK:test/blink_test.cpp:161-174, test `BlankAppAnswersUnimplementedToSwitchLed`; it passed].

### What the owner uses

| thing | how it looks | where it is shown |
|---|---|---|
| a method | A member function with the name of the proto method: `tpp::link::Rpc Method(const Request&, Response& out)`. Request and Response are the plain structs of the proto messages. The owner fills the response and returns Link's status of the call (`Rpc::Ok`, `Rpc::InvalidArgument`, ...). Link's own `Reply` class stays in the base. A method that is not written is answered Unimplemented. | SK:app/app.hpp:7-19; the binding is SK:would-generate/blink.app.hpp:52-64 (`if constexpr (requires ...)`); tests 2, 5, 7 |
| a part | `parts.NAME`, one for each row of the wiring in `firmware.yaml`: `parts.led.set(on)`, `parts.led.is_on()`. The part type is `tpp::fw::Output`, which knows only `tpp/hw.h`. | SK:app/app.hpp:9, 16-17; SK:would-generate/blink.app.hpp:36-38, 44; SK:fw/parts.hpp:21-48 |
| an alarm | `runner().once(when, f)`, `runner().every(period, f)`, `runner().cancel(id)`. `f` takes the time. At most 4 alarms at once (WouldBlock when full). No heap. A missed alarm runs once, not again to catch up. | SK:fw/runner.hpp:56-57, 87-99, 124; test 6, SK:test/blink_test.cpp:135-159 |
| start, link up, link lost | `started()`, `link_up()`, `link_lost()`. Each is called only if the struct has it. | SK:fw/app.hpp:9, 22-33. **No test calls them** [checked: grep of SK:test/ finds no such call]. The parking outline uses `started()` and is not run. |
| a topic | A `publish` function for each topic. Blink has no topic. In the parking outline it is `bool publish(const State&, std::uint64_t now)`: true when the link took the message; a refusal is not an error, the next measurement tries again. | SK:test/parking_outline.cpp:79-80. A stand-in, written by hand, not run. |

### What the owner never sees

Pump, wait, Connection, Storage, Limits, Config, the codec, pin numbers, a framework header, a task, a mutex.

This is true of the file `app/app.hpp` and of `blank.hpp`: the words pump, wait, Connection, Storage, Limits, Config, codec, pin, mutex, task, thread, Reply, runner, tpp_hw and tpp::fw do not occur in them [measured: `grep -niE 'pump|wait|Connection|Storage|Limits|Config|codec|pin|mutex|task|thread|Reply|runner|tpp_hw|tpp::fw|alarm' app/app.hpp app/blank.hpp` in `design/blink`, no line, exit 1]. The one header of each file is `blink.app.hpp`. The only Link name in `app.hpp` is `tpp::link::Rpc` [checked: SK:app/app.hpp:7, 10, 14, 18]. The pin number 2 is in the base, from the wiring (`kLedPin`) [checked: SK:would-generate/blink.app.hpp:13].

**Open:** "never sees" means "never names in the file". It does not mean "cannot reach". `blink.app.hpp` includes `fw/app.hpp`, which includes `fw/runner.hpp`. That includes `fw/parts.hpp` (so `tpp/hw.h`), Link's `link/drivers/conn/conn.hpp`, `link/platforms/os/os.h` and `tpp/link.hpp` [checked: SK:fw/runner.hpp:12-15; SK:fw/app.hpp:5]. So an application can name `tpp_hw_pin_write` or `Connection` and still compile. Check (a) looks at direct includes only and would not catch it. A check on names, or a narrower header for the application, is not designed.

### Rules

- Handlers run on the runner task. A handler is called from `run_due`, through the pump of the Connection [checked: SK:fw/runner.hpp:116-130]. The sketch ran one task for the wire in test 4 and one thread elsewhere [checked: SK:test/blink_test.cpp:90-120].
- Handlers return soon (part 3). The sketch does not check the time a handler takes.
- No heap is needed. The runner has fixed arrays; its callables are kept in place, at most three pointers big [checked: SK:fw/runner.hpp:19-31, 56-58]. The codec decodes without heap [checked: SK:would-generate/blink.codec.hpp:25]. Nothing was measured on a board.

### A method runs once

A method of the owner has already run when Link refuses to send its reply. The base therefore asks Link to keep that reply: `Limits::parked` is set equal to `max_calls` (2 for Blink) [checked: SK:would-generate/blink.app.hpp:18-24]. Link then keeps a reply that the core refuses with WouldBlock and sends it at the next `Ev::CanSend`; the handler has nothing to keep [checked: rt:link/include/tpp/link/cpp/limits.hpp:30-37; rt:link/include/tpp/link/cpp/call.hpp:92-97]. Only when every kept place is full does `Reply::ok` answer WouldBlock. The base then returns Busy, the host sends the request again as a new message, and **the method runs twice** [checked: SK:would-generate/blink.app.hpp:72-78; lk:docs/spec.md:469; CM:101].

- This needs Link's confirmation: LN item 8 asks whether, with `parked` equal to `max_calls`, a reply is always kept. Link says that no more calls than `max_calls` are served at once [checked: rt:link/include/tpp/link/cpp/limits.hpp:40]. That supports it. It is not confirmed, and no test fills every kept place [checked: SK:test/blink_test.cpp has none].
- Link's rule "the handler runs at most once per call" covers a repeat by retransmission, not a Busy that the handler itself answers [checked: lk:docs/spec.md:577-580 against :469].
- The proto says which methods are safe to repeat: `idempotency_level`. SwitchLed is IDEMPOTENT [checked: EX:proto/blink/v1/blink.proto:33]. Link's spec points to the same kiln fact for a retry [checked: lk:docs/spec.md:581].

### What is generated, and by what

| piece | made by | today |
|---|---|---|
| the service class, the flat `link.hpp`, the table, `link.lock` | `protoc-gen-link` (role device; a second run for role host) | **Real output**, never edited: SK:gen/device (`blink.service.hpp` 73 lines, `blink.link.hpp` 38, `blink.table.hpp` 34), SK:gen/host, SK:link.lock (17 lines) [measured: `wc -l`]. The lock was first written by the plugin, then kept and checked (`lock_mode=check`) [checked: SK:README.md:28]. |
| the message structs and their encode and decode | nanopb 0.4.9.3 | **Real output**: SK:gen/nanopb/blink/v1/blink.pb.h (92 lines) and `blink.pb.c` (18) [checked: SK:README.md:27]. |
| the nanopb `.options` file (string sizes) | by hand | SK:blink.options, 4 lines. nanopb does not read `buf.validate`, so the bound 8 is repeated there (+1 for the NUL). Buffers has no nanopb target [checked: SK:blink.options:1; PP §5]. |
| the glue between Link's C++ names (`blink::v1::Led`) and nanopb's C names (`blink_v1_Led`), and the `CodecFor` of each message | by hand | SK:would-generate/blink.codec.hpp, 55 lines. Link does not generate `CodecFor` [checked: LD Part 1 row 2]. |
| the application base: the parts (from the wiring), the sizes of the link, the binding of each method | by hand | SK:would-generate/blink.app.hpp, 84 lines, and SK:fw/app.hpp, 42 lines, written once for all applications. |
| `link.yaml`, `link.host.yaml` | by hand | 5 and 9 lines. |

A later `protoc-gen-firmware` in Rust would write the `.options` file, the glue, the base and the wiring from the proto and `firmware.yaml`. **It is not built.** The rule of this job is that no generator is written. So "generated" in the rows above is real only for the first two rows. Nothing reads `firmware.yaml` today [checked: SK:README.md:45].

### The parking sensor

A second application shows that the same API carries a different device: two distance parts, an alarm, a state message published only when a level changed or a slow heartbeat passed, and one method that changes the interval. Here is the owner's class, and only it. The numbers on the left are the file's line numbers (SK:test/parking_outline.cpp:86-121); they are not part of the code. The class has 36 lines, 30 of them code [measured: counted by script].

```cpp
 86  /// THE OWNER'S CODE for the second application.
 87  class ParkingApp : public ParkingBase<ParkingApp> {
 88   public:
 89    /// Called by the runner at start: measure every interval.
 90    void started() { arm(); }
 91    /// The one method: changes the interval and resets the alarm.
 92    tpp::link::Rpc SetInterval(const SetIntervalRequest& request, SetIntervalReply& reply) {
 93      if (request.interval_ms < kMinIntervalMs) return tpp::link::Rpc::InvalidArgument;
 94      interval_ms_ = request.interval_ms;
 95      (void)runner().cancel(alarm_);
 96      arm();
 97      reply.interval_ms = interval_ms_;
 98      return tpp::link::Rpc::Ok;
 99    }
100  
101   private:
102    static constexpr std::uint32_t kMinIntervalMs = 100;      ///< The shortest interval the owner allows.
103    static constexpr std::uint32_t kBucketMm = 50;            ///< A level changes when its distance moves to another bucket of this many millimetres.
104    static constexpr std::uint64_t kHeartbeatMs = 60'000;     ///< The state is published at least this often.
105    /// Sets the alarm that measures every interval.
106    void arm() { alarm_ = runner().every(interval_ms_, [this](std::uint64_t now) { measure(now); }).value_or(0); }
107    /// Measures both levels; publishes when one changed bucket or the heartbeat time passed.
108    void measure(std::uint64_t now) {
109      const auto a = level_a.read_mm(), b = level_b.read_mm();
110      if (!a || !b) return;  // a failed measurement says nothing; the next alarm tries again
111      const bool changed = a.value() / kBucketMm != last_.level_a_mm / kBucketMm || b.value() / kBucketMm != last_.level_b_mm / kBucketMm;
112      if (!changed && published_ && now - last_at_ < kHeartbeatMs) return;
113      const State now_state{a.value(), b.value()};
114      if (publish(now_state, now)) last_ = now_state, last_at_ = now, published_ = true;
115    }
116    std::uint32_t interval_ms_ = 1000;  ///< The time between two measurements.
117    tpp::fw::AlarmId alarm_ = 0;        ///< The alarm of started().
118    State last_;                        ///< What was published last.
119    std::uint64_t last_at_ = 0;         ///< When.
120    bool published_ = false;            ///< Something was published already.
121  };
```

The five requirements, by line of that class:

| requirement | lines |
|---|---|
| measures | `started()` (90) arms an alarm with `every(interval_ms_, ...)` (106); `measure` (108-115) runs on it |
| decides | a level changed when its distance moves to another 50 mm bucket (103, 111); a failed measurement says nothing (110) |
| reports on change and on a slow heartbeat | publish when a level changed or 60 s have passed since the last one (104, 112-114) |
| accepts a new interval | `SetInterval` (92-99): refuses below 100 ms (93, 102), cancels the alarm and arms it again (95-96) |
| a part that gives distances | `level_a.read_mm()` and `level_b.read_mm()` (109); the two parts come from the base |

What it proves: it compiles with the same flags as Blink (C++20, `-Wall -Wextra -Wpedantic -Werror -fno-exceptions -fno-rtti`) [checked: SK:CMakeLists.txt:24, 46, 74-75; measured: `parking_outline.cpp.o` exists in the review build folder]. The class needs only `started()`, an alarm, a part, `publish` and one method; nothing in it names Link beyond `Rpc` and the alarm id.

What it does not prove:

- It was not run [checked: SK:README.md:22]. Its logic (buckets, heartbeat, interval change) has no test.
- Its messages, codec, ids and base are stand-ins, written by hand. The codec copies raw bytes; it is not protobuf [checked: SK:test/parking_outline.cpp:1-3, 12, 17-20, 43, 57].
- Its base gives the parts as members `level_a` and `level_b`, not as `parts.NAME` as Blink's base does [checked: SK:test/parking_outline.cpp:61 against SK:would-generate/blink.app.hpp:44]. A generated base would use `parts.`.
- Battery, the Bluetooth beacon and the two levels as "occupied or free" are step 3. The beacon needs LN item 4.

### Goal 3, on paper

A new kind of sensor is one message or field in the proto, one row under `wiring` in `firmware.yaml`, and one member function.

| piece the change needs | exists today? |
|---|---|
| a new field or message in the structs | **Yes**: nanopb writes it [real output] |
| a new method in the service class, the table and `link.lock` | **Yes**: `protoc-gen-link` writes it [real output] |
| the size of a new string in `.options` | **No**: by hand |
| the glue and `CodecFor` for a new message | **No**: by hand |
| a new member of `Parts` from the new wiring row | **No**: by hand |
| the binding of the new method to the member function | **No**: by hand. The base uses `if constexpr (requires ...)` for each method |
| the part itself, if the sensor is a kind the library does not have | **Partly**: `Distance` exists as an interface; the code for one chip does not |

So the test is true on paper once a generator writes the four "No" rows. A sensor that reports on a topic also needs a rule in `link.yaml`, because without one nothing is a topic [checked: lk:docs/generator.md:144]. That is a fourth change.

**Rejected.**

- The build prompt's four functions `start`, `tick`, `on_command`, `on_event`. `on_command` gets an untyped command. `tick` fights sleep. "Tick" and "event" are Link's words.
- The owner registers lambdas on Link's generated service directly, as Link's own examples do. The owner would have to learn Reply, Busy, kept replies, Limits and pump.

## 6. Commands

**Decision.** Two forms, each where it fits.

- The **general device commands** that every device has (information, pins, restart) are **one method with a `oneof`** (form B in `design/commands`).
- A **product's own service** has **one method for each command** (form C).
- Form A, an enum with the body as bytes, is rejected.

This is the owner's starting point. The comparison in `design/commands` tried to argue for C everywhere. It failed on one rule of Link.

### The rule that decides

All services of an application share one table and one `link.lock`. Link's generator says so [checked: lk:docs/generator.md:823]:

> "One application, one run, one table. All services of one application that share a link are generated in ONE run ... with one link.yaml and ONE link.lock: one id table, one names digest and one schema digest for the link."

At the handshake each side knows both table sizes. The usable ids are those of the shorter table, and only if it is a prefix of the longer one [checked: lk:docs/spec.md:789]:

> "The agreed count is m = min(n_A, n_B); the usable ids are 32..31+m." ... "An older table is a prefix of a newer one (ids are never reused), so its ids keep working; a diverged table disables all ids."

A table that differs in a row both sides have gives agreed count 0, and every id is rejected [checked: lk:docs/spec.md:795, "Diverged" row].

A general tool (the control tool, a phone app) knows only the general commands. What that means for each form:

| | form B (one method) | form C (a method for each command) |
|---|---|---|
| the tool's table | **one row**: the first row of every device's `link.lock`, for ever. It is a prefix of every product's table. | N rows, one for each general command |
| a new general command | a new member of the `oneof`. **The table does not change.** | the tool has N+1 rows. Every older product has its own row at position N+1. The tables diverge. **No id works.** |
| can the general commands grow? | yes | no |

So B is the only form in which the general commands can grow. The template's `link.lock` starts with that one row. The comparison made it: id 32, a call, `commands.b.v1.Device.ExecuteCommand`, one row [checked: CM:gen/b/link/link.lock, 10 lines, one row]. The names of the real general service are step 3's.

**Open:** the rule bites every standard service, not only commands. If settings or update were services with several methods of their own, a method added later would diverge older products from a tool that has the new row. LN item 7 speaks of commands only. How step 3 shapes the settings and the update service is not decided here.

### The measured table

Every number was measured on this computer by the command in the last column, or is Link's own number. "Compiled" is not "tested". Nothing ran on a board. [M1] to [M8] are the commands at the end of CM:README.md.

| what | A | B | C | mark |
|---|---|---|---|---|
| Link ids (methods) | 1 | 1 | 6 | [measured: M1] |
| kMaxMessage, bytes (Link's number) | 295 | 245 | 312 | [measured: M1]; see the Open below |
| Link output (c+cpp): lines | 667 | 667 | 1,350 | [measured: M1] |
| nanopb output: lines | 859 | 1,053 | 980 | [measured: M2] |
| hand-written code lines of the form files (54 more shared by all) | 110 | 93 | 123 | [measured: M8] |
| wire bytes, WritePin pin 5 high: request / reply | 8 / 4 | 6 / 4 | 4 / 0 | [measured: M3] |
| wire bytes, ReadPin pin 5: request / reply | 6 / 8 | 4 / 6 | 2 / 2 | [measured: M3] |
| wire bytes, GetInfo: request / reply | 2 / 29 | 2 / 27 | 6 / 29 | [measured: M3] |
| wire bytes, a batch of ReadPin, WritePin, ReadPin: request / reply | 30 / 32 | 22 / 26 | 20 / 22 | [measured: M3] |
| code, Cortex-M33, -Os, linked, bytes | 9,184 | **8,544** | 9,824 | [measured: M4] |
| code, this Mac arm64, -Os, dead-stripped, bytes | 15,568 | **14,684** | 19,261 | [measured: M5] |
| of that, dispatch and codec glue, bytes | 1,784 | **806** | 2,207 | [measured: M4, link map] |
| sizeof of the largest request / reply struct, Cortex-M33 | 292 / 292 | 144 / 232 | 136 / 290 | [measured: M6] |

What the numbers contain. The wire bytes are the payload only, not Link's header. The code number is text and read-only data after `ld --gc-sections` from the registration function. It holds the nanopb tables, the reachable part of the nanopb runtime, the codec glue, the dispatch and the Link C++ templates. It holds **no** Link core (21,447 B on a Cortex-M4 with streaming, the repository's own number, not measured here), no libc, no stub bodies, no stack use. No board; the Cortex-M33 is GCC 14.3 of the Zephyr SDK with `-fno-exceptions -fno-rtti` [checked: CM:README.md:51-54, 108-109]. Form C's numbers include `GetCapabilities` and `ExecuteBatch` (6 ids), and a product service does not use the batch.

**Which form is smallest where.**

- **Code: B is smallest, C largest.** B 8,544 B against C 9,824 B on the Cortex-M33 (C is 15% more), and 14,684 B against 19,261 B on the Mac (31% more) [estimate: arithmetic on the table]. B's dispatch is 806 B and C's is 2,207 B.
- **Messages on the wire: C is smallest** for WritePin, ReadPin and the batch. B is smallest for the GetInfo reply (27 against 29).
- **RAM of the largest structs: B is smallest** (144 and 232 bytes).
- Hand-written lines: B fewest (93), C most (123).
- A is never smallest. It also has no types between the command and its body.

**Open:** Link says kMaxMessage is 245 for B. nanopb says the largest `ExecuteCommandResponse` is 381 [checked: CM:README.md:97]. If the nanopb bound were the true one, a big reply would fail to encode (TooLarge). The cause is not found. The comparison guesses that nanopb counts 10 bytes for each `int32` in a list and does not read the `buf.validate` range [estimate: CM:README.md:97]. A and C agree with nanopb. This is LN item 3c.

### What B costs, and what we do

- **Kiln sees one method.** So lint and kiln's facts do not see the commands. Form B passes `kiln -D warnings` [measured: `cd <scratch copy of design> && kiln -D warnings -I . commands/b`, kiln 0.3.0, exit 0; so does A]. Its input messages are named `*Args` (`ReadPinArgs`, `RestartArgs`) because a name like `GetInfoRequest` triggers the rules for standard methods: with the four `*Args` renamed to `*Request` in a scratch copy, kiln exits 1 with `core::0131::request-name-required` on `GetInfoRequest` [measured]. **The `*Args` names are a way round the rules, not a pass of them.**
- **One deadline and one repeat rule for all commands.** The general commands are ours, so the library knows which of them are safe to repeat.
- **The device cannot say which unknown number came.** The reply is `OUTCOME_UNKNOWN_COMMAND` with no number. A field 7 from a newer host decodes as "no member set" [measured: CM:README.md:74, M3]. The host knows what it sent.

### What C gives a product service

- One typed member function for each method. Part 5 maps it directly.
- Kiln checks each method.
- The proto says for each method what is safe to repeat (`idempotency_level`).
- An unknown method costs no code. Link answers Unimplemented. The host can see from the agreed count that an id is beyond the device's table [checked: CM:README.md:74, 76].
- The table grows at its end, and `link.lock` keeps old ids [checked: lk:docs/spec.md:789].
- Form C failed kiln with two findings: `core::0131::synonyms` (`ReadPin`) and `core::0136::verb-noun` (`Restart`). Both are names of the test proto [measured: `kiln -D warnings -I . commands/c`, exit 1, those two]. The real product protos follow the rules. Blink does: exit 0 [measured: `kiln -D warnings -I .` in a scratch copy of `examples/blink/proto`, kiln 0.3.0].

### Why not A

Bodies are bytes. The test accepted a ReadPin command with a WritePin body and returned OK [checked: CM:README.md:84, measured by M3]. The compiler cannot see a wrong body. A's code (9,184 B) is also larger than B's (8,544 B).

### The four things

| | B, the general commands | C, a product's service |
|---|---|---|
| **unknown command** | Reply `OUTCOME_UNKNOWN_COMMAND`. The number is lost. | No code of ours. An id above the agreed count is refused by the host's sender: nothing is sent. If it arrives, the device answers UNKNOWN_ID and the host call ends Unimplemented. A known id with no handler is NO_HANDLER, also Unimplemented [checked: CM:README.md:74; lk:docs/spec.md:789]. The sketch shows the second case: `BlankAppAnswersUnimplementedToSwitchLed` passed. The first case was not run. |
| **list what a device supports** | `ListCommandsArgs`. The reply (12 bytes in the test) lists field numbers; the batch field is not valid in a step [measured: M3]. | `GetCapabilities` with the name "capabilities": request 14 bytes, reply 22 [measured: M3]. The host also sees the agreed count at the handshake [checked: CM:README.md:76]. |
| **several commands in one request, a result for each** | A batch of up to four steps. The reply has one result for each step [measured: M3]. | Link has no unit of several requests [checked: CM:README.md:78]. The host sends one call after another. |
| **a command that takes longer than one reply** | Reply "accepted" at once. The result is read later or published. Restart: accepted, then the session ends, and the host reads the information again. | The same. |

What Link offers today for a long call [checked: CM:README.md:80]:

- A call may last 1 to 2,097,151 ms [checked: lk:docs/spec.md:462, 498]. The generated default is 5,000 ms.
- A handler may keep its Reply and answer later [checked: rt:link/include/tpp/link/cpp/call.hpp:84].
- Server streams are built into the C and C++ layers since 27 December [checked: LD Part 1 row 1; rt:link/include/tpp/link/cpp/base.hpp:99-118]. They cost about 2.9 kB of code on a Cortex-M4, by the repository's own number [checked: the README.md of runtime-cpp, line 410; not measured here]. They are tested on a computer by the repository's word (359 cases of the streaming vectors and eleven test files) [checked: LD Part 1 row 1]. We did not run them.
- Restart cannot answer later. The restart ends the session, and open calls end Unavailable [checked: lk:docs/spec.md:758].

A product service may use a stream later. It would be one more method in form C. In B it would be a second method beside `ExecuteCommand` [estimate: CM:README.md:80].

### Rejected

- **Form C for everything.** The general commands could not grow without diverging the table of every older product (above).
- **Form B for everything.** A product's commands would be invisible to kiln. Part 5's mapping of one member function to one method would need a second dispatch inside the one method.

## Payload code

**Decision (recommended; the owner decides).** Protobuf through nanopb is the default. FlatBuffers is the second codec, later, with its Verifier always on. Cap'n Proto is out for devices.

The evidence is in `docs/notes/P-payload.md` (PP) with its own marks. One test message pair (`pin`: a request of 3 fields and a reply with a text of 15 or 32 bytes) was used for every format. **One message pair does not show where the formats cross** [checked: PP §4, caveat b].

| | protobuf, nanopb | FlatBuffers (C++) | Cap'n Proto (C++) |
|---|---|---|---|
| maintained runtime and licence | nanopb 0.4.9.3, changelog 2026-11-11, zlib [checked: PP §1] | flatbuffers v26.12.11, Apache-2.0. For C: flatcc 0.6.4 (2026-09-16), **not on disk** [checked: PP §1; published: https://api.github.com/repos/dvidelabs/flatcc/releases/latest] | libcapnp and libkj 1.6.1, MIT. The C runtime is archived (2023) [checked: PP §1] |
| heap | none unless `PB_ENABLE_MALLOC`. Strings need a size in `.options` [checked: PP §2] | the default builder uses `new`. With a fixed-arena allocator a valid encode and decode made 0 calls of `operator new` [measured: PP §2, heapcount] | 0 `operator new` calls on a valid message with a stack segment (malloc not counted) [measured: PP §2] |
| exceptions and RTTI | C: none, no C++ library [checked: PP §2] | built with `-fno-exceptions -fno-rtti` for host, Cortex-M33 and rv32; needs the C++ headers `<string>`, `<vector>`, `<memory>` [measured: PP §2] | written for exceptions; a fatal error calls `abort()`. **Cannot be built for a microcontroller** as is: `kj/mutex.h` includes `<pthread.h>` [measured: PP §2] |
| hostile input | 100,000 mutated copies each of request and reply under ASan and UBSan: no error. The decode checks bounds itself [measured: PP §3] | with the Verifier: no error, 82k of 100k rejected. **Without it: an AddressSanitizer SEGV** on the first bad offset [measured: PP §3] | no sanitizer error, but 52 to 57% of mutated inputs made KJ throw: `abort()` or a default without exceptions [measured: PP §3] |
| encoded bytes, request / reply (text 15) / reply (text 32) | **6 / 23 / 40** | 28 / 52 / 72 (32 / 56 / 76 from the `.fbs` that Buffers emits today) | unpacked 24 / 48 / 72; packed 8 / 30 / not measured [measured: PP §4] |
| code size, Cortex-M33, -Os, objects (encode and decode of both messages) | 6,984 B (5,628 B with `PB_BUFFER_ONLY` and `PB_NO_ERRMSG`) | **2,710 B** with the Verifier (1,898 B without) | 2,984 B **without** the runtime, which cannot be built: a floor [measured: PP §4] |
| what Buffers generates today | nothing: a nanopb output of Buffers is proposal 0029, Draft [checked: PP §5] | a `.fbs` schema; C++ through `flatc`; C through `flatcc`, "new in this version", not run (`flatcc` is not on disk) [checked: PP §5] | a `.capnp` schema; C++ only; no C [checked: PP §5] |
| what Link's generator accepts today | **yes**: ids, sizes and type names are made for protobuf and nanopb names [checked: PP §6] | no. `link.yaml` refuses it [checked: lk:plugin/src/config/mod.rs:103-106] | no |
| what the other end needs | Kotlin phone: the adapter is built [checked: lk:docs/generator.md:2430-2441]. No Link runtime in Go or Rust today [assumed: PP §7, only the README was read] | Kotlin: a round trip in Buffers' own tests, but its `kotlin-kmp` fails [checked: PP §7; Buffers' results for its test schemas, not ours] | Kotlin: `capnpc-java` aborts on the service interface [checked: PP §7] |

Why nanopb is the default:

- **The smallest messages matter.** A Link packet on Bluetooth can be as small as 20 bytes [checked: lk:docs/spec.md:284]. Its packet header is 3 bytes and the message header comes on top [checked: lk:docs/spec.md:402]; for a short reading the spec counts a 4-byte header [checked: lk:docs/spec.md:1006]. So a packet holds about 16 payload bytes: 23 bytes is two packets and 52 bytes is four [estimate]. (PP §8 cites spec.md:748 for the 3 bytes; that line is about SETUP, so the cite is not used here.)
- **Plain structs.** nanopb gives plain C structs, so the application is the same in C and C++ (part 5).
- **The proto is the schema.** There is no second schema to keep.
- **Link's generator computes sizes and names types for protobuf only** [checked: lk:plugin/src/model/sizes.rs:1; lk:plugin/src/names.rs:25-27]. The runtime is ready for any codec; the generator is not.
- **No heap, no C++ library, bounds checked inside the decode.** There is no separate step to forget.
- **Cost:** the `.options` files are written by hand until Buffers writes them. nanopb's fixed code is 5.6 to 7.0 kB.

**What speaks for FlatBuffers.** Smaller code for a few messages: 2,710 B against 6,984 B for one message pair. It is also faster on the host (85 to 105 ns against 203 to 237 ns for a reply, one CPU thread of this Mac [measured: PP §4]; the host number says nothing about a Cortex-M). Because FlatBuffers is header-only, its code grows with each table, and nanopb's library cost is fixed. **One message pair does not show where the two cross** [checked: PP §4, caveat b]. The Verifier must always be on.

### Does the application stay the same when the codec changes?

Yes, if it sees plain structs.

- With nanopb it does today.
- For FlatBuffers, a generator would have to write the same plain structs and the functions that pack and unpack them. **Nobody generates that today.** Buffers writes schemas only, and Link names `*.pb.h` types [checked: PP §8].
- Link's generator refuses another codec [checked: lk:plugin/src/config/mod.rs:103-106]. It writes the protobuf id itself [checked: lk:plugin/src/emit/cpp_service.rs:107; lk:plugin/src/emit/table_c.rs:48]. It computes sizes for protobuf only [checked: LN item 3d].
- So the application API does not change with the codec. The tooling under it must grow first.

### proto3 and editions

Our protos are proto3. `kiln -D warnings` passes on Blink with no rule turned off [measured: `kiln -D warnings -I .` in a scratch copy of `examples/blink/proto`, kiln 0.3.0, exit 0].

The same Blink in edition 2023 (`design/editions`) gives the same bytes. The request and the reply for `name: "led" on: true` are `0a036c65641001` in both files; for `on: false` both send `0a036c6564` [checked: ED:README.md:38-40]. It needs one feature line: `option features.field_presence = IMPLICIT;` [checked: ED:README.md:4; ED:blink/v1/blink.proto:13]. Without it the edition file sends `0a036c65641000` for `on: false`. Kiln reports `core::0191::proto-version` on the edition file at line 1, and the rule is left on [measured: `kiln -D warnings -I .` in a scratch copy of `design/editions`, exit 1, that one finding].

The design accepts both, with one rule for the generator. nanopb 0.4.9.3 reads an edition file, but it does not apply a feature that is set for the whole file: with the file-level line above it writes `bool has_name;` and `bool has_on;` into `blink_v1_Led`, as for proto2 [measured: nanopb on `design/editions/blink/v1/blink.proto`, exit 0, 5 `has_` lines in `blink.pb.h`; checked: `embedded/.toolchains/nanopb/generator/nanopb_generator.py:642-651`, it reads the feature of the field only]. With such a struct the same `app.hpp` compiles and sends no `on` field, because nothing sets `has_on` [assumed: read from the struct, not run]. Two things were tried on copies, and each gives a `blink.pb.h` that is byte for byte the proto3 one: the feature written on every field, or one line `blink.v1.* proto3:true` in the `.options` file [measured: `diff`, 0 lines, both]. So the later generator writes that `.options` line from the resolved feature of each field. Until then an edition file needs it by hand. The generated code for the edition file was not compiled or run.

## Blink, all the way through

### The proto

The file is `examples/blink/proto/blink/v1/blink.proto` [checked: EX:proto/blink/v1/blink.proto:1-77]. Here are the service and the three messages **without the options** (shortened by hand from lines 17 to 76; the field and method names, numbers and types are the file's):

```proto
service Blink {
  rpc GetLed(GetLedRequest) returns (Led);
  rpc SwitchLed(SwitchLedRequest) returns (Led);  // idempotency_level = IDEMPOTENT
}

message Led {
  string name = 1;  // always "led"
  bool on = 2;
}

message GetLedRequest {
  string name = 1;
}

message SwitchLedRequest {
  string name = 1;
  bool on = 2;
}
```

The file is **77 lines**, 52 of them without blank lines and comments [measured: counted by script]. The AIP rules ask for a resource (`Led` with a pattern), a `name` field, and HTTP options on each method. The name "led" costs 5 bytes in each message (the tag, the length and three letters: `0a036c6564`) and one string compare on the device [checked: ED:README.md:38; SK:would-generate/blink.app.hpp:71].

### firmware.yaml

```yaml
# Blink, as the owner writes it. The generator reads this and the proto; the owner writes only app/app.hpp.
firmware: v1
name: blink
proto: proto/blink/v1/blink.proto
build:
  board: esp32s3        # the name of Link's board folder
  framework: esp-idf
  transports: [serial]
wiring:
  led:
    part: output
    pin: 2              # ASSUMED: any free output pin; check it against the real board
    safe: off           # the level the runner gives the pin at start
```

Nothing reads this file today. The pin is assumed [checked: EX:firmware.yaml:12].

### app.hpp

It is in part 5, in full: 20 lines, 14 of them code.

### From power on to the first message

Each step has the life state of part 4 and the test of `design/blink/test/blink_test.cpp` that shows it. "Not shown" means no test shows it.

| # | state | what happens | shown by |
|---|---|---|---|
| 1 | **Boot** | The LED pin becomes an output at its safe level (off) before the first message. `Runner::start` calls the part's `start()`, which calls `tpp_hw_pin_setup(2, OUTPUT, 0)` in one action [checked: SK:fw/runner.hpp:76-85; SK:fw/parts.hpp:26-30]. | test 1 `BootPutsPinAtSafeLevelBeforeFirstMessage` (lines 26-41): an output, level 0, one write, nothing sent yet, and a pin outside the wiring is refused. The state machine itself (reading the reset reason and the crash count) is not in the sketch. |
| 2 | **Check** | Nothing to check in Blink: no storage, no claim, no part that can say "faulty". | not shown |
| 3 | **LinkWait** | The transport of `firmware.yaml` (serial) is opened. The runner waits. The wait is not bounded, because Blink watches no pin. | The sleeping is shown on the memory wire by test 4 `RunSleepsUntilAPostWakesIt` (lines 90-120): one round, then blocked for 200 ms, then one more round for a post. Serial and the state LinkWait: not shown. |
| 4 | the computer connects | Link's handshake ends in Open. The state is **Running**. | tests 2, 3, 5, 6 and 7 open the link (`RunOpen`); test 4 waits for the Open state. The handshake is Link's. Running as a state of our machine: not shown. |
| 5 | **Running** | The computer calls `SwitchLed` with `name: "led" on: true`. The request is 7 bytes: `0a036c65641001` [checked: ED:README.md:38]. | test 2 `HostSwitchesTheLedAndReadsItBack` (lines 43-65) sends it. It does not check the bytes. |
| 6 | | The base decodes the request with nanopb and checks that the name is "led" [checked: SK:would-generate/blink.codec.hpp:35-40; SK:would-generate/blink.app.hpp:59-63, 71]. | test 2 (the reply carries the name "led", line 52). A wrong name (answered InvalidArgument): not shown. |
| 7 | | `App::SwitchLed` runs: `parts.led.set(request.on)`, which calls `tpp_hw_pin_write(2, 1)` [checked: SK:app/app.hpp:14-19; SK:fw/parts.hpp:32-35]. | test 2: the level is 1, two writes in all, the second is not the pin-setup call (lines 53-56). |
| 8 | | The reply: the base writes the name "led" and answers `reply.ok(led)` with on = true [checked: SK:would-generate/blink.app.hpp:75-79]. | test 2 (lines 49-52): status Ok, on, name "led". `GetLed` then agrees (57-60). |
| 9 | **Running** | `run_due` returns `UINT64_MAX`. The task sleeps. | test 3 `NothingRunsWhileNothingHappens` (lines 67-88): 3,600 simulated seconds, no packet, no handler run, no pin write. Test 4 shows the sleep on the signal. |

Also shown, off the path: a method that is not written is answered Unimplemented (tests 5 and 7), and an alarm runs on time and the runner says when to come back (test 6) [checked: SK:test/blink_test.cpp:122-174, 135-159]. All 7 tests passed when run again [measured: `./blink_test` of the review build folder in the scratch area, "7 tests ran: 7 passed, 0 skipped, 0 failed"].

### What the owner wrote, in numbers

| file | lines | code lines |
|---|---|---|
| `app/app.hpp` | 20 | **14** |
| `firmware.yaml` | 13 | 12 |
| `blink.proto` | 77 | 52 |
| together | 110 | 78 |

[measured: counted by script; the sketch README says 14 for `app.hpp`]. The limit of the brief is "about 20 lines of my own code". **The C++ meets it**: 14 code lines, or 20 with comments and blank lines. **All the owner writes does not**: 78 code lines with the proto and the wiring. The proto is long because of the AIP rules. The wiring is 12 short lines.

### What ran and what did not

- **Ran:** the sketch ran on this Mac, over Link's memory wire, with a simulated chip (`sim/`). A C++ device and a C++ host. 7 of 7 tests passed. Real tool output: `protoc-gen-link` and nanopb.
- **Did not run:** a serial port, an ESP32-S3, a framework (`esp-idf` or Arduino), a generator, anything that reads `firmware.yaml`, the hand-over queue (the sketch's post is a one-producer ring), an interrupt, a second thread other than in test 4, power use, sizes in bytes, timing on a board [checked: SK:README.md:44-47].
- **The pin is assumed.** `pin: 2` is a guess. The on-board LED of an ESP32-S3 DevKitC is an addressable RGB LED, not a plain one [assumed, from memory, not checked]. This is a first-hour risk to settle in step 3.

## Decisions for the owner

Each decision is made as in the middle column. The owner may change it. The last column says what a change costs later, in plain words. All costs are [estimate].

| decision | recommended | cost to change later |
|---|---|---|
| **payload default** | protobuf through nanopb. FlatBuffers second, later, with its Verifier always on. Cap'n Proto out. | The application does not change if it sees plain structs. The tooling does: Link's plugin must accept another codec, and a generator must write plain structs for it (LN item 3d). That is work in two repositories. No device in the field is touched until it is re-flashed. |
| **command forms** | B (one method with a `oneof`) for the general commands. C (a method for each command) for a product's service. | From B to C for the general commands is **hard once products are in the field**: the table of every older product would diverge from a new tool. From C to B for a product service is moderate: its member functions would need a second dispatch. |
| **events, not tick** | The application is called when something happened or an alarm is due. | Low. A tick is one alarm with `every(period)`. The reverse cannot be built. A tick model keeps the chip awake and fights deep sleep. |
| **hw as C functions, time from Link's os layer** | About twenty `tpp_hw_` functions. Time and the wait are Link's `tpp_os_*`. | Moderate. Wrapping time later means two clocks to keep in step and a second port of the os layer for each framework. Arduino cores with no RTOS need a new os port either way (LN item 5). |
| **Arduino libraries make a project Arduino only** | `libraries:` in `firmware.yaml`. Check (a) allows exactly those headers. Such a project gives up goal 2. | One project and one library at a time: to regain goal 2, the part that uses the library is rewritten on `tpp_hw_` functions. The cost grows with the number of libraries. |
| **proto3 for our own protos, editions accepted** | Our protos stay proto3, so kiln passes with no rule off. An edition file works when its presence features match proto3 and the generator tells nanopb so. | Low for one proto: the wire bytes are the same. Moving our own protos to an edition means kiln reports `core::0191::proto-version` on every file until kiln changes; the rule is not turned off. |
| **first board** | ESP32-S3 on ESP-IDF, over serial. Which S3 board, and so which LED pin, is not settled. | Low: one row of the wiring. A board whose LED is an addressable RGB LED needs a part for it, or an LED on a free pin [assumed]. |
| **the 50 ms latency until Link has a wake** | A build option, 50 ms as a first value, used only when a pin watch or another post source exists. | Low: it is one number. The cost it has is on the battery: 20 wake-ups a second until LN item 1 is done. Not measured. |
| **PING only while an output needs the link** | The runner sends Link's PING every `safe_after` / 2, only while the link is open and an output marked "needs the link" is away from safe. | Low in code: it is a rule of the runner. The battery cost is a wake-up every `safe_after` / 2 for a device that has such an output. Not measured. |

## Not checked

This list merges the lists of parts 1 to 4 with what is new.

**Everything**

- **Nothing ran on a board.** The sketch (`design/blink`) was built and run on this Mac. The comparison (`design/commands`) was compiled and its host test ran on this Mac. Everything else in this document was read. "Compiled" is not "tested". "Ran on this computer" is not "ran on a board".
- The vendor pages were read through a summarising fetch tool. A quote is the tool's reading, not the page [QH header]. Arduino reference pages on arduino.cc returned empty. The arduino-pico SPI and `attachInterrupt` pages, and the `delay()` source, were not read. STM32duino, nRF and Mbed cores were not read.
- Most lines of the notes about the Pico SDK and Zephyr were not opened again. Only the lines listed under "How to read the marks" were.
- Facts that rest only on yesterday's notes are marked [assumed: from yesterday's notes] and were not read again: the ESP-IDF version of the Arduino release, about 60 lines for a Zephyr board, Channel Sounding, the Pico 2 W `retained_mem`.
- Values marked [assumed] or [estimate]: 50 ms latency, 10 ms handler guide, `safe_after` 5 s, 3 crashes, 10 minutes, `safe_retry` 1 hour, about 200 lines for the Pico store, 2 to 4 kB for a task stack, 20 wake-ups a second, 19.9 s to safe.

**Hardware and frameworks (parts 1 to 3)**

- The ESP32-C6 pages other than sleep modes. The IDF default of `PM_ENABLE`. The sdkconfig inside the arduino-esp32 4.0 prebuilt libraries.
- Whether Link's UART port can open a UART that Link does not use, and whether `tpp_board_uarts` takes rows from our wiring. The second UART is step 3's.
- Any current, wake time, flash-erase time, or the real cost of 20 wake-ups a second. Nothing is measured. The only numbers are the Raspberry Pi header table [published].
- ISR-callability of Zephyr calls beyond the ones marked `@isr_ok`. Open-drain pin modes on every framework.
- Whether `tpp_hw_sleep_allow` can let the Pico sleep at all under FreeRTOS (tickless idle is "likely non-functional" and off in Link's example).
- Whether the hand-over queue holds up with our record size and rate. Its tests ran on a computer only. The sketch's post is a one-producer ring, not Link's queue.
- Whether a write of the crash count survives a watchdog or brown-out restart on each chip. The Pico store is not designed.

**Application and life (parts 4 and 5)**

- The life state machine, the PING of "No keep-alive" and the latency bound are not in the sketch. Nothing tests them. The sketch has the first act of Boot and nothing else of part 4.
- `started()`, `link_up()`, `link_lost()` and `publish`: no test calls them. The parking outline was compiled and not run. Its logic has no test.
- Whether Link's `Limits::parked` equal to `max_calls` always keeps a reply (LN item 8). No test fills every kept place, so "the method runs twice" is read from the code, not run.
- Check (a) reads direct includes only (part 5, Open). Checks (b), (c) and (d) are not written. `libraries:` is read by nothing.
- Link's generated service class works with a hand-written base in the sketch. It is not checked with a generated base, because no generator exists.
- An idle open link has no finite deadline: shown on the memory wire by test 3 (3,600 simulated seconds). Not shown on a real transport.
- `app/app.hpp` reaches `tpp/hw.h` and Link headers through the base.
- The pin of Blink is a guess. The on-board LED of an ESP32-S3 DevKitC may not be a plain one [assumed, from memory].

**Commands and payload (part 6, "Payload code")**

- In the commands comparison the Link core was not built or run. The unknown-id, handshake and prefix claims are from the spec and the headers, not from a run over a wire. `serve()` was compiled and linked into the sizes, not run. The C output of `protoc-gen-link` was made, not built [checked: CM:README.md:104-111].
- Stack use of the handlers. libstdc++ and libc in the sizes. Command numbers above 255 on ARM (nanopb enums are one byte there).
- Link says 245 for the largest message of form B and nanopb says 381. The cause is not found (LN item 3c).
- Server streams were not run by us. The repository's tests were not run.
- How step 3 shapes the settings and update services against the one-table rule.
- Anything on a board for the payload formats. RAM and stack of each. `flatcc` and `c-capnproto` (not on disk). Cap'n Proto without exceptions at run time. The Buffers rewrite (read, not built). More than one message pair. Link with a codec other than protobuf (read only). Go and Rust beyond Buffers' README. Which phone Bluetooth stack [checked: PP §9].
- The nanopb output for the edition file was generated and compared as text. It was not compiled or run. Edition 2024 was not tried with nanopb.

**Download to approve.** None was needed to write this document. Nothing was fetched. Two downloads would close a question:

| name | source | licence | size | closes |
|---|---|---|---|---|
| esp32-arduino-libs, the release for ESP-IDF 5.5 | github.com/espressif/esp32-arduino-libs | per repository, not read | not known | whether the prebuilt Arduino libraries have power management |
| flatcc 0.6.4 | github.com/dvidelabs/flatcc | Apache-2.0 [published, via PP §1] | not checked (estimate: under 5 MB) | whether Buffers' C output for FlatBuffers works |
