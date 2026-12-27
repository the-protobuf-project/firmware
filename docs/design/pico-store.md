# Named storage on the Pico

**Status:** draft, step 3 (Depth). It closes the open point "Open (store on the Pico)" of part 2 in [shape.md](shape.md). The flash area was moved after the first draft (below): the lead found that the first place overlapped BTstack's flash bank. **Design only. Nothing was written, built or run, and nothing ran on a board.** "Compiled" is not "tested".

**What was read.** The Pico SDK 2.3.1 on this computer (SDK = `src/rp2_common`, `src/rp2350`, `src/boards` of it) and FreeRTOS-Kernel V11.3.3 (FRK, its RP2350_ARM_NTZ port). Link as the snapshot runtime-cpp `ae96e81` (rt:) and link `60d1346` (lk:). Flash numbers come from a search summary of a Winbond datasheet (see the table of times); no datasheet was opened. Marks are those of [design.md](../design.md) ("How to read the marks").

---

## Named storage on the Pico

**Decision.**

1. **Where.** 4 sectors of 4096 bytes (16 kB), placed **below** the Bluetooth stack's own flash bank. On the Pico 2 W (4 MB) the store is `0x3F9000` to `0x3FD000`: it ends where BTstack's bank begins. The flash map of the board (part 15, [folders-build-flash.md](folders-build-flash.md), B.3) names this area and refuses overlaps.
2. **Format.** A log. One record is one 256-byte flash page, written by one `flash_range_program` run. A record has a CRC. The newest valid record of a key wins. A sector has a header page.
3. **A put** writes one new page. Old data is never changed in place. A power cut leaves the old record or the new one, never a mix.
4. **Room.** Up to 8 keys at a time, a value of at most 240 bytes. The sectors are used in turn, and the oldest is cleaned and erased when the open one is full.
5. **Safe writing.** Each erase and each page program is one `flash_safe_execute` run.
6. **Link's FreeRTOS setting.** One CPU (`configNUMBER_OF_CORES 1`, as Link's example has it) and `PICO_FLASH_ASSUME_CORE1_SAFE=1` in the Pico build. CPU 1 is never started.
7. **We write it ourselves**, about 250 lines of C [estimate], behind the three `tpp_hw_store_*` functions.

### Why part 2's reading needs a correction

Part 2 says `flash_safe_execute` works only with FreeRTOS SMP on two CPUs, or with multicore started. That is true as far as it goes. It misses the flag that makes one CPU work. What the sources say:

- Link's Pico example runs FreeRTOS on **one** CPU [checked: rt:link/platforms/boards/pico2w/examples/config/FreeRTOSConfig.h:1-6, 12].
- The kernel port it uses, RP2350_ARM_NTZ, is an **SMP** port that can run on a single CPU. It links `pico_multicore` and sets `LIB_FREERTOS_KERNEL=1` and `FREE_RTOS_KERNEL_SMP=1` [checked: FRK/Community-Supported-Ports/GCC/RP2350_ARM_NTZ/README.md:3-10; library.cmake:34-45].
- With those, `flash_safe_execute` uses the multicore lockout, finds that CPU 1 was never prepared, and asserts in a debug build or answers PICO_ERROR_NOT_PERMITTED [checked: SDK pico_flash/flash.c:174-194; pico/flash.h:35-44, 89-92]. The SDK lists this case among those where safety is not guaranteed: FreeRTOS SMP with one CPU [checked: pico/flash.h:37-39].
- The way out is in the same file: `PICO_FLASH_ASSUME_CORE1_SAFE=1` says CPU 1 never uses flash. `flash_safe_execute` then only disables interrupts on CPU 0 [checked: pico/flash.h:99-102; flash.c:108-117, 138-140, 201-204].

So the store works with Link's example setting and one compile definition. The definition is a promise: **CPU 1 is never started.** Two guards: the store's source stops the build when `configNUMBER_OF_CORES` is not 1 [decision], and the build check of the project looks for `multicore_launch_core1` [decision; the check is not written].

### Where in flash

