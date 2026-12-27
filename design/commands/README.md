# Three ways to write device commands: A, B, C

Same four commands in each: GetInfo, ReadPin, WritePin, Restart.
Same extras: list, batch of up to four, Restart as "accepted, then done later".
The protos are unchanged: `a/v1`, `b/v1`, `c/v1` in this folder.

| Form | Shape |
|---|---|
| A | One method. A command enum and the body as bytes. |
| B | One method. A oneof with a typed message for each command. |
| C | One method for each command, plus GetCapabilities and ExecuteBatch. |

Every number is marked with the command that made it ([M1]..[M8], listed at the end), or ESTIMATE, or CHECKED (file:line).
"Compiled" is not "tested". "Ran on this Mac" is not "ran on a board". Nothing here ran on a board.

## What was built

- `gen/<form>/link`: protoc-gen-link output, api=service, target=c+cpp, role=device, with a link.lock.
- `gen/<form>/nanopb`: nanopb 0.4.9.3 output (C structs and tables). Bounds are in `sketch/<form>/device.options`.
- `sketch/<form>`: the hand-written device side in C++20 on the generated `Device` service class.
- `sketch/stubs.hpp`, `shared.hpp`, `nbcodec.hpp`: the same for all forms.
- Link core and its drivers are NOT in any size. Only the header-only C++ layer that the dispatch instantiates is.
- Link links its payloads by C++ names in `commands::a::v1`. nanopb makes C names. A hand-written glue header (7 to 22 lines) maps them.
- The generated Link code includes `commands/a/v1/device.pb.h`. nanopb makes a file of the same name. So nanopb runs with `-e .nb`.

## Table 1. Measured numbers

