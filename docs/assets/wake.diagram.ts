// One wake of the parking sensor. Time runs left to right; the two branches start at decide.
import { box, INK, line, MESSAGING, save, svg, text, zone } from "./kit/diagram.ts";

/** An arrow through corners; the kit's line() only joins aligned points or S-curves. */
const route = (pts: Array<[number, number]>): string =>
  `<path class="ln" d="M${pts.map((p) => p.join(" ")).join("L")}" marker-end="url(#a)"/>`;

/** A step that happens only if the owner chooses it. */
const optional = (b: string): string => b.replace('class="node ink"', 'class="node ink dash"');

const out = svg(
  1330,
  648,
  "One wake of the parking sensor. Deep sleep ends at an alarm. Boot reads the retained block, puts kept back and runs started(). The sensor measures both levels and decides. With no change it may send a beacon, saves and sleeps. On a change or the heartbeat it turns Bluetooth on, opens a session, sends ReportBay, takes a pending setting_write, closes the session, saves and sleeps.",
  text(20, 24, "One wake. Time runs left to right.", "note", "start") +
    // the common line
    box(20, 76, 136, INK, "deep sleep") +
    line(156, 104, 192, 104) +
    box(192, 76, 120, INK, "alarm", "every 30 s") +
    line(312, 104, 348, 104) +
    zone(348, 40, 524, 108, "boot") +
    box(364, 76, 170, INK, "retained block", "read, checked") +
    line(534, 104, 562, 104) +
    box(562, 76, 110, INK, "kept", "put back") +
    line(672, 104, 700, 104) +
    box(700, 76, 156, INK, "started()", "arms the alarms") +
    line(872, 104, 908, 104) +
    box(908, 76, 130, INK, "measure", "both levels") +
    line(1038, 104, 1074, 104) +
    box(1074, 76, 130, INK, "decide", "the decider") +
    // the fork: one shared stem, then a branch to each lane
    route([[1139, 132], [1139, 196], [848, 196], [848, 232]]) +
    route([[1139, 172], [204, 172], [204, 392]]) +
    // no change
    zone(732, 232, 574, 112, "no change") +
    optional(box(748, 272, 200, INK, "beacon", 'only if "every wake"')) +
    line(948, 300, 976, 300) +
    box(976, 272, 150, INK, "save", "retained block") +
    line(1126, 300, 1154, 300) +
    box(1154, 272, 136, INK, "deep sleep") +
    text(236, 262, "Whether the beacon goes out on every wake is the owner's choice.", "note", "start") +
    text(236, 284, "Battery life of the ESP32-S3 with ESP-IDF, an estimate:", "note", "start") +
    text(236, 302, "299 days with a beacon on every wake,", "note", "start") +
    text(236, 320, "445 days with one only on a change and at the heartbeat.", "note", "start") +
    // change or heartbeat
    zone(20, 392, 1286, 184, "change or heartbeat") +
    zone(214, 436, 734, 124, "link session") +
    box(36, 476, 150, MESSAGING, "Bluetooth on") +
    line(186, 504, 230, 504) +
    box(230, 476, 160, MESSAGING, "session opens") +
    line(390, 504, 418, 504) +
    box(418, 476, 130, MESSAGING, "ReportBay") +
    line(548, 504, 576, 504) +
    box(576, 476, 160, MESSAGING, "setting_write", "pending, taken") +
    line(736, 504, 764, 504) +
    box(764, 476, 168, MESSAGING, "session closes") +
    line(948, 504, 976, 504) +
    box(976, 476, 150, INK, "save", "retained block") +
    line(1126, 504, 1154, 504) +
    box(1154, 476, 136, INK, "deep sleep") +
    text(20, 604, "One session takes about 580 ms, an estimate. Defaults: measure every 30 s, heartbeat every 900 s; both are settings.", "note", "start") +
    text(20, 624, "Deep sleep ends in Boot: the application is built again, and only kept comes back.", "note", "start"),
);
save(import.meta.dirname + "/wake.svg", out);