| item | value | mark |
|---|---|---|
| sector, page | 4096 and 256 bytes | [checked: SDK hardware_flash/include/hardware/flash.h:45-47] |
| flash size | 4 MB on the Pico 2 W | [checked: SDK src/boards/include/boards/pico2_w.h:77] |
| store | 4 sectors, from `0x3F9000` to `0x3FD000`: the offset of BTstack's bank (`PICO_FLASH_SIZE_BYTES - 4096 - 8192` = `0x3FD000`) less 16384 | arithmetic |
| BTstack's flash bank | two sectors, `0x3FD000` to `0x3FF000` by the SDK default on RP2350. The Pico build sets `PICO_FLASH_BANK_STORAGE_OFFSET` to the bank area of the flash map, so that the two are never one place. The SDK itself keeps the last sector (`0x3FF000` to `0x400000`) free for a workaround of the RP2350 erratum E10 | [checked: SDK pico_btstack/include/pico/btstack_flash_bank.h:18-29] |
| the first draft's place | the last 16 kB of the flash. It overlapped the bank and the spare sector. **Removed.** No text of this design uses it any more | [checked: the same lines] |
| the image and the update slots (part 12) | below it, from `0x2000` (part 15). A link-time check says that `__flash_binary_end` is below the store | [checked: SDK pico_standard_link/script_include/section_flash_end.incl:9 defines the symbol] |
| reading | straight through the flash mapping, at the no-cache alias (`XIP_NOCACHE_NOALLOC_BASE` 0x14000000 + offset). No flash command is needed to read | [checked: SDK rp2350/hardware_regs/include/hardware/regs/addressmap.h:27] |
| size check at Boot | read the JEDEC id with `flash_do_cmd` (command 9Fh) and compare the capacity byte with `PICO_FLASH_SIZE_BYTES`. A mismatch makes every store function answer UNSUPPORTED. | the SDK advises `flash_do_cmd` for start-up only, before the application runs [checked: hardware_flash/flash.h:137-144]. The capacity byte is log2 of the size in bytes [assumed: JEDEC convention, from memory] |

The size check exists because a board whose real flash is smaller than the header says would write over its own program.

### The formats

**Sector header** (page 0 of each sector, 256 bytes, the rest 0xFF):

| field | size |
|---|---|
| magic | 4 |
| format (1) | 2 |
| sector index 0 to 3 | 2 |
| `open_seq`: counts every opening of a sector, so the sector with the largest value is the open one | 4 |
| CRC-32 of the above | 4 |

**Record page** (pages 1 to 15 of a sector, 256 bytes):

| field | size |
|---|---|
| magic | 4 |
| `key` (1 to 0xFFFE) | 2 |
| `len` (0 to 240; 0xFFFF is "erased") | 2 |
| `seq`: counts every record written, larger than all before | 4 |
| CRC-32 of `key`, `len`, `seq` and the `len` data bytes | 4 |
| data, then 0xFF to the end of the page | up to 240 |

CRC-32 is the usual one (polynomial 0x04C11DB7, reflected), in software [decision]. A page is **free** when all 256 bytes are 0xFF. A page that is not free and has a bad CRC is **dead**: it is skipped and not used again until its sector is erased.

A sector is **blank** (a spare) when it is erased and has no header. A sector with no valid header that is not blank is **dirty**: an erase or a header write was cut. It is erased again at the next Boot.

### The operations

All run on the runner task, never from an interrupt (part 2: the store functions are not interrupt-safe). Return codes are Link's [checked: shape.md part 2, list of codes from rt:link/include/tpp/link/codes.h:33-62].

**Mount** (at Boot, with the watchdog armed): read the four headers. For each sector with a valid header, read its 15 pages, check the CRC of each page that is not free, and keep the newest record of each key in a RAM index (8 rows, about 100 bytes [estimate]). Erase every dirty sector. If there is no blank sector, run the clean-up (below) once. If there is no valid header at all, the device is new: erase the four sectors and open sector 0. Cost: reading 16 kB and about 60 CRCs [estimate: under 1 ms at 150 MHz]; erases only after a cut or on first use.

**Get(key, buffer, len):** index lookup, copy from the flash mapping, check the CRC again. NOT_FOUND when the key is absent or erased. BUFFER_TOO_SMALL (and `*len` set) when the buffer is short. IO when the CRC fails; that is counted as a store failure (part 11).

**Put(key, bytes, len):**

