// One proto, four generators: the backend, the wire, the device and, optionally, buffers.
import { box, boxWidth, type Hue, INK, line, loop, MESSAGING, SOURCE, DATA, svg, text, zone } from "./kit/diagram.ts";

const rows: Array<[string, string, Hue, string, string, boolean]> = [
  ["protoc + gRPC", "the grpc plugin", INK, "gRPC stubs", "the backend's service and client", false],
  ["protoc-gen-link", "typed calls", MESSAGING, "Link code", "ids in link.lock", false],
  ["buffers", "optional", DATA, "blink.fbs, blink.capnp", "slots in buffers.lock", true],
  ["protoc-gen-firmware", "with firmware.yaml", INK, "device code", "app base, wiring, entry", false],
];
const dash = (s: string) => s.replace(/class="node( ink)?"/, (m) => m.slice(0, -1) + ' dash"');
export default svg(
  1000,
  380,
  "One blink.proto goes through four generators: protoc with gRPC makes the backend's service and client, protoc-gen-link the typed calls on the wire with ids in link.lock, protoc-gen-firmware with firmware.yaml the device's app base, wiring and entry, and optionally buffers makes blink.fbs and blink.capnp with slots in buffers.lock.",
  box(20, 80, 200, SOURCE, "blink.proto", "the one service") +
    box(20, 288, 200, SOURCE, "firmware.yaml", "the wiring") +
    rows
      .map(([g, gn, hue, o, on, opt], i) => {
        const y = 30 + i * 86;
        const gb = box(290, y, 240, hue, g, gn);
        const ob = box(620, y, 340, INK, o, on);
        return line(220, 108, 288, y + 28) + (i === 3 ? line(220, 316, 288, y + 28) : "") + (opt ? dash(gb) : gb) + line(530, y + 28, 618, y + 28) + (opt ? dash(ob) : ob);
      })
      .join("") +
    text(20, 368, "Dashed: optional. The firmware's payload is protobuf today, by nanopb.", "note", "start"),
);
