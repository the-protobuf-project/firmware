// One task. It sleeps until something happens.
import { box, INK, line, save, svg, text, zone } from "./kit/diagram.ts";

/** An arrow through corners; the kit's line() only joins aligned points or S-curves. */
const route = (pts: Array<[number, number]>, dash = false): string =>
  `<path class="ln${dash ? " dash" : ""}" d="M${pts.map((p) => p.join(" ")).join("L")}" marker-end="url(#a)"/>`;

const out = svg(
  1336,
  430,
  "One task. It sleeps until something happens: an interrupt or another task posts to a queue, a transport gets bytes, and either wakes the runner task, which runs what is due and goes back to sleep.",
  // what wakes the task
  box(20, 90, 210, INK, "interrupt", "a pin changed") +
    box(20, 180, 210, INK, "another task", "a library, a radio stack") +
    box(20, 290, 210, INK, "transport", "bytes arrived") +
    box(290, 135, 175, INK, "hand-over queue") +
    line(230, 118, 290, 163, "post", { labelX: 258, labelY: 108 }) +
    line(230, 208, 290, 163, "post", { labelX: 258, labelY: 232 }) +
    line(465, 163, 520, 163, "wake", { labelY: 155 }) +
    line(230, 318, 520, 318, "wake") +
    // the runner task
    zone(520, 110, 796, 265, "runner task") +
    box(552, 245, 232, INK, "wait", "sleeps until the next alarm") +
    box(854, 245, 196, INK, "run_due", "records, alarms, pump") +
    box(1110, 200, 190, INK, "handlers in app/", "your code") +
    box(1110, 290, 190, INK, "Link pump") +
    line(784, 273, 854, 273) +
    line(1050, 273, 1110, 228) +
    line(1050, 273, 1110, 318) +
    route([[954, 301], [954, 345], [668, 345], [668, 301]], true) +
    text(811, 362, "when to come back", "label") +
    // the alarm
    box(600, 20, 200, INK, "alarm", "set by the application") +
    line(700, 76, 700, 245, "due", { labelX: 718, labelY: 170 }) +
    text(918, 405, "Nothing due: nothing runs.", "note"),
);
save(import.meta.dirname + "/running.svg", out);
