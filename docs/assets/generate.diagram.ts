// What one fw generate runs, in order, and what comes after: build, flash, watch.
import { box, boxWidth, type Hue, INK, line, MESSAGING, SOURCE, step, svg, text, zone } from "./kit/diagram.ts";

type Item = [name: string, note: string, hue: Hue];
const gap = 28;
function row(y: number, items: Item[], x0 = 20, labels: string[] = [], nums = false): { body: string; end: number } {
  let x = x0;
  let body = "";
  items.forEach(([name, note, hue], i) => {
    const w = boxWidth(name, note);
    if (i > 0) body += line(x - gap, y + 28, x, y + 28, labels[i - 1] ?? "");
    if (nums) body += step(x, y - 30, i + 1);
    body += box(x, y, w, hue, name, note);
    x += w + gap;
  });
  return { body, end: x - gap };
}

const gen: Item[] = [
  ["firmware.yaml", "read and checked", SOURCE],
  ["standard protos", "to gen/protos", INK],
  ["protoc-gen-link", "device role", MESSAGING],
  ["protoc-gen-link", "host role", MESSAGING],
  ["nanopb", "to gen/nanopb", INK],
  ["protoc-gen-firmware", "five device files", INK],
];
const after: Item[] = [
  ["fw build", "checks gen/ first", INK],
  ["fw flash", "the image", INK],
  ["fw watch", "the console", INK],
];
const a = row(130, gen, 20, [], true);
const b = row(270, after, 20, ["", ""]);
export default svg(
  a.end + 20,
  360,
  "One fw generate runs, in order: the standard protos, protoc-gen-link for the device and for the host, nanopb and protoc-gen-firmware; then come fw build, fw flash and fw watch.",
  zone(10, 40, a.end, 160, "fw generate: nothing is written until every step has worked") +
    a.body +
    line(100, 186, 100, 270, "gen/ replaced", { labelX: 170, labelY: 232 }) +
    b.body.replace("", "") +
    text(20, 350, "fw build stops when gen/ is not current.", "note", "start"),
);
