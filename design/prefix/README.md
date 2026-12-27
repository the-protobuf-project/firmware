# Prefix rule test (throwaway)

Question: a general tool whose id table is a PREFIX of a product device's table can use the ids of that prefix; tables that diverge disable every id
(link spec.md 9.3, generator.md "one application, one run, one table"). Tested with the real C++ runtime (runtime-cpp ae96e81) at both ends of Link's
memory wire and the real protoc-gen-link (link 60d1346, built offline), nanopb 0.4.9.3 for the payloads. **Everything ran on this computer** (Apple clang 21, arm64, macOS,
protoc 37.0, cmake 4.5.2). Nothing ran on a board. Copied from design/blink: the shape of CMakeLists.txt, generate.sh, test/host.hpp, test/rig.hpp, the codec glue.

## Result (7 tests, 0 failed; the same 7 pass in the build with -fsanitize=address,undefined)
| Test | One line |
| --- | --- |
| 1 tool_with_prefix_table_works_and_both_sides_see_schemas_differ | PASS: the tool (2 rows) calls ExecuteCommand (Reboot, SetLogLevel) on the device (4 rows) and gets DeviceEvent; both sides are told SchemasDiffer then Open(arg 2); no NamesDiffer. |
| 2 newer_tool_unknown_oneof_member_is_skipped_by_old_device | PASS: the same two rows, so the same events. Identify (a member the device lacks) reaches the handler, nanopb skips it, the handler sees "no member set"; no refusal counter moves. |
| 3 diverged_tables_disable_every_id_on_both_sides | PASS: both sides are told NamesDiffer, SchemasDiffer, Open(arg 0); the session is open and PING works; every id (32, 33, 34) is UnknownId at its sender and nothing is sent. |
| 4 product_host_with_full_table_works | PASS: 4 rows on both sides, Open(arg 4), no differ event, all four methods work. |
| lock tests (3) | PASS: the lock made from the general lock keeps both general entries byte for byte; a run with no lock puts the product rows first; check mode refuses the stale lock. |

## What the application is told (printed by the tests, [show] lines)
| Case | Tool | Device |
| --- | --- | --- |
| 1 prefix | [SchemasDiffer, Open(2)]; own rows 2, agreed 2 | [SchemasDiffer, Open(2)]; own rows 4, agreed 2 |
| 2 newer tool | [SchemasDiffer, Open(2)] | [SchemasDiffer, Open(2)]; handler ran with "none set"; answered Unimplemented (the sketch's choice, not Link's) |
| 3 diverged | [NamesDiffer, SchemasDiffer, Open(0)]; own rows 3, agreed 0 | [NamesDiffer, SchemasDiffer, Open(0)]; own rows 4, agreed 0 |
| 4 full table | [Open(4)] | [Open(4)] |
Findings from these runs:
- The agreed count comes only as Open's arg and tpp_link_peer_info.agreed_names. Link does not tell a side the peer's row count. The device can tell its table is longer (4 > 2). The tool cannot: 2 = 2.
  Its only sign is SchemasDiffer, which fires in every prefix case because the schema digest covers all messages of the run (the tool's 2 rows have fewer messages).
  The same event fires in test 2, where the rows are equal: SchemasDiffer cannot say "rows" or "members". The application decides what it means.
- A tool needs its own generated table unit: Use refuses a link made with another table (generator.md 12.13.3). One generated general table cannot serve the product's 4-row link.
- A new oneof member costs no row and no digest change (hash and digest cover names only). Old receivers skip it silently; the application must answer "no member set" itself.
- Each world is compiled in its own file with its own namespaces and table name; the newer general messages got their own C prefix (nanopb -s package=..., nanopb only), because the same message names cannot be two C types in one program.

## How the general rows come first (real files in locks/)
- `locks/general.link.lock`: general proto alone, no input lock: ids 32 DeviceEvent, 33 ExecuteCommand.
- `locks/product.link.lock`: run over general + product with `lock=locks/general.link.lock,lock_mode=update`: the two general entries unchanged, GetDistance 34, SetThreshold 35 appended.
- `locks/other.link.lock`: the same start, then Calibrate 34 (the diverged tool). Rows 1 and 2 agree, row 3 differs.
- `locks/fresh-both.link.lock`: the same two protos with NO lock: the product rows get 32, 33 (package acme sorts before tpp), the general rows 34, 35, and their hashes and digests change
  (the id is in the entry's text). That table is not a prefix of the general one. The product package is named so on purpose.
- `locks/check-refused.txt`: lock_mode=check with the general lock on a product run is refused ("link.lock is stale"): a product run must be an update run that starts from the general lock.
So yes: a lock that holds only the general rows can be given to a product run, and the product rows are appended after them.

## Commands (placeholders: LINK = link at 60d1346, RT = runtime-cpp at ae96e81, NB = nanopb 0.4.9.3 source, W = scratch folder)
~~~sh
D=<this folder>                                          # embedded/firmware/design/prefix
TPP_LINK_SRC=$LINK $D/generate.sh $W/work                # locks/ and gen/ (cargo --offline, protoc, nanopb's Python); exit 0; a second run gave byte-identical gen/ and locks/
cmake -S $D -B $W/build -DTPP_RUNTIME_CPP=$RT -DTPP_NANOPB_DIR=$NB && cmake --build $W/build -j8 && $W/build/prefix_test
cmake -S $D -B $W/build-san -DTPP_RUNTIME_CPP=$RT -DTPP_NANOPB_DIR=$NB -DTPP_SANITIZE=ON && cmake --build $W/build-san -j8 && $W/build-san/prefix_test
~~~
Flags: C++20 (-std=c++20), -Wall -Wextra -Wpedantic -Werror on all our code, the generated code and nanopb's C; the sanitizer build adds -fsanitize=address,undefined to everything, Link's libraries too.
Link's own libraries are built by its CMake with its own flags.

## What was not shown
- Anything on a board, any transport but the memory wire, any timing or size on a chip.
- An id that ARRIVES at a side that does not have it (the UnknownId answer on the wire): both senders refuse locally, so the answer is never needed here.
- The wrong lock over the wire: fresh-both.link.lock was only compared at lock level (digests differ); no device was built from it.
- The other direction: an OLDER tool with a NEWER device (an event with a member the tool lacks), and a new member larger than the old max_message.
- Retired rows, streaming calls, other codecs than nanopb protobuf, the Kotlin runtime, kiln, the layout of firmware.yaml.
- That the product's own proto may be changed later without touching the general rows: only the append of the product rows was shown.
