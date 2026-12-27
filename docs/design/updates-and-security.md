# Firmware: design, parts 12 and 13

**Status:** draft, step 3. Part 12 (updates) and part 13 (security). Nothing is built. Nothing in this file has run on a board. "Compiled" is not "tested". "Ran on this computer" is not "ran on a board".

**What was read.** [shape.md](shape.md) parts 1 to 6 (the life states, the commands, hw); the index is [design.md](../design.md). The first draft was changed to agree with the lead's rulings of 27 December (updates: keep awake on trial, a second check at finish, the hw group, the Pico 2; security: the switch, the radio rule, the idle close). Link as two read-only snapshots: link at 60d1346 and runtime-cpp at ae96e81. The vendor pages named below, read as text, not through a summarising tool. The SDKs on this computer. The marks are the ones of design.md ("How to read the marks"). Short names:

| short | place |
|---|---|
| D | docs/design/shape.md of this repository (parts 1 to 6). |
| rt: | the repository runtime-cpp at ae96e81. Paths start at `link/`. |
| lk: | the repository link at 60d1346. |
| PFX, CM | `design/prefix/README.md` and `design/commands/README.md` of this repository. |
| A1 | the note "where Link stands" of this step (Link 60d1346, runtime-cpp ae96e81). |
| IDF | https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32s3/ : `api-reference/system/ota.html` (OTA) and `security/secure-boot-v2.html` (SB2). |
| AGH | https://github.com/espressif/arduino-esp32 at tag 4.0.0, raw files. AGM: the same repository, branch master. ALB: https://github.com/espressif/esp32-arduino-lib-builder, branch master. |
| SDK, PT | `embedded/.toolchains/pico/pico-sdk` (2.3.1) and `embedded/.toolchains/pico/picotool`. |
| ZS | `embedded/.toolchains/zephyr/zephyr` (4.5.1). |
| MCB | https://docs.mcuboot.com/design.html |

---

## 12. Updates

**Decision.** Design only. All four frameworks are used the same way.

- The new image is written to the slot that is **not running**. Nothing the device runs is touched.
- The boot loader starts the new image **once, on trial**.
- The image **confirms itself** only when three things are true: Check passed, the link opened again, and the peer sent a confirm. A device that nobody watches confirms after a set **healthy time** instead.
- A restart before the confirm, for any reason, **goes back to the old slot**.
- That is the life state **Updating** (part 4) **plus one flag**: *on trial*. The flag is set when the slot is made bootable and cleared by the confirm. The framework holds it; the runner reads it and keeps no copy.
- The running firmware checks a **signature over the whole image** before it marks the slot bootable. The framework does the check. No cryptography is written here.
- eFuses and OTP are never burned. So the signature stops a person on the network or in radio range. It does **not** stop a person with a cable (12.3).

### 12.1 The life of one update

