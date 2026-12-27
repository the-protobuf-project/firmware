// What protoc-gen-firmware reads and the five files it writes.
import { box, boxWidth, type Hue, INK, line, MESSAGING, SOURCE, step, svg, text, zone } from "./kit/diagram.ts";

const outs: Array<[string, string]> = [
  ["NAME.wiring.hpp", "the wired pins"],
  ["NAME.codec.hpp", "the codec lines"],
  ["NAME.app.hpp", "the application base"],
  ["NAME.main.cpp", "entry for a computer"],
  ["NAME.app_main.cpp", "entry for ESP-IDF"],
];
const ins: Array<[string, string, Hue]> = [
  ["firmware.yaml", "wiring=", SOURCE],
  ["blink.proto", "the API graph, from kiln", SOURCE],
  ["Link contract", "contract=", MESSAGING],
  ["runtime-cpp", "runtime=, the boards", INK],
];
export default svg(
  980,
  430,
  "protoc-gen-firmware reads firmware.yaml, the proto's API graph, Link's contract and the runtime-cpp checkout, and writes five files under gen/firmware/: the wiring table, the codec lines, the application base and the two entries.",
  ins.map(([n, o, hue], i) => box(20, 30 + i * 76, 230, hue, n, o) + line(250, 58 + i * 76, 338, 186)).join("") +
    box(340, 160, 240, INK, "protoc-gen-firmware", "a kiln plugin") +
    outs.map(([n, o], i) => line(580, 188, 658, 58 + i * 76) + box(660, 30 + i * 76, 300, INK, n, o)).join("") +
    text(20, 415, "The wiring table needs only firmware.yaml; the other four also need the contract.", "note", "start"),
);
