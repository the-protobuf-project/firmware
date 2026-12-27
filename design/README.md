# Sketches

Small programs that prove the design can be written as shown. They run on a computer with a
simulated chip, never on a board. **They are not the firmware** and are thrown away after the
build starts. The real code goes where [What is generated](../docs/design/generated.md) says; the real Blink is [`examples/blink`](../examples/blink).

| Folder | What it proves |
| --- | --- |
| [`blink`](blink) | An LED switched over Link. **Start here:** [`app/app.hpp`](blink/app/app.hpp). |
| [`parking`](parking) | The battery parking sensor: reports, heartbeat, settings, deep sleep. |
| [`commands`](commands) | The three command forms, with generated code and sizes. |
| [`prefix`](prefix) | One general tool can talk to different products. |
| [`editions`](editions) | Blink in edition 2023 gives the same bytes as in proto3. |
| [`power`](power) | The battery estimate, as a small Rust program. |

Inside `blink` and `parking`:

| Folder | What it is | In the real product |
| --- | --- | --- |
| `app/` | The application | You write it |
| `fw/`, `hw/` | A small version of the device library. `parking` has its own `fw/` and uses the `hw/` of `blink` | Shared runtime, in `runtime-cpp` |
| `gen/` | Output of Link's plugin and nanopb | Generated |
| `would-generate/` | Written by hand here, as firmware's own plugin would write it | Generated |
| `sim/`, `test/` | The simulated chip and the tests | `sim/` in `runtime-cpp` |