1. `len` above 240: TOO_LARGE. A ninth key: TOO_LARGE (Link has no better code; a name for "store full" is asked of Link in LINK-NEEDS entry 5, and until then TOO_LARGE stays).
2. When the new bytes equal the current value: return 0 and write nothing. This saves wear.
3. When the open sector has no free page: **roll** (below).
4. Build the 256-byte page in RAM (the page buffer is on the runner's stack, 256 bytes [estimate]). Program it with one `flash_safe_execute` run.
5. Read it back through the flash mapping and check its CRC. On a bad read-back the page is dead; try the next free page once; then answer IO.
6. Update the index. Return 0.

**Erase(key):** the same, with `len` = 0xFFFF. The key is absent from then on.

**Roll** (the open sector is full):

1. Open a blank sector: program its header with `open_seq` one above the largest. It is now the open sector.
2. **Clean the oldest full sector G:** for every key whose newest record is in G and is not an "erased" one, program a copy into the open sector (a new `seq`). There are at most 8.
3. Only when every copy has been written and read back: erase G with one `flash_safe_execute` run. G is now blank.

So there is always at least one blank sector after a roll, and at most 8 of the 15 pages of the new sector are copies, so at least 7 are free for puts. "Erased" records of G are dropped: G is the oldest sector, so no older record of that key exists elsewhere.

**A rule of order.** Copy first, erase last. The data is in two places, the old and the new, until the erase begins. That is what makes a cut harmless.

### What a power cut does

Flash only turns bits from 1 to 0 when programming, and a sector erase turns them all back to 1 [checked: hardware_flash/flash.h:96-98, 109-111].

| the cut comes | result at the next Boot |
|---|---|
| before the page program starts | the old record is the newest. **Old.** |
| during the page program | the page is torn: some bits are 0 that should not be, or the data is incomplete. Its CRC fails (a false pass is 1 in 2^32 [estimate]). The page is dead, the old record is the newest. **Old.** |
| after the program, before the index or the answer | the new record is valid and has the largest `seq`. **New.** The caller had no answer: it must read the key again. |
| during the header write of a roll | the header is torn: the sector is dirty, holds no record, is erased again. Nothing is lost. |
| during the copies of a clean-up | each copy is a whole record with its own CRC. G is still full and unchanged. Mount sees the copies (larger `seq`) and G's records. Newest wins. |
| during the erase of G | G has no valid header, or has a valid header and records that are partly gone. All its live records already have newer copies elsewhere. It is dirty or full-and-old, and the next Boot erases it (clean-up of a sector with nothing live is just an erase). |
| in the middle of an erase, several times in a row | each Boot erases again. Flash that was erased only partly can read differently from one read to the next. The header and the CRCs are checked on every Boot, so a sector in that state is never trusted. |

For each key there is always a record whose value was written whole, at any cut point. A key that was never put before the cut is absent. **Never a mix** is the claim; **it is a claim of the design, not yet shown**: the proof is the test below.

### Wear

Flash endurance is at least 100,000 program-erase cycles for each sector [published: Winbond W25Q32JV datasheet, revision K, read through a search summary]. The Pico 2 has a Winbond W25Q32RV, and the Pico 2 W datasheet names a Winbond flash of 4 MB [published: Raspberry Pi datasheets, read through a search summary]. A datasheet of the W25Q32RV was not found. The numbers below assume the same endurance [assumed].

**Per put.** One page programmed, plus the copies of a clean-up. The worst case: 8 live keys, a roll every 7 puts, so at most 1 erase and 8 extra pages for each 7 puts: **at most 1/7 of an erase for each put** [estimate: arithmetic on the design above]. The four sectors are erased in turn, so each gets a quarter.

| use | puts a year | erases a year, worst | for each sector | years to 100,000 |
|---|---|---|---|---|
| counters and records of a healthy device, 24 puts a day | 8,760 | 1,251 | 313 | about 320 |
| a settings command repeated once a minute | 525,600 | 75,086 | 18,771 | about 5 |
| the same, once in 10 seconds | 3,153,600 | 450,514 | 112,628 | **under 1 year** |

[estimate: all rows are arithmetic on the numbers above.] So the store itself does not limit the rate and **the callers must**: the settings of part 8 are written at most once a minute [assumed; decided in part 8, 8.4]. Part 13 counts the flash among the things an attacker can wear out, because the link has no authentication today: that one-write-a-minute limit is the brake, and over a radio a settings write is refused anyway (part 13). A put of an unchanged value costs nothing (point 2 of Put above). A crash loop writes 3 records for each restart and ends in Safe after 3 crashes (part 4).

### What stops, and for how long

A flash erase or program takes the flash out of the execute-in-place mode. Code and data in flash cannot be read meanwhile, so interrupts must be off, and the other CPU must not run from flash [checked: SDK hardware_flash/include/hardware/flash.h:17-26; pico/flash.h:17-24]. The SDK functions run from ROM and RAM, and put the flash back in the execute-in-place mode and flush the cache after each operation [checked: hardware_flash/flash.c:222-235 (erase), 253-265 (program); flash.h:27-31].

| operation | typical | worst | interrupts off | per put |
|---|---|---|---|---|
| program one page (256 bytes) | 0.4 ms | 3 ms (4 ms in an older copy of the datasheet) | yes | 1, and up to 8 more in a roll |
| erase one sector (4096 bytes) | 45 ms | 400 ms (500 ms in an older copy) | yes | 0, or 1 in a roll (at most 1 put in 7) |
| Mount | none | none (reads only) | no | |
| first use: erase four sectors | 180 ms | 2 s | one erase at a time | once |

[published: Winbond W25Q32JV datasheet, tPP and tSE rows of revisions G and K and an older copy, read through a search summary; the Pico's own part W25Q32RV: [assumed] the same class.] Each erase and each program is **its own** `flash_safe_execute` run (with a timeout of 100 ms [decision]), so interrupts are on again between two operations. The longest time the processor is stopped is one erase: **at most about 0.5 s, typically 45 ms** [estimate].

Effects while the processor is stopped:

| what | effect | mark |
|---|---|---|
| the runner | it is the task that waits for the run. Alarms and the hold times of part 9 are late by the stall. | decision of part 9 |
| the kernel's clock | its clock interrupt (SysTick) is masked, so counts are lost. Link's clock on plain FreeRTOS is the kernel's count [checked: rt:link/platforms/os/freertos/flavour.h:32-33]; it falls behind by the stall, at every erase. | [assumed: that a masked SysTick loses counts; not read] |
| the serial transport | bytes arriving at 115200 baud overflow a FIFO of 32 bytes after about 3 ms. Link's checksum and its retries cover the loss; the message is sent again. | [assumed: FIFO depth; checked: retries, lk:docs/spec.md:461] |
| a pin watch | an edge is latched and handled after the stall; two edges close together are not told apart | [assumed] |
| the watchdog | fed before and after each run. A stall under 0.5 s never meets a limit of 8 s (part 11) | [decision] |

**Need for Link (the clock on the Pico, LINK-NEEDS entry 2).** The flavour for plain FreeRTOS reads the kernel's count; the one for ESP-IDF reads the hardware clock (`esp_timer`) [checked: flavour.h:23, 32-33]. The Pico has one too: `time_us_64`, from a hardware counter that runs while interrupts are off [checked: QH row 1, SDK hardware/timer.h:242; that it keeps running during a flash run: assumed]. Asked of Link, small: the plain flavour takes `time_us_64` on the Pico. Without it, a store write makes Link's clock slow (the count falls behind by the stall). **Meanwhile** the lateness is accepted: alarms and hold times are late by the stall (table above), and part 9 does not use a hold time under 1 s as a safety bound.

### Link's FreeRTOS setting

| setting | value | why | mark |
|---|---|---|---|
| `configNUMBER_OF_CORES` | **1** (what the example has) | one CPU runs the kernel; no lockout task is created for each write | [checked: FreeRTOSConfig.h:12] |
| kernel port | RP2350_ARM_NTZ, the SMP port, on one CPU | it is what Link's example uses | [checked: rt:link/platforms/boards/pico2w/build.sh:20; FRK README.md:9-10: its own text advises the non-SMP kernel when only one CPU is used] |
| `PICO_FLASH_ASSUME_CORE1_SAFE` | **1**, a compile definition of the Pico build | else `flash_safe_execute` refuses (above) | [checked: pico/flash.h:99-102] |
| `PICO_FLASH_ASSERT_ON_UNSAFE` | leave at 1 | a wrong setup asserts in a debug build | [checked: pico/flash.h:89-92] |
| CPU 1 | never started; no `multicore_launch_core1` | the flag above is a promise | decision |
| `configUSE_TICKLESS_IDLE` | 0, as it is | the port's README calls tickless idle untested and likely not working | [checked: FRK README.md:65] |
| `configUSE_CORE_AFFINITY` | not needed | only for two CPUs | [checked: pico_flash/flash.c:18-24] |

**If a project needs both CPUs** (not this design): `configNUMBER_OF_CORES 2` and `configUSE_CORE_AFFINITY 1`, and no ASSUME flag. Then each run creates a task on the other CPU at the highest priority, and that CPU spins with interrupts off for the whole run [checked: pico_flash/flash.c:49-59, 119-135, 149-170]. The stall is the same as above, on both CPUs, plus a task creation for each run. It is a build change only, and the store source does not change except its guard.

### What the radio does meanwhile

Bluetooth on the Pico 2 W is the radio chip (CYW43) with BTstack on the RP2350, as an optional library of Link's board [checked: rt:link/platforms/boards/pico2w/tpp_link.cmake:2-4]. The SDK's async context for the radio runs in FreeRTOS tasks on CPU 0 [checked: FreeRTOSConfig.h:1-6]. While CPU 0 is stopped (up to 0.5 s):

- The radio chip runs by itself. The Bluetooth controller and the link layer of the connection are on it [assumed: from the design of the CYW43, not read]. The connection is not dropped by a host stall of this length [assumed].
- Data the radio chip receives waits for the host. It is read after the stall, in order [assumed: the chip's own buffers].
- What the peer sees is a late answer. Link's first retransmission is after 400 ms [checked: lk:docs/spec.md:461]. A stall near the longest could cause one retransmission. The duplicate is answered by Link's rule and never delivered to the handler a second time [checked: lk:docs/spec.md:577].
- Nothing of this was measured. There is no radio on this computer.

**Open (when to write).** A put could wait until no acknowledged message of Link is in flight. Whether the runner can know that cheaply was not checked. It is a cheap improvement if it can. The first build writes at the end of a pass.

### Would a small existing library do it?

Yes, one probably would. Names and licences, **from memory, none of them opened**: FlashDB, a key-value store for small flash, Apache-2.0 [assumed]. LittleFS, a file system, BSD-3-Clause [assumed]. The NVS of ESP-IDF and the NVS and ZMS of Zephyr, Apache-2.0, but each tied to its own system [assumed]. The Pico SDK itself is BSD-3-Clause [checked: SDK hardware_flash/include/hardware/flash.h:4, SPDX line].

**We write our own** because: the design needs the write path of `flash_safe_execute` and the no-cache read in any case, so a library would still need a layer of our own [estimate: about 60 lines]; 8 keys of at most 240 bytes is smaller than the geometry a library assumes [assumed]; the claim "old or new, never a mix" can be tested exhaustively on a computer against a flash model only for code we can read in an afternoon; no new dependency or licence in a repository that keeps its dependencies out. The cost: we own the bugs. If the test below shows trouble, switch: the three functions stay the same, so the cost of changing is low.

### The test, on a computer (design only)

The hw implementation for a computer (`hw/sim`) gets a flash model: program ANDs the bytes; erase sets 0xFF; a **cut** stops an operation after k bytes. The test runs a random list of puts, erases and gets. After each operation it replays it once for every internal operation and every k from 0 to 256 in strides of 16, cuts there, mounts again, and checks that each key holds the value before the operation or the value of it, and nothing else. A second pass cuts inside the erase with random bytes. This is not written. Until it passes, the claim is a claim.

**Rejected.** A file system on the flash (LittleFS), for the named values of the device.

**Why.** It is made for files, directories and large data, and our need is 8 keys of a few bytes. It uses more flash and RAM than 8 pages of records [estimate: it works in whole sectors and keeps a block cache; numbers not read]. It does not remove the need for `flash_safe_execute` and the setting of FreeRTOS. The record log is simple enough to test completely against a model.

**Also rejected, inside this design:** two CPUs for FreeRTOS (above). It changes Link's example setting, creates a task for each flash run, and keeps the second CPU awake on a battery device [estimate], for no gain in stall time.

**Decided since the first draft.**

- **Part 8 fits.** Settings are one key, one message of at most 234 bytes (part 8, [protos-and-settings.md](protos-and-settings.md) 8.4). Identity is not in the store (part 8, 8.3). The keys of the crash count, the last crash and the other state of the device are listed in part 8, Open b10; the store has 8.
- **Rate limit for callers.** Settings are written at most once a minute [assumed] (part 8, 8.4). Nothing else of ours writes often: a crash record is written at a crash only (part 11).
- **A name for "store full".** Link has none: TOO_LARGE is used. Asked of Link in LINK-NEEDS entry 5, as a small item.
- **Link's clock on the Pico.** LINK-NEEDS entry 2.

**Open.**

- The flash part on the Pico 2 W is a W25Q32RV; its datasheet was not read. Times, endurance and the JEDEC capacity byte come from a different part of the family [assumed].
- Lost kernel counts [assumed] and Link's clock (above). The radio's behaviour in a stall (above). The cache read-back with the no-cache alias, which is [decision], was not run.
- With `PICO_FLASH_ASSUME_CORE1_SAFE` the SDK does no check at all. The guards above are ours.
- The store's place was worked out from the SDK's default for BTstack's bank. Whether a Pico 2 W build with the bank moved by `PICO_FLASH_BANK_STORAGE_OFFSET` keeps its bonds across an update of a slot was not tried. Nothing ran on a board.
