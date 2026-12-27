// The layers of the firmware. Calls go down only.
import { box, INK, line, SOURCE, save, svg, text, zone } from "./kit/diagram.ts";

const fw = ["hw/esp-idf", "hw/arduino", "hw/pico", "hw/sim", "hw/zephyr"];
const later = box(832, 622, 130, INK, "hw/zephyr", "later").replace('class="node ink"', 'class="node ink dash"');

const out = svg(
  1000,
  720,
  "The layers of the firmware. Calls go down only: app/ calls services and parts, they call tpp/hw.h, and tpp/hw.h calls one hw layer per framework.",
  // the owner's two files
  box(20, 150, 160, SOURCE, "blink.proto") +
    line(180, 178, 300, 178, "generates", { labelY: 170 }) +
    box(350, 390, 160, SOURCE, "firmware.yaml") +
    line(510, 418, 575, 418, "wiring", { labelY: 410 }) +
    // the layers, top to bottom
    box(300, 30, 625, INK, "app/", "your code") +
    box(300, 150, 300, INK, "services, runner", "generated from the proto; the one wait") +
    box(575, 390, 350, INK, "parts", "an LED, a sensor") +
    box(300, 490, 625, INK, "tpp/hw.h", "pins, buses, storage, sleep") +
    line(450, 86, 450, 150) +
    line(905, 86, 905, 390) +
    line(590, 206, 590, 390) +
    line(320, 206, 320, 490) +
    line(700, 446, 700, 490) +
    // one hw layer per framework
    zone(248, 590, 730, 104, "one per framework") +
    line(612, 546, 612, 590) +
    fw.slice(0, 4).map((n, i) => box(264 + i * 142, 622, 130, INK, n)).join("") +
    later +
    // Link, not ours
    zone(650, 112, 232, 250, "Link, not ours") +
    box(666, 150, 200, INK, "runtime-cpp", "topics, calls") +
    box(666, 220, 200, INK, "transports", "serial, UDP, Bluetooth") +
    box(666, 290, 200, INK, "os layer", "clock, signal") +
    line(600, 178, 666, 178) +
    line(600, 194, 666, 318) +
    text(20, 30, "Calls go down only.", "note", "start"),
);
save(import.meta.dirname + "/layers.svg", out);