| What | A | B | C | Mark |
|---|---|---|---|---|
| Link ids (methods) | 1 | 1 | 6 | MEASURED [M1] |
| kHandlersNeeded | 1 | 1 | 6 | MEASURED [M1] |
| kMaxMessage, bytes (Link's number) | 295 | 245 | 312 | MEASURED [M1] |
| Link output: files, lines (c+cpp) | 10, 667 | 10, 667 | 10, 1350 | MEASURED [M1] |
| nanopb output: files, lines | 6, 859 | 6, 1053 | 8, 980 | MEASURED [M2] |
| Hand-written lines: form files (code lines) | 125 (110) | 107 (93) | 141 (123) | MEASURED [M8] |
| Hand-written lines: shared by all (stubs, checks, codec) | 54 | 54 | 54 | MEASURED [M8] |
| Lines for a fifth command shaped like ReadPin | about 10 | about 9 | about 12 | ESTIMATE from the lines of ReadPin [M8] |
| Wire: WritePin pin 5 high, request / reply, bytes | 8 / 4 | 6 / 4 | 4 / 0 | MEASURED [M3] |
| Wire: ReadPin pin 5, request / reply | 6 / 8 | 4 / 6 | 2 / 2 | MEASURED [M3] |
| Wire: GetInfo (12-byte model, 5-byte version), request / reply | 2 / 29 | 2 / 27 | 6 / 29 | MEASURED [M3] |
| Wire: batch ReadPin, WritePin, ReadPin, request / reply | 30 / 32 | 22 / 26 | 20 / 22 | MEASURED [M3] |
| Code, Cortex-M33 -Os, linked, bytes | 9,184 | 8,544 | 9,824 | MEASURED [M4] |
| Code, this Mac arm64 -Os, dead-stripped, bytes | 15,568 | 14,684 | 19,261 | MEASURED [M5] |
| RAM: sizeof largest request / reply struct, Cortex-M33 | 292 / 292 | 144 / 232 | 136 / 290 | MEASURED [M6] |
| RAM: same, this Mac | 296 / 300 | 144 / 268 | 136 / 324 | MEASURED [M3] |

The wire bytes are the payload only. The Link header is not counted.
nanopb and `protoc --encode` gave the same bytes for all 21 messages. See `encode-check.txt` in the scratch folder.
GetInfo in C is bigger on the wire because the resource has a `name` ("info"): 4 bytes in the request and 6 in the reply.

What the code number holds [M4]. It is text plus read-only data after `ld --gc-sections` from the registration function.
It has the nanopb tables, the nanopb runtime that is reachable, the codec glue, the dispatch, and the Link C++ templates.
It has no Link core, no libc (strcpy, strcmp, memcpy are left undefined) and no stub bodies.
The Link core alone is 21,447 B on Cortex-M4 with streaming (the repository's number: runtime-cpp/README.md:410, not re-measured).

Parts of the code number, from the link map. They add up to about 650 B more than the total, because the map counts merged strings before they merge.

| Part | A | B | C |
|---|---|---|---|
| nanopb generated tables | 572 | 908 | 724 |
| nanopb runtime (same source; what is reachable differs) | up to 6,897 | up to 6,897 | up to 6,364 |
| dispatch and codec glue (hand-written, instantiated) | 1,784 | 806 | 2,207 |
| Link C++ layer, same in all forms | 208 | 208 | 208 |
| Link C++ layer typed by the form (service class, reply, thunks) | 376 | 376 | 1,010 |
| Everything except the nanopb runtime | 2,940 | 2,298 | 4,149 |

The nanopb error strings are in the runtime. `PB_NO_ERRMSG` was not set.
Unlinked objects, for the record [M4]: dispatch.o is 2,368 / 1,390 / 2,856 B. The nanopb runtime objects are 6,532 B in each.

## Table 2. What each form does

| For | A | B | C |
|---|---|---|---|
| Unknown command | Reply OUTCOME_UNKNOWN_COMMAND and the number is echoed. MEASURED [M3]: request 0863, reply 08631003. | Reply OUTCOME_UNKNOWN_COMMAND. The number is lost. A field 7 from a newer host decodes as no member set. MEASURED [M3]: reply 0803, decode of 3a00 gives which_command 0. | No code of ours. If the id is above the agreed count the host sender refuses it, nothing is sent (spec.md:789, :473). If it arrives, the device answers UNKNOWN_ID and the host call ends UNIMPLEMENTED (spec.md:367 step 8, :561). A known id with no handler is NO_HANDLER, also UNIMPLEMENTED (base_dispatch.hpp:21, :33; spec.md:88, :561). Not run. |
| List | LIST_COMMANDS. Reply 14 B. The list is a hand-written loop. MEASURED [M3] | ListCommandsArgs. Reply 12 B. It lists field numbers, and 6 (batch) is not valid in a step. MEASURED [M3] | GetCapabilities with name "capabilities". Request 14 B, reply 22 B. MEASURED [M3] |
| What Link tells the host at the handshake | Ids only: the device's table size n, digests of every prefix, and the agreed count m (Ev::Open arg = m). It sends no method names. CHECKED spec.md:113, :789; types.hpp:42-46, :158 | same | same. So a table of 6 ids can be seen as "m = 6", but a method with no handler is only found by calling it. |
| Batch | Command BATCH. Bodies are bytes inside bytes. A BATCH step answers NOT_ALLOWED. MEASURED [M3] | BatchArgs, typed. A step with no member answers UNKNOWN_COMMAND. MEASURED [M3] | ExecuteBatch, typed. It repeats B's oneof. A step with no member answers UNKNOWN_COMMAND. MEASURED [M3] |
| Several requests as one unit in Link | No. The rg of spec.md, api.md and generator.md finds no batch, atomic or transaction. Calls can be open together (max_calls default 4, limits.hpp:25), but a REQUEST holds the channel until its final ACK (spec.md:550). CHECKED | same | same. Without ExecuteBatch, C sends one request after another. |
| Slow command | Reply ACCEPTED at once. Restart: reply 08041002. MEASURED [M3] | Reply ACCEPTED with an empty member. Reply 08022a00. MEASURED [M3] | RestartResponse is empty. The reply itself is the "accepted". The outcome ACCEPTED shows only inside a batch. MEASURED [M3] |
| What Link offers for a slow call | A call may last 1..2,097,151 ms (spec.md:462, :498). The handler may keep its Reply and answer later (call.hpp:84). The generated default is 5000 ms. A server stream is built into the C++ layer: StreamReply (stream_call.hpp:73-75), ServerStreamCallee (ports_stream.hpp:92), serve (base.hpp:99-118), on by default (options.bzl:20). It costs 2,938 B of code on Cortex-M4 (runtime-cpp/README.md:410, the repository's number). None of the three protos declares a stream. Restart cannot answer later: the restart ends the session and open calls end UNAVAILABLE (spec.md:758). | same | same. A stream would be one more rpc. In A and B it would be a second method beside ExecuteCommand (ESTIMATE). |
| A fifth command | One case and one number in the list loop. No new Link id. | One case and one number in the list loop. No new Link id. | One function, one batch case, one registration, two glue aliases. A new id: kHandlersNeeded 6 to 7, a new lock entry. |
| Old device, new host with more methods | The table is the same (one id), so the link always opens. A new command gets UNKNOWN_COMMAND with the number. | The link always opens. A new command gets UNKNOWN_COMMAND without the number. | It opens if the old table is a prefix of the new one: agreed count m = min, ids 32..31+m work (spec.md:789, :794). Calls above m are refused by the host, nothing is sent. If the tables diverge, m is 0 and no id works (spec.md:795). |
| Schema differs | SCHEMAS_DIFFER event, Link continues (spec.md:802). Any new command changes the digest in every form. | same | same |
| Types in the application code | Bodies are bytes. Every command packs or unpacks by hand. A wrong body for the command is not caught: READ_PIN with a WritePinArgs body returned OK. MEASURED [M3] | Typed members: `in.read_pin.pin`. The type is tied to the member. | One typed function for each command. The handler has the typed request and Reply. The batch calls the same functions. |
| kiln -D warnings | exit 0 [M7] | exit 0 [M7] | exit 1: core::0131::synonyms (ReadPin, device.proto:36) and core::0136::verb-noun (Restart, :52). Not fixed. [M7] |

## Findings

B has the smallest code (8,544 B on Cortex-M33, 14,684 B on the Mac) and the least hand-written code (93 code lines in the form files, 9 for a fifth command).
C has the most code (9,824 B, 19,261 B) and the most hand-written lines (123). C has the smallest messages on the wire for WritePin, ReadPin and the batch; B has the smallest for GetInfo; C's GetInfo and GetCapabilities requests are the largest.
A has no types between the command and its body: the compiler cannot see a wrong body, and the test accepted one.
B cannot say which command it did not know. C cannot say "unknown command" in the proto at all, and it fails two kiln rules.
No form can run a long command in Link's own way (reply later, or a stream) without a change to its proto, and none can send several requests as one unit without its own batch message.

## Things that looked wrong or surprising

- Link says kMaxMessage is 245 for B. nanopb says the largest ExecuteCommandResponse is 381. The two disagree [M1][M2]. The likely cause is that nanopb counts 10 bytes for each int32 in `known` and does not read the buf.validate range (ESTIMATE). A and C agree (295, 312).
- nanopb enums are one byte on this ARM ABI (__ARM_SIZEOF_MINIMAL_ENUM is 1, short enums): sizeof differs from the Mac. A command number above 255 was not tested there. Not checked.
- A `google.protobuf.Duration` that is REQUIRED has presence in nanopb: all forms check `has_delay`. With no check, a missing delay would restart at once.
- Every form must check what buf.validate says (pin 0..48, delay at most 60 s). Link does not run it. The three share `shared.hpp` for it.
- Each handler runs the command, then answers. If the answer is refused with Busy, the host sends the request again (call.hpp:97, status.hpp:35) and the command runs twice. WritePin and ReadPin are safe to repeat. Restart is not a pure repeat. The sketches do not guard it.
- No proto is wrong. The B comment lists field numbers 1..6 as "known", and 6 cannot be used inside a step.

## Not checked

- The Link core was not built or run. The unknown-id, handshake and prefix claims are from the spec and headers (CHECKED), not from a run over a wire.
- `serve()` was compiled and linked into the size, but not run. The host test calls `handle()` and the `do_*` functions directly.
- No board. Cortex-M33 means GCC 14.3 of the Zephyr SDK 1.0.1, -mcpu=cortex-m33, soft float, -fno-exceptions -fno-rtti, C++20.
- No libstdc++ or libc code is in the sizes. Stack use of the handlers was not measured.
- The C output of protoc-gen-link (`*.service.c`) was made but not built.
- Nothing needs a download. nanopb 0.4.9.3 and the Python with protobuf 7.37.1 were on disk (`.toolchains/nanopb-venv`; `venv` and `esp-venv` have no protobuf module).

## Commands

All of M1, M2, M4, M5 and the host test of M3 are in `measure.sh` in the scratch folder
(`/private/tmp/claude-501/s/301663901606/scratchpad/shape/commands/measure.sh`), output in `results.txt` next to it.

- [M1] `protoc --plugin=protoc-gen-link=.../target/release/protoc-gen-link -I design -I .tools/include -I thirdparty/proto --link_out=gen/F/link --link_opt=target=c+cpp,api=service,role=device,lock=link.F.lock commands/F/v1/*.proto`. The plugin is built with `cargo build --release --offline --locked`. The lock is made by a first run without `lock=`; the second run changes nothing. Numbers are in `gen/F/link/link.table.hpp`; lines by `wc -l`.
- [M2] `protoc --plugin=protoc-gen-nanopb=... --nanopb_out="-f sketch/F/device.options -e .nb --cpp-descriptors -x ...:gen/F/nanopb" ...`.
- [M3] `./t1 ./t2 ./t3` (the host test, `scratch/test/main.cpp`) printed the bytes. They were compared with `protoc --encode=TYPE -I design design/commands/F/v1/FILE.proto < text | xxd -p`.
- [M4] `arm-zephyr-eabi-g++ -mcpu=cortex-m33 -mthumb -std=c++20 -fno-exceptions -fno-rtti -Os -ffunction-sections -c sketch/F/dispatch.cpp`; the nanopb C files with `arm-zephyr-eabi-gcc -Os`; `arm-zephyr-eabi-ld -T link.ld --gc-sections --unresolved-symbols=ignore-all -u SYM -e SYM *.o`; `arm-zephyr-eabi-size linked.elf`.
- [M5] `clang++ -std=c++20 -fno-exceptions -fno-rtti -Os -c`; `clang++ -dynamiclib -Wl,-dead_strip -Wl,-exported_symbol,SYM -Wl,-undefined,dynamic_lookup *.o`; `size -m linked`: __text + __const + __cstring.
- [M6] An array `char sz[sizeof(T)]` compiled with `arm-zephyr-eabi-g++ -mcpu=cortex-m33`, read with `arm-zephyr-eabi-nm -S`.
- [M7] `cd design && kiln -D warnings -I . commands/F` (kiln 0.3.0).
- [M8] `wc -l` of the form files; code lines leave out blank lines and `//` lines. Form files: dispatch.hpp, dispatch.cpp, device.options, the glue headers.
