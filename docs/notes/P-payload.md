# P-payload: device payload code, nanopb or FlatBuffers or Cap'n Proto
Scratch folders named here were not kept.

Marks: CHECKED (file:line or URL), MEASURED (command), PUBLISHED (URL), ASSUMED/ESTIMATE.
"Compiled" is not "tested". "Ran on this computer" is not "ran on a board". Nothing here ran on a board.
Work folder: the scratch folder of the payload test (not kept). Scripts there: cross.sh (objects, size), hostlink.sh (host link), san.sh (fuzz with ASan+UBSan), bfb.sh (Buffers-emitted .fbs).

## 1. Maintained runtime for small devices
| | Runtime | Last release | Licence | Maintainer |
|---|---|---|---|---|
| protobuf | nanopb (C99) | 0.4.9.3. CHANGELOG date 2026-11-11 (CHECKED nanopb/CHANGELOG.txt:1); release published 2026-11-19 (PUBLISHED https://api.github.com/repos/nanopb/nanopb/releases/latest) | zlib (CHECKED nanopb/LICENSE.txt:1-5) | Petteri Aimonen and contributors (LICENSE.txt:1) |
| FlatBuffers | flatbuffers C++ (header-only, with flatc) | v26.12.11, 12 Dec (year not on the page) (PUBLISHED https://github.com/google/flatbuffers/releases); same as installed flatc | Apache-2.0 (CHECKED /opt/homebrew/Cellar/flatbuffers/*/LICENSE) | Google repo google/flatbuffers |
| FlatBuffers C | flatcc: NOT ON DISK | v0.6.4, 2026-09-16 (PUBLISHED https://api.github.com/repos/dvidelabs/flatcc/releases/latest); repo pushed 2026-12-25, not archived | Apache-2.0 (PUBLISHED api.github.com/repos/dvidelabs/flatcc) | Mikkel F. Jørgensen, login mikkelfj |
| Cap'n Proto C++ | libcapnp + libkj | 1.6.1 (CHECKED capnp --version; tag v1.6.1 PUBLISHED api.github.com/repos/capnproto/capnproto/tags); repo pushed 2026-12-24 | MIT (CHECKED /opt/homebrew/Cellar/capnp/1.6.1/LICENSE) | Cloudflare and Sandstorm authors (LICENSE:1-2), org capnproto |
| Cap'n Proto C | c-capnproto: NOT ON DISK | archived 2023-11-04, last push 2023-04-23 (PUBLISHED https://github.com/jmckaskill/c-capnproto, api.github.com) | MIT (PUBLISHED) | nobody: archived |

Download to approve (not fetched): flatcc 0.6.4, source from https://github.com/dvidelabs/flatcc, Apache-2.0, size not checked (ESTIMATE under 5 MB). c-capnproto is archived: not recommended. Nothing else is needed.

## 2. Heap, exceptions, RTTI, C++ library
- nanopb: no heap unless PB_ENABLE_MALLOC (CHECKED docs/reference.md:14). Static strings need a .options max_size (CHECKED gen/nanopb/pin.pb.h, size 44). Calls only memcpy and memset (MEASURED: nm -u of the M33 objects). C: no exceptions, no RTTI, no C++ library.
- FlatBuffers C++: compiled -fno-exceptions -fno-rtti for host, M33, rv32 (MEASURED: cross.sh m33, rv32). Includes <string>, <vector>, <memory> (CHECKED /opt/homebrew/include/flatbuffers/stl_emulation.h:23-27), so it needs the C++ headers; no library symbols but memcpy/memcmp/memset, operator new/delete (referenced by the default allocator) and assert. The default builder allocates with new. With a fixed-arena Allocator (app_fb.cpp) the valid encode+decode made 0 operator new calls (MEASURED: bin/y_fb on host, heapcount.cpp). The verifier checks "size_ < max_size" with assert (CHECKED verifier.h:47).
- Cap'n Proto C++: written for exceptions. In -fno-exceptions mode a recoverable error is logged and a default is returned; a fatal one calls abort() (CHECKED /opt/homebrew/include/kj/exception.h:205-220). KJ_NO_EXCEPTIONS, KJ_NO_RTTI exist (CHECKED kj/common.h:147-177). MallocMessageBuilder with a zeroed stack segment made 0 operator new calls on a valid message (MEASURED: bin/y_capnp; malloc not counted). Cannot be built for a microcontroller: kj/mutex.h:37-46 includes <pthread.h> unless KJ_USE_FUTEX (MEASURED: M33 g++ stops with "pthread.h: No such file"); libcapnp and libkj sources are not on disk, only macOS archives; the host link pulls 14 members (arena, blob, layout, message, serialize of capnp; array, common, debug, exception, io, mutex, string, table, units of kj) (MEASURED: map/capnp.map). With -DKJ_USE_FUTEX=1 (a hack that only hides the header) the app and generated code compile (MEASURED) but nothing links.

## 3. Hostile input
MEASURED: san.sh. 100,000 mutated copies each of request and reply (bit flips, byte changes, truncation, tail overwrite), ASan + UBSan, host.
| | Result | What the check costs |
|---|---|---|
| nanopb | no sanitizer error; 43k of 100k request mutations accepted (they are still valid protobuf), rest rejected by pb_decode | inside decode; nothing extra. Stated invariants: never reads past bytes_left, never writes outside the struct (CHECKED nanopb/docs/security.md "Invariants") |
| FlatBuffers + Verifier | no sanitizer error; 18k accepted, 82k rejected | Verifier: +812 B code on M33 (2710 vs 1898), +1186 B on rv32; about +10 ns on a 52-byte reply on this host (85-90 vs 78-81 ns, MEASURED d_fb, d_fb_noverify). Defaults max_depth 64, max_tables 1,000,000, alignment check (CHECKED verifier.h:29-39) |
| FlatBuffers, no Verifier | AddressSanitizer SEGV in ReadScalar on the first bad offset (MEASURED bin/s_fb_noverify). A wrong message reads any address | none: this is the cost of skipping it |
| Cap'n Proto | no sanitizer error; but 52-57% of the mutated inputs made KJ throw (the rest accepted or rejected). Without exceptions that means abort() or a default | traversal limit and nesting limit are in ReaderOptions (app_capnp.cpp uses 64 words, depth 8). Defaults 64 MiB and 64 (PUBLISHED https://capnproto.org/cxx.html). Needs 8-byte aligned input: a Link payload pointer that is not aligned must be copied |
Not enforced by any format: enum ranges (the test program checks them), a text length of 32 (FlatBuffers and Cap'n Proto: app code; nanopb: .options max_size).

## 4. Sizes
Schemas: pin.proto, pin.fbs, pin.capnp, pin.options. Request: pin 17, level true, mode 1. Reply: pin 17, level true, status 2, text "gpio17 set high" (15 bytes) and a 32-byte text.
Encoded bytes (MEASURED: bin/h_<format>; protobuf bytes equal 'protoc --encode', MEASURED):
| | request | reply, text 15 | reply, text 32 |
|---|---|---|---|
| protobuf (nanopb) | 6 | 23 | 40 (nanopb _size says at most 44) |
| FlatBuffers, byte enums (pin.fbs) | 28 | 52 | 72 |
| FlatBuffers, from Buffers' emitted .fbs (enums are int) | 32 | 56 | 76 |
| Cap'n Proto, unpacked | 24 | 48 | 72 |
| Cap'n Proto, packed | 8 | 30 | not measured |
Code size, bytes, "size" text column (code plus read-only data), data and bss are 0 for all objects. Objects, not linked. Each row = app_<format> (encode and decode of both messages, verify for FlatBuffers) + library + generated tables. libc (memcpy, memset, memcmp) is not counted.
| | M33 (gcc 14.3, -Os) | rv32imac (clang 23, -Os) | host arm64 linked, dead_strip, minus stub |
|---|---|---|---|
| nanopb, default | 6984 (356+608+3735+2189+96) | 9582 | 11372 |
| nanopb, PB_BUFFER_ONLY + PB_NO_ERRMSG | 5628 | 8452 | 9456 |
| FlatBuffers C++ with Verifier | 2710 | 4392 | 7468 |
| FlatBuffers C++ without Verifier | 1898 | 3206 | 5670 |
| Cap'n Proto app + generated | 956 + 2028 = 2984 (no exceptions, futex hack) | 1068 + 2028 = 3096 | 88159 with libcapnp and libkj (includes unwind tables) |
| Cap'n Proto runtime | cannot build | cannot build | in the last column |
Caveats. (a) rv32imac used Homebrew clang 23 with the C and C++ headers of the arm toolchain, for declarations only: ESTIMATE-quality, and never compare across columns (different compilers). (b) FlatBuffers is header-only, so its number grows with each table; nanopb's library cost is fixed and each message adds about 100 B of tables. One message pair does not show the crossover. (c) The Cap'n Proto M33 number leaves out the runtime, so it is a floor. (d) Host linked numbers include eh_frame and unwind tables.
Other MEASURED: reply encode+decode on this host: nanopb 203-237 ns, FlatBuffers 85-105 ns, Cap'n Proto 72-79 ns (bin/d_*, one core). Host numbers say nothing about a Cortex-M.
PUBLISHED, not measured: flatcc "read-only monster binary about 13K, object file about 6K, builder example under 50K" (https://github.com/dvidelabs/flatcc).
RAM, stack: not measured.

## 5. What Buffers generates today
Read at origin/main (04fe2a9, which holds d555ee9); the worktree .worktrees/buffers-on-kiln is at the same commit (CHECKED: git log).
- Schema only by default. FlatBuffers emits .fbs, Cap'n Proto emits .capnp (README.md:244-247). "Without --lang, schema is emitted and nothing is invoked" (CHECKED: buffers generate --help, installed 0.2.4).
- FlatBuffers languages go through flatc: FLATC_FLAGS includes --cpp (crates/buffers-langs/src/generators.rs:16-36). C goes through flatcc: tools.rs:53-60 (binary flatcc), tools.rs:82-88 (args -a -I SCHEMA -o OUT), flatcc.rs:58-96 (runs in a temporary copy that adds one declaration), run.rs:67. flatcc is optional in doctor. flatcc refuses five constructs, among them an enum with no zero value; 108 of 133 emitted .fbs files accepted (README.md:314-333). The README says C works "for the files it accepts; new in this version" (README.md:292). Not run by me: flatcc is not on disk.
- Cap'n Proto: only C++ through capnp itself (generators.rs:38-45, 89-91; README.md:441-444). No C. No capnpc-c in the list (generators.rs:41-51). README.md:292-293 table: C for capnp is "-".
- Bounds: schema.proto FieldOptions has max_len and fixed_len (crates/buffers-core/src/pb/schema.rs:76-81). Only ROS prints them (targets/ros/types.rs:47-57). grep finds no use in targets/flatbuffers or targets/capnp (MEASURED: git grep, no output). The comment at schema.rs:79 says FlatBuffers fixed arrays, but no code does that. FlatBuffers can emit a fixed "struct" for messages that pass the layout check: scalars only, no string, no bytes, no oneof, no optional (targets/flatbuffers/record.rs:15-36; graph/layout.rs:86-110).
- nanopb or .options: none. 'nanopb' appears only in docs/out-of-scope.md (10 lines). Section 2 there (lines 81-112) says a nanopb C target from bounds is proposal 0029, Draft, and not part of the port. "docs/out-of-scope.md:47-48": FlatBuffers, Cap'n Proto, Thrift and Wire print no bounds.
- Real output (installed buffers 0.2.4, the Go version, not the rewrite; the rewrite "reproduces v0.2.4", out-of-scope.md:3): buffers-try/. The .fbs has "enum Mode : int", "pin:uint", "text:string" with no bound. The .capnp has "text @3 :Text" with no bound. 'buffers generate --lang c -t flatbuffers' failed: 'flatbuffers cannot emit "c"; flatc supports: cpp, ...' (that is 0.2.4; the rewrite adds C through flatcc).

## 6. Link's side (snapshots: link 403cb23, runtime-cpp 18bf2f6)
Link core and runtime are codec-neutral. The generator is not.
Neutral (CHECKED):
- C hook: struct tpp_link_codec {encode, decode, max_size} on void* (runtime-cpp/link/include/tpp/link_typed.h:19-24). C++: CodecFor<T> specialisation, T default constructible (link/include/tpp/link/cpp/codec.hpp:24-35).
- Codec ids 2 FlatBuffers and 3 Cap'n Proto exist (include/tpp/link/codes.h:86-92; cpp/types.hpp:20-24). The codec is chosen in SETUP from both CODECS lists (link/docs/spec.md:777-785 "Link never looks inside a payload").
- Core and generated API compile with no payload library (docs/generator.md:2443-2447).
Protobuf-only (CHECKED, paths under plugin/ of the link snapshot):
1. src/config/mod.rs:103-106: 'codec: "X" is not supported; only protobuf in v1'. So link.yaml refuses it.
2. src/emit/c_service_event.rs:157: *_use returns INVALID_ARGUMENT when codec_id != TPP_LINK_CODEC_PROTOBUF. c_service_head.rs:79 and :132 say the same in the header. src/emit/table_c.rs:48 writes {TPP_LINK_CODEC_PROTOBUF}. src/emit/cpp_service.rs:107 writes kId = Codec::Protobuf. generator.md:2392.
3. src/emit/mod.rs:102-108: the payload header is c_include, else NAME.pb.h. cpp: cpp_service.rs:95. c: c_service.rs:151. opts.rs:103-105 reads c_include=proto=header. So a FlatBuffers or Cap'n Proto header can be named, but see 4.
4. src/names.rs:25-27 c_type = dots to underscores (the nanopb name, pin_v1_PinCommand). flatcc names are different (the type is a table pointer or a *_table_t); flatc C++ gives a table class that is not constructible; Cap'n Proto C++ gives Reader and Builder types. The C++ code names ::pin::v1::PinCommand (names.rs:31-34) and needs a value type that CodecFor<T> can decode into.
5. Sizes: src/model/sizes.rs:1 and generator.md:666-682 compute protobuf varint arithmetic. By hand (ESTIMATE, not run) PinReply = 6+2+2+34 = 44, equal to nanopb's _size 44 (MEASURED). The real maxima of the other formats are 72-76 bytes, so the constant would be 28-32 bytes short: encode would return BUFFER_TOO_SMALL against that scratch.
6. docs/generator.md:689 and :2394-2414: Link does not write .options and does not include nanopb headers; nanopb_assert=1 adds _Static_assert(size <= MAX_SIZE). The nanopb adapter folder is "not approved to be added yet" (generator.md:2399, 2594). The starter uses a hand-written codec (examples/starter/README.md:75-76, 212-213, 228-229).
What to change for another codec (ESTIMATE):
a) config/mod.rs:103-106: accept a codec name and carry its id in Config. b) Replace the five literals in item 2 by that id. c) Per-codec type names and a per-codec max size: either a size calculator per codec, or take max sizes from the payload generator (Buffers) by a link.yaml field; reuse of the protobuf rule is wrong. d) A plain value struct per message that the application sees (see 8). e) Tests: the golden files and tests/e2e use stand-in protobuf codecs.
Kotlin side: generated Kotlin takes a Codec<T> per message and imports no payload class (generator.md:2443-2446; Kotlin adapter for protobuf-java exists: generator.md:2430-2441). Any codec can be given.

