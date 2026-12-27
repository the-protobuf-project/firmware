# Blink

A project for a device with one LED that a computer switches over Link. It is the first complete project of this repository (`firmware.yaml`, `link.yaml`,
`proto/`, `app/`, `link.lock`, `gen/`: docs/design/folders-build-flash.md, A.3). Status: the generated side is done; **nothing here has run on a board**, and
`app/` and the device build do not exist yet.

## What is in the folder

| Path | What it is | Who writes it | Edit by hand? |
| --- | --- | --- | --- |
| `firmware.yaml` | the board, the framework, the transport and the wiring of the LED | the owner | yes |
| `link.yaml` | Link's rules for this product: the standard service's rules, then the table name | the owner (`fw new` will write it) | yes |
| `proto/blink/v1/blink.proto` | the service `Blink` (`GetLed`, `SwitchLed`) and its three messages | the owner | yes |
| `app/` | the one struct with the two handlers. **Not there yet** (the next worker) | the owner | yes |
| `link.lock` | the table of ids: the wire contract of devices in the field. **Committed, never edited** | Link's plugin | never |
| `gen/` | everything generated, below. **Committed here, never edited** | `regen.sh` | never |
| `regen.sh` | the steps that make `gen/`. Temporary: the command `fw` will replace it | us | until `fw` |
| `.gitignore` | names `build/` (the build output of `fw`) | us | yes |

| In `gen/` | What it is | Made by |
| --- | --- | --- |
| `protos/tpp/firmware/v1/` | the standard protos, copied byte for byte from the repository's `proto/` | `regen.sh` |
| `link/` | the table unit `blink.table.hpp`, the service headers of `Blink` and of the standard `Device`, the contract `link.link.json`, the nanopb `.options` files | Link's plugin, role=device |
| `test/` | the same headers for the host (other names, so that device and host fit in one program), and `link.host.yaml` | Link's plugin, role=host |
| `nanopb/` | the C structs of `blink.proto` | nanopb 0.4.9.3 |

The design puts `gen/` in `.gitignore` (A.3) and has `fw build` write it. Until `fw` exists it is committed, so that a reader sees the files.

## The table

`link.lock` started from the standard lock (`proto/link.lock` of the repository), so the standard rows come first, for ever:
32 `tpp.firmware.v1.Device.ExecuteCommand`, 33 `...Device.PublishEvent`, then Blink's 34 `blink.v1.Blink.GetLed`, 35 `blink.v1.Blink.SwitchLed`.
The standard protos are in the same run. The device does **not** implement the standard service in build 1: no handler is registered for id 32, so Link
answers it as a known id with no handler (Unimplemented; from Link's documents, not run for this project). Nothing of the standard service is compiled: the headers `gen/link/tpp/firmware/v1/Device.*.hpp`
and `gen/test/tpp/...` are generated and not included, and no nanopb code of the standard messages is made here. What the rows cost the table:
`kTableSize` 2 to 4, `kMaxMessage` 12 to 240 (the largest standard reply), `kHandlersNeeded` 2 to 3. Use `Blink::Fits` (12 bytes), not the table's
`Fits`, when the link is to be small.

## Regenerate

```sh
# the variables are described at the top of regen.sh; the paths are yours
export TPP_PROTOC_GEN_LINK=<protoc-gen-link built from the link repository>
export TPP_NANOPB_DIR=<nanopb checkout> TPP_PYTHON=<python with the protobuf module>
export TPP_INC_GOOGLE=<folder with google/api, google/rpc> TPP_INC_BUF=<folder with buf/validate>
./regen.sh                       # checks link.lock and rewrites gen/; a second run gives the same bytes
REGEN_LOCK=update ./regen.sh     # only after a new method: appends rows to link.lock, then commit it
```

## Not there yet

- `app/app.hpp`, the application base (`gen/firmware/`), the codec glue and the wiring table: protoc-gen-firmware does not exist. `firmware.yaml` is read by nothing.
- The device library, the ESP-IDF build entry, the host program. The LED pin is `unknown` on purpose.
- **Question:** Link's serial transport and the console must not share one UART. Link's ESP32-S3 board defaults to UART1 (GPIO 17 and 18, Kconfig values);
  ESP-IDF's console is UART0 unless the image moves it. Which UART and pins the owner's board gives Link, and where the log goes, is not decided.
