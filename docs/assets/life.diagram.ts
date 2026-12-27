// The life of a device.
import { box, INK, line, save, svg, text } from "./kit/diagram.ts";

/** An arrow through corners; the kit's line() only joins aligned points or S-curves. */
const route = (pts: Array<[number, number]>, dash = false): string =>
  `<path class="ln${dash ? " dash" : ""}" d="M${pts.map((p) => p.join(" ")).join("L")}" marker-end="url(#a)"/>`;

const unclaimed = box(400, 260, 230, INK, "Unclaimed", "only with the claim option").replace('class="node ink"', 'class="node ink dash"');
const lbl = (x: number, y: number, v: string, a: "start" | "middle" | "end" = "middle") => text(x, y, v, "label", a);

const out = svg(
  1310,
  480,
  "The life of a device: Boot, Check, LinkWait, Running, with LinkLost and Updating below Running, Unclaimed below Check and Safe below Boot.",
  // the main line
  box(80, 120, 160, INK, "Boot") +
    box(350, 120, 160, INK, "Check") +
    box(620, 120, 160, INK, "LinkWait") +
    box(890, 120, 160, INK, "Running") +
    line(240, 148, 350, 148, "always") +
    line(510, 148, 620, 148, "ok") +
    line(780, 148, 890, 148, "link open") +
    // below
    box(80, 260, 160, INK, "Safe", "after 3 crashes") +
    unclaimed +
    box(890, 260, 160, INK, "LinkLost") +
    box(890, 400, 160, INK, "Updating", "reserved") +
    // Boot and Safe
    line(110, 176, 110, 260) +
    lbl(102, 222, "3 crashes", "end") +
    line(210, 260, 210, 176) +
    lbl(218, 214, "restart, update,", "start") +
    lbl(218, 230, "or after 1 hour", "start") +
    // Check
    route([[370, 176], [370, 288], [240, 288]]) +
    lbl(305, 280, "storage broken") +
    line(470, 176, 470, 260) +
    lbl(478, 222, "no owner", "start") +
    route([[630, 288], [700, 288], [700, 176]]) +
    lbl(665, 280, "claimed") +
    // Running and LinkLost
    line(920, 176, 920, 260) +
    lbl(912, 222, "link lost", "end") +
    line(1020, 260, 1020, 176) +
    lbl(1028, 222, "link open", "start") +
    // Running and Updating
    route([[1050, 138], [1190, 138], [1190, 438], [1050, 438]]) +
    lbl(1198, 290, "update starts", "start") +
    route([[1050, 418], [1120, 418], [1120, 158], [1050, 158]]) +
    lbl(1155, 290, "failed") +
    // back to Boot
    route([[940, 120], [940, 76], [160, 76], [160, 120]]) +
    lbl(550, 68, "restart") +
    route([[890, 428], [20, 428], [20, 148], [80, 148]]) +
    lbl(455, 420, "verified, restart"),
);
save(import.meta.dirname + "/life.svg", out);