## 7. The other end
Link runtimes today: runtime-cpp (C, C++) and runtime-kotlin (Kotlin, Android) (link/README.md:36-37). There is no Go or Rust Link runtime on that list, so a computer in Go or Rust has no Link side today, whatever the codec (ASSUMED complete: only README read).
| | Kotlin phone | Go | Rust |
|---|---|---|---|
| protobuf | protobuf-java 4.36.1, BSD-3-Clause; adapter built (generator.md:2430-2441) | google.golang.org/protobuf (PUBLISHED knowledge, not fetched) | prost or protobuf crates (not checked) |
| FlatBuffers | Buffers README: Kotlin round trip yes, kotlin-kmp fails (README.md:298) | round trip yes (README.md:294) | round trip yes (README.md:295) |
| Cap'n Proto | fails: capnpc-java aborts on the service interface (README.md:297-298) | fails on an enums-only file (README.md:294) | yes, capnpc-rust, compiled (README.md:295) |
These cells are Buffers' own results for its test schemas, not for pin.

## 8. Recommendation
Default: protobuf wire, nanopb on the device. Runner-up: FlatBuffers (flatc C++ on C++ builds, flatcc on C builds), with the Verifier always on.
Why: smallest on air (6 and 23 bytes against 28 and 52 for FlatBuffers); a 20-byte Link packet with 3 header bytes (spec.md:748) holds 17 payload bytes, so 23 bytes is 2 packets and 52 is 4 (ESTIMATE); bounds are checked inside decode (no separate step to forget); no heap with .options; C, no C++ library; actively maintained (Nov 2026); the Link generator, sizes and Kotlin adapter work with it today, and Buffers has nanopb planned (proposal 0029, Draft). Cost: .options files are hand-written until Buffers emits them; nanopb's fixed code is 5.6-7.0 kB on M33, FlatBuffers' first message cost less (2.7 kB), so FlatBuffers may win for a very small message set (one pair measured).
Not Cap'n Proto: C++ runtime does not build for a microcontroller as is, needs exceptions or aborts on hostile input, wants aligned words; the C runtime is archived.
Does the application stay the same when the codec changes? Yes, if it sees plain structs, not accessors. nanopb gives plain structs. FlatBuffers and Cap'n Proto give accessors on a buffer (or heap objects with the object API), which is a different API. The test program (api.h, cmd_t and rep_t, 4 functions per format, 34 to 53 lines per format in app_nanopb.c, app_fb.cpp, app_capnp.cpp) shows the shape: the codec is an adapter between a plain struct and bytes, and the application does not change. Nobody generates those plain structs for FlatBuffers or Cap'n Proto today: Buffers emits schemas only, Link names *.pb.h types. So "same application code" is achievable but needs a generator step that does not exist.

## 9. Not checked
Anything on a board. RAM and stack. flatcc, c-capnproto (not on disk). Cap'n Proto without exceptions at run time. The Buffers rewrite itself (read, not built; installed binary is 0.2.4). More than one message pair. Link with a non-protobuf codec (read only). Go and Rust ecosystems beyond Buffers' README. Which phone BLE stack. A stray empty directory (x, in the system temp folder) was created by one of my commands and removed at once (outside the allowed folders; empty).
