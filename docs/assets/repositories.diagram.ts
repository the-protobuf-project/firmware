// Which repository holds what: the firmware repository, runtime-cpp and a project.
import { box, INK, line, SOURCE, save, svg, text, zone } from "./kit/diagram.ts";

/** An arrow through corners; the kit's line() only joins aligned points or S-curves. */
const route = (pts: Array<[number, number]>, arrow = true): string =>
  `<path class="ln" d="M${pts.map((p) => p.join(" ")).join("L")}"${arrow ? ' marker-end="url(#a)"' : ""}/>`;

/** A cross over an arrow: this path does not exist. */
const cross = (x: number, y: number): string =>
  `<path class="ln" d="M${x - 9} ${y - 9}L${x + 9} ${y + 9}M${x + 9} ${y - 9}L${x - 9} ${y + 9}"/>`;

const items: Array<[string, string]> = [
  ["plugin/", "protoc-gen-firmware"],
  ["tool/", "the command fw"],
  ["compat.yaml", "the pair file"],
  ["proto/", "the standard protos"],
  ["template/", "what fw new copies"],
  ["examples/", "whole projects"],
  ["vectors/", "shared test vectors"],
  ["docs/", "design text"],
];
const inRuntime: Array<[string, string]> = [
  ["tpp/hw.h", "the hardware functions"],
  ["library", "runner, parts, settings"],
  ["hw/", "hw implementations"],
  ["boards/", "pins and flash map"],
];
const mine: Array<[string, string]> = [
  ["firmware.yaml", "wiring and the build"],
  ["link.yaml", "the Link rules"],
  ["proto/", "your messages"],
  ["app/", "your code"],
];

const out = svg(
  1120,
  612,
  "Which repository holds what. The firmware repository holds docs, the standard protos, the plugin protoc-gen-firmware, the tool fw, the template, examples, vectors and compat.yaml. The firmware tool and plugin write gen/ in your project. Your project compiles runtime-cpp at the commit of compat.yaml. runtime-cpp holds link and firmware: firmware uses link, and link never includes firmware.",
  text(20, 24, "Three places. Folders, not files.", "note", "start") +
    // the firmware repository
    zone(20, 70, 250, 496, "firmware repository") +
    items.map(([n, s], i) => box(36, 110 + 56 * i, 218, INK, n, s, 48)).join("") +
    // runtime-cpp
    zone(330, 70, 330, 496, "runtime-cpp") +
    box(346, 110, 298, INK, "link", "Link's runtime, not ours") +
    zone(346, 290, 298, 268, "firmware") +
    inRuntime.map(([n, s], i) => box(362, 330 + 56 * i, 266, INK, n, s, 48)).join("") +
    line(380, 290, 380, 166, "uses", { labelX: 358, labelY: 232 }) +
    line(620, 166, 620, 290, "", { dash: true }) +
    cross(620, 228) +
    text(500, 232, "link never includes firmware", "label") +
    // your project
    zone(840, 70, 250, 496, "your project") +
    mine.map(([n, s], i) => box(856, 110 + 64 * i, 218, SOURCE, n, s)).join("") +
    box(856, 396, 218, INK, "gen/", "made by fw, never edited") +
    box(856, 460, 218, INK, "build/", "one folder per build") +
    // fw and the plugin write gen/
    route([[254, 134], [300, 134], [300, 44], [1104, 44], [1104, 424], [1074, 424]]) +
    route([[254, 190], [300, 190], [300, 134]], false) +
    text(700, 36, "fw and the plugin write gen/", "label") +
    // the project compiles runtime-cpp
    line(840, 330, 660, 330) +
    text(750, 280, "compiles runtime-cpp", "label") +
    text(750, 294, "at the commit in", "label") +
    text(750, 308, "compat.yaml", "label") +
    text(20, 596, "No file of the firmware repository is compiled into a device.", "note", "start"),
);
save(import.meta.dirname + "/repositories.svg", out);