| # | what happens | who |
|---|---|---|
| 1 | **Begin.** The peer sends the build name, board, chip, version and size of the image. The device runs its checks (12.5). On success the state becomes **Updating** and the framework prepares the other slot. | ours, then framework |
| 2 | **Write.** The peer sends chunks, each with its offset. The device writes each one and answers with the offset it has stored. Outputs marked "needs the link" are safe; alarms are paused (part 4). | ours, framework writes |
| 3 | **Finish.** The framework checks the signature over the whole image. The device reads the build name and version again from the written image and compares them again (12.5). Only then the slot is made bootable, once, on trial. The flag *on trial* is set. | framework checks; ours decides |
| 4 | **Restart.** Boot, Check, LinkWait, Running, as in part 4, on the new image. While the flag is set, the runner holds **keep awake**, so the device does not deep-sleep: a deep sleep ends in a restart, and a restart before the confirm means the old slot. (This is decided: keep awake while on trial.) | boot loader; ours |
| 5 | **Confirm.** Check passed, the link opened again, and the peer sent a confirm. The runner calls the framework's confirm and the flag clears. For a device nobody watches the healthy time replaces the peer's confirm. The healthy time starts when Check passes. First value 10 minutes [assumed; the same number as the crash count's healthy minutes in part 4]. | ours calls framework |
| 6 | **Failure.** A failed check, a failed signature, a cancel, or a link lost for too long: back to Running or LinkLost on the old image, as part 4 already says. A restart on trial: the old image boots and reports "update rolled back" in the device information. | ours |

Rules:

- **No second update on trial.** A begin while the flag is set is refused. ESP-IDF itself answers ESP_ERR_OTA_ROLLBACK_INVALID_STATE in that case [checked: IDF OTA, esp_ota_begin note]. The outcome codes of the reply are step 3's.
- **The retained block is not trusted across an update, and deep sleep waits for the confirm.** The new image may lay out the block ("kept", the alarm table, the settings copy) otherwise, and its check value does not see a change of meaning at the same size [checked: design/parking/README.md, "What they do not show"]. So the first Boot of a new image, and of the old one after a rollback, takes the power-on path: the store is read and "kept" is zero (power.md, decision 4; protos-and-settings.md 8.4). While the flag *on trial* is set the device does not deep-sleep (row 4), so no wake meets the block before the confirm. How Boot knows the image is new (a build identity in the block's magic, for one) is [proposal], not designed.
- **A crash loop on the new image cannot reach Safe.** The first restart goes back to the old slot, so the crash count of part 4 stays with the old image.
- **The old image learns that it came back.** ESP-IDF can name the last invalid slot [checked: IDF OTA, esp_ota_get_last_invalid_partition]. The other frameworks: [assumed].
- **Updating is no longer "reserved".** Part 4 says nothing enters it today because Link has no update service. That stays true of Link. The carrier of 12.6 is ours.

### 12.2 What each framework gives

Rows are the pieces the decision needs. Cells are what the framework's own pages and files say. Zephyr is on paper only.

| piece | ESP-IDF 6.1 | arduino-esp32 4.0.0 | Pico 2 (RP2350) | Zephyr + MCUboot |
|---|---|---|---|---|
| **two slots** | Partition table with `ota_0`, `ota_1` and an OTA data partition (two sectors). The write goes to the slot that is not selected for boot. "Safe update mode" for apps [checked: IDF OTA]. | The same partitions (it sits on ESP-IDF). `Update.begin(size, U_FLASH)` targets the next OTA slot. `U_SPIFFS` would write a data partition: **not used** [checked: AGH libraries/Update/src/Update.h:38-40, 89; libraries/Update/src/Updater.cpp:263-264, 271]. | Boot ROM partition table, up to 16 partitions, with A/B pairs. The ROM picks the partition with the "better" image [checked: SDK pico_bootrom/include/pico/bootrom.h:782-785; boot_bootrom_headers/include/boot/bootrom_constants.h:69]. `picotool partition create` builds the table [checked: PT README.md:61]. | Devicetree `slot0_partition`, `slot1_partition`, scratch in one mode. Modes: swap (offset, move, scratch), overwrite only, DirectXIP, DirectXIP with revert, RAM load, single slot, firmware updater [checked: ZS share/sysbuild/images/bootloader/Kconfig:33-149]. |
| **boot once, on trial** | Option `CONFIG_BOOTLOADER_APP_ROLLBACK_ENABLE` (a bootloader option, so one line in the project that builds the boot loader). The new slot gets the state NEW, the boot loader makes it PENDING_VERIFY and boots it. "A new application has only one attempt to boot successfully." [checked: IDF OTA, Rollback Process] | The prebuilt libraries set `CONFIG_BOOTLOADER_APP_ROLLBACK_ENABLE=y` [checked: ALB configs/defconfig.common:4]. So rollback is **on** in the prebuilt boot loader. Only the file of master was read; the libraries of the 4.0.0 release were not opened [assumed the same]. | An image built with `PICO_CRT0_IMAGE_TYPE_TBYB` boots only after a "flash update" reboot (reboot type FLASH_UPDATE with the start address of the written region) [checked: SDK pico_crt0/embedded_start_block.inc.S:36-48; pico_bootrom/include/pico/bootrom.h:507-510]. | `boot_request_upgrade(BOOT_UPGRADE_TEST)`: "run image once, then confirm or revert" [checked: ZS include/zephyr/dfu/mcuboot.h:241-254]. |
| **confirm** | `esp_ota_mark_app_valid_cancel_rollback()`. The state is read with `esp_ota_get_state_partition()` (PENDING_VERIFY means "not yet") [checked: IDF OTA]. A reset without the call rolls back [checked: IDF OTA]. | The core confirms by itself in `initArduino()`, before Check, unless the sketch defines `verifyRollbackLater()` and returns true; `verifyOta()` returns true by default [checked: AGH cores/esp32/esp32-hal-misc.c:244-330]. **The build defines `verifyRollbackLater()` as true** and the runner confirms later by the ESP-IDF call. | `rom_explicit_buy()` called by the new image: only then it becomes the current image. It needs a 4 KiB buffer and `flash_safe_execute` [checked: SDK bootrom.h:959-1000]. The header marks it "todo SECURE only": **Open** (below). | `boot_write_img_confirmed()`; `boot_is_img_confirmed()` reads the state [checked: ZS mcuboot.h:188, 202]. No confirm: MCUboot "will perform a revert swap during the next boot" [checked: MCB, test swaps]. |
| **signature, no fuses** | Option `CONFIG_SECURE_SIGNED_APPS_NO_SECURE_BOOT` with `CONFIG_SECURE_SIGNED_ON_UPDATE_NO_SECURE_BOOT`. Secure Boot v2's RSA-PSS scheme (RSA-3072 signature block). The public key in the **running** app's signature block verifies the new app. Only the first key is used. The steps to switch it on name no eFuse [checked: IDF SB2, "Signed App Verification Without Hardware Secure Boot" and "How To Enable"; IDF OTA, "Secure OTA Updates Without Secure Boot"]. | `Update.installSignature()` with `UpdaterRSAVerifier` or `UpdaterECDSAVerifier` (mbedtls; SHA-256, 384 or 512). It exists only when `UPDATE_SIGN` is defined [checked: AGH Update.h:14-16, 324-335; Updater_Signing.h:8, 52-85]. Where `UPDATE_SIGN` is set was not found: **Open**. | **None without OTP.** The boot ROM verifies signatures only when OTP `SECURE_BOOT_ENABLE` is set, with a boot key hash in OTP [checked: PT README.md:1174; SDK cmsis/.../RP2350.h:2516]. `picotool seal --sign` signs with a secp256k1 key [checked: PT README.md:705]. The ROM's own hash check without OTP: [assumed]. The SDK's mbedtls folder is **empty** on this computer, and the glue accepts mbedtls 2.28.8 or 3.6.2 [measured: `ls -A` of embedded/.toolchains/pico/pico-sdk/lib/mbedtls lists 0 entries; checked: SDK src/rp2_common/pico_mbedtls/CMakeLists.txt:19]. | MCUboot checks the signature on boot. Types: RSA (default), ECDSA P-256, Ed25519, none [checked: ZS bootloader/Kconfig:180-198]. The public key is embedded in the boot loader, or its hash is [checked: MCB, Security]. MCUboot is **not on this computer** (modules: crypto and hal only) [measured: `/bin/ls embedded/.toolchains/zephyr/modules` gives crypto and hal]. |
| **what needs fuses or OTP** (none is used) | Anti-rollback: a security version in eFuse, 16 bits [checked: IDF OTA, Anti-rollback]. Hardware Secure Boot: key digests in eFuse [checked: IDF SB2, eFuse Usage]. Key revoke: eFuse [checked: IDF SB2]. | The same, since it is the same chip. | The ROM's signature check; the rollback version ("Update the rollback version in OTP if the chip is secure"); encrypted images (AES key in an OTP page) [checked: SDK bootrom.h:973; PT README.md:766-790]. | Hardware rollback protection (`MCUBOOT_HW_ROLLBACK_PROT`, a counter in a "trusted" store); a hardware key option [checked: MCB, Downgrade prevention, Security]. |
| **version not older** | By the eFuse above only. **Not used**; ours (12.5). | Ours. | By the OTP rollback version only. **Not used**; ours. | Software downgrade prevention exists "only when the overwrite-based image update strategy is used" [checked: MCB, Downgrade prevention]. Else ours. |
| **resume by offset** | `esp_ota_resume(partition, erase_size, image_offset, &handle)` and `esp_ota_write_with_offset()` [checked: IDF OTA]. | No offset or resume call in `Update.h` [checked: AGH Update.h, grep: only crypt offsets]. A resume needs flash writes of ours, or a restart from 0. | Ours: `flash_range_program` on the B partition (page 256 B, sector 4096 B) [checked: shape.md part 2, store row, SDK hardware_flash]. | `flash_img.h` exists [checked: ZS include/zephyr/dfu/flash_img.h]; its offset rules were not read. |

**Use the framework's own cryptography only.** ESP-IDF: Secure Boot v2's code. arduino-esp32: its mbedtls verifiers. Pico: the boot ROM (needs OTP) or the SDK's mbedtls (not present here). Zephyr: MCUboot. Nothing of ours.

### 12.3 Signing without fuses: what it holds and what not

| attacker | stopped by the signature? | why |
|---|---|---|
| Anyone on the network or in radio range who sends an image | **Yes**, if the check runs and the private key stays secret. | The device verifies before it marks the slot bootable. |
| A person with a cable and the board in hand | **No.** | The chip's download mode can erase flash and write any image, boot loader included. Closing it needs eFuse or OTP, which are never burned. ESP-IDF says it in its own words: software verification "does not provide protection against an attacker with write access to flash memory" [checked: IDF SB2]. For the Pico, OTP `BOOT_FLAGS0` enables or disables the ROM's boot paths [checked: SDK cmsis/.../RP2350.h:2730]; with OTP untouched they stay as shipped [assumed]. For the ESP32-S3 the download mode is closed by eFuse [assumed: not read]. |
| Someone who replays an old, validly signed image | **Partly.** | The "version not older" check (ours, 12.5) refuses it. The framework's counter needs fuses. |
| Someone who steals the signing key | **No.** | No revoke without fuses. In ESP-IDF's mode "the public key ... of the currently running app" verifies the next, so a new key means a new first image by cable [checked: IDF SB2; my reading, not tried]. Where the key is kept is the owner's. |

The signature stays on **every transport**: cable, UDP, Bluetooth, memory. The transport rule of part 13 is a second wall, not a replacement.

### 12.4 Who owns what

| piece | framework | Link | ours |
|---|---|---|---|
| two slots, partition table | yes | | picks the partition layout in the build |
| boot loader, one trial boot, rollback on restart | yes | | switches the option on (ESP-IDF, arduino-esp32 override) |
| flash erase and write of the slot | yes | | calls it from the update commands |
| signature check of the whole image | yes (12.2) | | calls it; refuses to mark bootable without it |
| carrying the bytes | | yes: messages, acknowledgements, deadlines, one call after another. **No update capability** [checked: A1 §2, "Update capability: NO"; lk:docs/spec.md:642 "Nothing in Link is specific to an update"] | |
| the life state Updating and the flag *on trial* | the flag's storage | | the state machine, the rules of 12.1 |
| the commands: begin, write chunk at offset, finish, confirm | | | yes (12.6) |
| checks before writing | | | build name, board and chip match, version not older, battery high enough |
| resume after a lost link, by offset | ESP-IDF has calls | the new call after UNAVAILABLE [checked: lk:docs/spec.md:642] | the stored offset and the rule |
| settings and identity | | | **not touched** (12.5) |

### 12.5 Checks, resume, and what is not touched

**Checks at begin.** Each one refuses the update with its own reply. The values come from the peer, so they stop a **mistake**, not an attacker. The signature stops the attacker.

| check | rule |
|---|---|
| build name | the image's build name equals the running build's |
| board and chip | the image's board and chip equal the running ones |
| version | the image's version is **not older** than the running one (equal is allowed: a re-send of a repair) |
| battery | the battery reading is above a threshold from the wiring (a product with no battery skips it). A flash erase and write cost current; a brown-out in the middle of the image is what the slot design survives, not what it likes. The threshold is not decided here. |

**Checked again at finish.** The values of begin are claimed by the peer. A "version not older" check that reads the peer's claim means nothing. So at finish the device reads the build name and version from the written image, which the signature covers, and compares again. ESP-IDF's own example reads the app description from the first bytes of the image in the same way [checked: IDF OTA, Anti-rollback example with `esp_app_desc_t`].

**Resume.** The device keeps the offset up to which the slot is written and verified for continuing. After a lost link the peer opens the link again, sends begin with the same values, and the reply carries the stored offset. The peer continues there. A chunk that repeats an offset already written is written again at the same offset: the result is the same bytes. How often the offset is stored is **Open**: one store write for each chunk of 192 bytes would be 5,462 writes for 1 MiB [estimate: 1,048,576 / 192, rounded up]. Storing at each 4,096-byte sector bounds a repeat at 22 chunks [estimate].

**Settings and identity are not touched.** The update writes only the other app slot (ESP-IDF, arduino-esp32 with `U_FLASH`), partition B (Pico) or the other slot (MCUboot). It never calls a function that writes a data partition. ESP-IDF treats the OTA data partition, NVS and the bootloader as **unsafe update mode** [checked: IDF OTA, "Unsafe update mode"]: those are not updated. A boot loader that must change needs a cable.

### 12.6 The carrier and the time

**Decision.** The chunks travel as **general commands inside ExecuteCommand**: begin, write chunk at offset, finish, confirm. They are four more members of the `oneof` (part 6). So the standard table stays **two rows**: `ExecuteCommand` (32) and `PublishEvent` (33) [checked: PR link.lock:4-17; the stand-in of `design/prefix` used other names for its rows]. A Link client-stream call can replace it later (lk:docs/spec.md:642).

**Size of a chunk.** 192 bytes of image. The request message is about 202 bytes: member tag and length 3, offset 5, data tag and length 3, data 192 [estimate: protobuf arithmetic]. It fits Link's largest message of form B, 245 [measured: CM, M1 and the note "The 245 and the 381"], and one Bluetooth packet at Link's default unit of 244 bytes [checked: lk:docs/api.md:1809, `TPP_LINK_BLUETOOTH_DEFAULT_UNIT 244u`]. The `data` field needs its bound in the nanopb options.

**Time for 1 MiB (1,048,576 bytes): 5,462 chunks.** Each chunk is one call: REQUEST, its ACK, REPLY, the ACK of the REPLY. Link allows one acknowledged message in flight on a channel [checked: lk:docs/spec.md:473].

| carrier | bytes for one chunk | time for 1 MiB |
|---|---|---|
| **Serial, 115,200 baud**, COBS frame with a 4-byte CRC | to the device 216 (REQUEST) + 9 (ACK); from it 9 + 20 | about 20.3 ms for each chunk, so **about 111 s**, plus 5.5 s for each millisecond the device needs to handle one chunk [estimate] |
| **Serial, 921,600 baud** | the same | about 2.5 ms for each chunk, so **about 14 s**, plus the same 5.5 s for each millisecond [estimate] |
| **Bluetooth**, unit 244, no framing | 210 (REQUEST as one write) + 3, then 14 + 3 | one to two connection intervals for each chunk, because the next REQUEST waits for the ACK. At 30 ms: **164 to 328 s**. At 7.5 ms: **41 to 82 s** [estimate: the intervals are assumed; Link fixes none] |

How the serial numbers come: DATA header 3 bytes + REQUEST header 5 (id 1, call id 2, deadline 2) + 202 = 210; + CRC 4 + one COBS byte + one delimiter = 216. A final ACK is 3 + 4 + 1 + 1 = 9. A small REPLY is 14 bytes, framed 20 [checked: lk:docs/spec.md:42-95, 237-279, 489-514 for the sizes; the sums are arithmetic]. At 115,200 baud 8N1 a byte is 10 bits, 11,520 bytes a second [estimate]. Not counted: flash erase and write time, the signature check at finish, the restart. None of them was measured. A raw copy of 1 MiB at 115,200 baud would take 91 s, so Link and the chunk cost about 22% more [estimate].

### Rejected

**One slot, with a recovery loader that speaks Link.**

### Why

- The loader is a second program with its own Link core, transport and flash writer. One Link core is 21,447 B on a Cortex-M4 with streaming [checked: D part 6, the repository's own number, not measured here]. That is a second image to build, test and keep.
- While it writes, the only image is half written. The device is dead until the peer finishes. A device nobody watches stays dead.
- The loader cannot itself be updated safely. ESP-IDF calls a bootloader update "unsafe" [checked: IDF OTA].
- Every framework above already gives two slots, a trial boot and a rollback. The decision uses what they give.

### Open

- **Pico 2: no signed update until the owner chooses (decided).** The decision says the running firmware checks a signature without fuses. On the Pico the framework gives that only through OTP. The only other check is the SDK's mbedtls, whose folder is empty here. Closing it needs a download (the mbedtls release the SDK names, into the SDK) or an owner choice to burn OTP on that board. Neither was done and neither is done by this design. Until the owner chooses, a **Pico 2 build has no signed update, and says so in the device information**; an image can still be written by cable (part 15).
- **Open (`rom_explicit_buy`).** The SDK header marks it "todo SECURE only" [checked: SDK bootrom.h:959]. Whether that means Arm Secure state (the SDK default) or secure boot was not read. It needs `flash_safe_execute`, which part 2's open about FreeRTOS cores already covers.
- **Open (arduino-esp32).** Where `UPDATE_SIGN` is defined is not found [checked: AGH platform.txt, no match]. The prebuilt libraries of release 4.0.0 were not opened for the rollback option. Resume by offset has no call.
- **Open (ESP-IDF: which call verifies).** The OTA page says signed updates verify without Secure Boot with the two options. The error text of `esp_ota_end()` and `esp_ota_set_boot_partition()` names a signature failure only "if secure boot is enabled" [checked: IDF OTA]. Which call does the check in this mode needs the source.
- **Keep awake on trial (decided); one thing not read.** The rule stands: the runner holds keep awake while the flag *on trial* is set. What was not read is whether ESP-IDF's boot loader counts a deep-sleep wake as a restart before the confirm; the option `CONFIG_BOOTLOADER_SKIP_VALIDATE_IN_DEEP_SLEEP` exists and its effect on rollback was not read [checked: ALB defconfig.common:5 shows the option]. The rule does not need the answer.
- **Open (the standard table).** A later client-stream call as a **new general row** would hit the prefix rule. (One table per link is asked of Link: LINK-NEEDS entry 3.) A product's `link.lock` starts with the general rows and appends its own, so the new row would sit where shipped products already have a product row. The rows then differ, and every id is disabled [checked: PFX, locks/other.link.lock and "Test 3"; lk:docs/spec.md:789-795, via D part 6]. Part 6's own Open on this is closed for update by the carrier above; it stays open for a later stream.
- **The hw group for updates (decided).** Part 2 lists about twenty functions and none for updates. The framework calls above need a small group in hw: begin, write at an offset, finish, is on trial, confirm. The group is added to part 2's table; its exact names and signatures are named in step 4 or in the build, not here.

---

## 13. Security

**Decision.** Today nothing in Link authenticates a peer, and Link's own encryption is in no runtime. So:

1. **Radio transports read only.** Until Link has encryption, a build with a radio transport (UDP over Wi-Fi, Bluetooth) serves **reading** over that transport: information, health, state. Pin writes, settings changes, restart and update are answered with a refusal, **Link status PERMISSION_DENIED (7)**, unless `firmware.yaml` sets the development switch `dev_open_radio`.
2. **The development switch** is `dev_open_radio`. It is **off by default**. The build prints a warning line when it is on. The device information shows it.
3. **Bluetooth pairing.** Where the stack can pair, the Link option `encrypted` is **on**.
4. **Signed updates hold on every transport** (12.3).
5. **Keys and identity in flash are readable by anyone with the board in hand**, because fuses stay untouched.
6. **The beacon is public.** A gateway cannot tell a true one from a false one until beacons are signed, which waits for Link's keys.
7. **The claim is a flag**, not protection.
8. **The device closes a quiet session.** A session with no accepted call for `idle_close_s` (a build value, first value 30 s [assumed]) is closed by the device, and refusals are counted. This limits holding the one connection (13.7).
9. **The memory transport is refused by `fw check` in a release build** (13.2).

### 13.1 Facts of today

| fact | mark |
|---|---|
| Link's own protection (Noise NNpsk0, a pre-shared key) is **specification and test vectors only**. "No runtime has it." The design "needs an independent review before a product relies on it." | [checked: lk:README.md:87-88; lk:docs/spec.md §10 first paragraphs] |
| Without it Link has no confidentiality, no authentication and no replay protection. It relies on the transport. The CRC and the digests "do NOT protect against an attacker". | [checked: lk:docs/spec.md §10.7] |
| Bluetooth has **one** option, `encrypted` (off by default): both characteristics and the CCCD require an encrypted link. Passkey, IO capability and secure-connections-only are not chosen: "they stay the application's stack configuration". | [checked: lk:docs/api.md:1799-1802; rt:link/drivers/bluetooth/bluetooth.hpp:23] |
| NimBLE (the ESP32-S3's stack): pairing is "Just Works by default"; a re-pairing with a bond that this side lost "is not handled". BTstack's Connect sets Just Works with bonding and the IO capability "no input, no output". Zephyr on the nRF52840 DK: `encrypted` answers UNSUPPORTED, because the build has no pairing. | [checked: rt:link/platforms/stacks/bluetooth/nimble/port.c:13-14; btstack/start.c:30-31; zephyr/port.c:20-22, 110-112] |
| One Bluetooth connection at a time and one binding for each stack. Advertising restarts when the connection ends. | [checked: lk:docs/api.md:1708-1709, 1803-1804] |
| It all **compiles only**. Nothing of it ran on a radio, and nothing ran "with a phone". | [checked: rt:link/platforms/stacks/bluetooth/nimble/port.c:1-3; lk:docs/api.md:1944] |
| UDP is not reliable or ordered; Link adds a CRC. The OS socket is **connected** to one peer address. Link names DTLS as the transport's way for UDP; no DTLS driver exists in runtime-cpp. | [checked: lk:docs/spec.md:286, §10.7; rt:link/drivers/udp/udp.c:57-65; rt:link/drivers/ has udp, serial, bluetooth, memory, conn, shared only] |
| A reply can carry any status 0..16 (google.rpc.Code): 7 is PERMISSION_DENIED, 16 is UNAUTHENTICATED. | [checked: lk:docs/spec.md:573; rt:link/include/tpp/link/cpp/status.hpp:84] |
| Any peer that can send packets can **reset the session** with a CLOSE or with a HELLO that echoes the current nonce. The nonces travel in clear. A flood of HELLOs costs at most one HELLO each 100 ms in a session. | [checked: lk:docs/spec.md §10.7, §8.2] |
| There is **no keep-alive** in Link v1 and no idle limit on an open link. A session that does not open ends by the 10,000 ms `setup_timeout`. | [checked: lk:docs/spec.md:463, 461] |

### 13.2 Who can reach the device, what they could do, what stops them today

"What they could do" means every general command (pins, settings, restart, update), the product's own methods, and reading the state, each over Link with no check.

| transport | who can reach the device | what they could do | what stops them **today** |
|---|---|---|---|
| **USB or serial cable** | Whoever holds the cable end: the board in hand. | Everything above. Also flash the chip by its ROM download mode, which is stronger than any Link command [assumed for the ESP32-S3; for the Pico, see 12.3]. | Nothing in Link: serial has a CRC and no authentication [checked: lk:docs/spec.md:285]. Only physical access. A cable is trusted. |
| **UDP over Wi-Fi** | Anyone on the same network. Anyone who can route to the device. Anyone who has the Wi-Fi password. A forged source address on the same network. | Everything above. Reset the session. Publish false readings. | The network's own key (the framework's Wi-Fi security, not designed here). The OS socket is connected to one peer [checked: udp.c:57-65], which drops other sources [assumed: the lwIP rule was not read] and does nothing against a forged source. **Not** Link. |
| **Bluetooth** | Anyone inside radio range who scans, connects and, with `encrypted` on, pairs. The stack's Just Works needs no passkey, so any phone can pair. | Everything above, once connected. Hold the one connection. | With `encrypted` off: nothing. With it on: a pairing that **any** peer can complete (13.4). Nothing ever ran on a radio. |
| **Memory transport of tests** | The code in the same program, both ends. No outside reach. | Everything above, by design: it is the test wire. | It exists only in test builds: `fw check` refuses the memory transport in a release build (part 15) [decision; the check is not written]. |

### 13.3 The rule for radio transports

**Which commands.** Allowed over UDP and Bluetooth: device information, list of commands, health, state (the reading members of ExecuteCommand: `describe`, `supported`, `pin_read`, `analog_read`, `setting_list`, `setting_read`, `health`, `log_read`; and a product method counts as reading **only if its proto marks it `NO_SIDE_EFFECTS`**). Refused: every member that writes a pin or PWM, changes or resets settings, restarts, or takes any part of an update; `pin_setup`, `pin_watch` and `log_level` **count as writing** (they change what a pin does, what the device sends, and what it logs); every other product method.

**How a refusal looks.** The handler answers the call with status **PERMISSION_DENIED (7)** and no body. A batch with one writing step is refused whole and no step runs. **Every refusal is counted** (the counter "refusals" of part 11's list).

- Why 7, not 16 (UNAUTHENTICATED): 16 says "no valid credentials", and there is nothing to log in with. Link says a call never ends with UNAUTHENTICATED because of a final ACK [checked: lk:docs/spec.md:571]. Why not FAILED_PRECONDITION: Link already uses it for NOT_OPEN [checked: rt:link/include/tpp/link/cpp/status.hpp:92].
- **Link's names (decided: cast now, ask Link).** Link's C++ `Rpc` enum has **no name** for 7, and its C header has no `TPP_LINK_STATUS_PERMISSION_DENIED` [checked: status.hpp:85-95; rt:link/include/tpp/link/codes.h:103-120]. The handler sends the number: `Reply::fail` takes an `Rpc` and the spec accepts 0..16 [checked: rt:link/include/tpp/link/cpp/call.hpp:104; lk:docs/spec.md:473]. The device uses `static_cast<Rpc>(7)`; the cast was not compiled here. A caller reads any value 0..16 [checked: status.hpp:84]. Link is asked to name 5, 7, 11 and 16 (LINK-NEEDS entry 5).

**Per transport.** Each transport is its own `Connection` with its own storage [assumed: from Link's one-binding-per-stack rule], so the runner knows which transport a call came on. A build that lists a cable and a radio keeps writes on the cable and refuses them on the radio.

**The switch.** `dev_open_radio: true` in `firmware.yaml` lifts the refusal on **every** radio transport of that build. The build prints a line such as "dev_open_radio is ON: anyone in range can write pins, change settings, restart and update this device". The device information has a field for it (the proto is step 3's). It is not a release setting.

**What it costs the parking sensor.** A gateway can read the bay state and the distance over Bluetooth. It cannot set the threshold over Bluetooth. That needs the cable, the switch, or Link's encryption.

### 13.4 Bluetooth `encrypted` and Just Works

Where the stack can pair (NimBLE on ESP-IDF; BTstack on the Pico 2 W), `encrypted` is **on**. On a Zephyr build with no pairing it answers UNSUPPORTED, the build says so, and the radio rule above still holds.

| | Just Works pairing |
|---|---|
| **Does** | Makes the link encrypted, so a characteristic with the "encrypted" permission can be used. Link's subscription and "transport up" come only after that [checked: lk:docs/api.md:1799-1802; lk:docs/spec.md:315]. |
| **Does not** | Check **who** pairs: no passkey, no confirmation. Any phone in range can pair. It gives no protection against a person who is present at the **first** pairing and acts as the other side (a "man in the middle"). [assumed: Bluetooth Core rules, not read here] |
| **Passive listeners** | Protected only if the pairing is LE Secure Connections. Whether NimBLE and BTstack in these builds use it was **not read**. [assumed] |
| **Bonding** | BTstack's Connect asks for bonding; NimBLE stores bonds only with a persistent option [assumed]. A lost bond is not handled on NimBLE [checked: port.c:14], so a gateway that lost its bond may be unable to reconnect: **Open**. |
| **Leaves open** | The advertisement (13.6). The CCCD stays readable on an unencrypted link [checked: rt:link/platforms/stacks/bluetooth/nimble/services.c:6-8]. Everything after the pairing: Link has no authorisation. |

So `encrypted` is worth switching on, and it **does not make writes safe**. That is why the radio rule stands even with it on.

### 13.5 Updates, keys and identity

- **Signed updates hold on every transport**, the cable included (12.3). Over a radio they are refused anyway unless the switch is on. With the switch on, an update still needs the signature.
- **Keys and identity in flash are readable by anyone with the board in hand.** Fuses and OTP stay untouched, so flash encryption and read protection are off [assumed for the ESP32-S3; for the Pico the ROM lets picotool read flash unless OTP says otherwise: not read]. What is in flash: the owner flag from the claim, settings, the Wi-Fi password, bonding keys, and later Link's pre-shared key [assumed: the store is step 3's; nothing says these are kept elsewhere]. A copy of the flash is a clone of the device. The public key of 12.2 is no secret. The signing key is never on the device.

### 13.6 The beacon

The parking sensor's beacon is an advertisement. Anyone in range can:

- **read** the bay state;
- **follow** the device: nothing in Link's Bluetooth code sets a private address [checked: `rg` over `rt:link/platforms/stacks/bluetooth` finds no privacy or random-address call; NimBLE picks the address type itself], so the address is the stack's default and is treated as fixed [assumed];
- **send a false beacon** with the same content.

A gateway cannot tell without signed beacons. Signed beacons wait for Link's keys. They are not invented here. Whether the beacon and Link's service share one advertisement was never run [checked: A1 §5; LINK-NEEDS entry 4].

### 13.7 One connection, and a battery

- **Anyone in range can hold the one connection.** There is one connection at a time [checked: lk:docs/api.md:1708-1709]. A stranger who connects (and pairs, if `encrypted` is on) keeps the gateway out until they leave. **What limits it today:** only the 10,000 ms `setup_timeout` for a session that never opens, and the Bluetooth link's own supervision, which Link does not set [checked: lk:docs/spec.md:461; assumed for supervision]. An open session that stays quiet has no limit in Link [checked: lk:docs/spec.md:463; design.md, Not checked]. **What limits it in this design:** the device closes a session that has had no accepted call for `idle_close_s` (a build value, first value 30 s [assumed]), and counts the refusals. A stranger can connect again at once, so the rule shortens a hold, it does not end it. A PING answered by Link is not an accepted call.
- **Anyone in range can wake the device again and again.** Connectable advertising goes on and restarts after every connection [checked: lk:docs/api.md:1803-1804]. BTstack's port advertises every 30 ms [checked: rt:link/platforms/stacks/bluetooth/btstack/start.c:16]; NimBLE's interval was not read. Each connection attempt and each refused call costs radio time and processing. **What limits it today:** nothing but Link's own bounds, which cap the work per received packet (one packet in reply; one HELLO each 100 ms in a session) [checked: lk:docs/spec.md §8.2, §10.7]. There is no limit on how often.
- The life-state rule "a battery device sleeps" and the one-year goal (Goals, design.md) have no defence against repeated wake-ups here. That is **Open** for the owner.

### 13.8 The claim

The Unclaimed state accepts only the claim service (part 4). A claim sets the owner flag. It has no secret and no proof of presence. So the **first peer that reaches** an unclaimed device claims it, over any transport, because the claim is not in the refused list of 13.3. After that the flag changes nothing about who may write: the radio rule decides, not the flag. A button hold returns the device to Unclaimed (part 4), which is the only recovery.

### 13.9 What is protected and what is not

| what | cable | UDP | Bluetooth | memory (tests) | by what |
|---|---|---|---|---|---|
| Reading information, health, state | open | open | open | open | nothing: public by decision |
| Pin writes, settings, restart; `pin_setup`, `pin_watch`, `log_level` | **allowed** | **refused** (7) | **refused** (7) | allowed | the radio rule (ours); lifted by `dev_open_radio` |
| The product's methods that are not marked `NO_SIDE_EFFECTS` | allowed | refused | refused | allowed | the radio rule |
| Image written to flash by update | signed | signed | signed (refused anyway) | signed | the framework's check (12.2); the Pico 2 has none without OTP |
| Image written by a person with a cable | **not protected** | n/a | n/a | n/a | needs eFuse or OTP; never burned |
| Old signed image replayed | partly | partly | partly | partly | the version check (ours); no counter in hardware |
| Traffic is secret | no | no | only if paired with Secure Connections [assumed] | no | no Link encryption |
| Traffic cannot be changed or replayed | no | no | no (Just Works is not authentication) | no | no Link encryption |
| Session cannot be reset by a stranger | no | no | no | no | Link: any peer can send CLOSE or a HELLO that echoes the nonce |
| Keys and identity in flash | **readable** | n/a | n/a | n/a | fuses untouched |
| Bay state beacon true | n/a | n/a | **no**: readable, followable, forgeable | n/a | waits for signed beacons and Link's keys |
| One connection kept free | n/a | n/a | **partly**: a quiet session is closed after `idle_close_s` | n/a | the idle close (ours) |
| Battery safe from wake-ups | n/a | no | **no** | n/a | nothing |
| Device owned by the owner | the claim is a flag: **no** | no | no | no | nothing (the claim stays a flag) |

### Rejected

**Our own shared-key check on commands** (a key in firmware and a check or a MAC in the ExecuteCommand message).

### Why

- It would be cryptography invented here. The brief and Link's spec say a new scheme needs independent review; Link's own scheme still has not had one.
- It would be a second scheme beside Link's Noise session. When Link gets its keys the two disagree about keys, counters and replay, and every shipped device carries the old one.
- A shared key would sit in flash, readable by anyone with the board (13.5). One opened device would then pose as every device, which Link's own spec warns about for a key shared by a fleet [checked: lk:docs/spec.md §10.5].
- The refusal rule costs nothing to remove: when Link has encryption the rule changes to "allow over a protected session" and the ExecuteCommand message stays as it is.

### Open

- **Open (the claim over radio).** The claim is open on every transport (13.8). A stranger in range can claim a new device first. Refusing the claim over radio would make a radio-only device impossible to claim. The owner decides.
- **Open (waking the device again and again).** Nothing limits it today (13.7). The idle close of 13.7 limits only how long one stranger holds the connection. The owner decides whether a device that sees many refusals in a short time should stop advertising for a while; the counter of refusals is the data for it.
- **Open (pairing).** Whether the ESP32-S3 and Pico 2 W stacks use Secure Connections, and whether bonds survive a restart, was not read. A lost bond on NimBLE is not handled. Options for passkey and bonding are asked of Link (LINK-NEEDS entry 6); until they exist the stack's own default is used and the radio rule stands.
- **The status (decided).** PERMISSION_DENIED (7), sent with a cast. Link is asked to name 7 and 16 in its C and C++ headers (LINK-NEEDS entry 5).
- **The memory transport (decided).** `fw check` refuses it in a release build. The check is not written.
