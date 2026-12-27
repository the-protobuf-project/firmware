// The firmware hero: two files and a proto become one image for the ESP32-S3, and Link over a USB cable joins it to blink_ctl.
import { box, INK, line, MESSAGING, SOURCE, svg, text, zone } from "./kit/diagram.ts";

export default svg(
  1000,
  450,
  "blink.proto and firmware.yaml go through the generators into generated code; with your app and the device library it becomes one image for the ESP32-S3, and Link over a USB cable joins it to blink_ctl on the computer.",
  box(20, 40, 200, SOURCE, "blink.proto", "the service") +
    box(20, 120, 200, SOURCE, "firmware.yaml", "the wiring") +
    line(220, 68, 268, 98) +
    line(220, 148, 268, 98) +
    box(270, 70, 230, INK, "generators", "Link, nanopb, firmware") +
    line(500, 98, 538, 98) +
    box(540, 70, 190, INK, "gen/", "generated code") +
    line(730, 98, 758, 218) +
    box(20, 190, 200, SOURCE, "app.hpp", "your application") +
    line(220, 218, 758, 218, "your app", { labelY: 210 }) +
    box(540, 270, 190, INK, "device library", "runner, parts, boards") +
    line(730, 298, 758, 218) +
    box(760, 190, 220, INK, "ESP32-S3 image", "one program") +
    zone(740, 330, 240, 100, "the computer") +
    box(760, 360, 200, MESSAGING, "blink_ctl", "switches the LED") +
    line(870, 246, 870, 360, "Link over USB", { labelX: 930, labelY: 300 }) +
    text(20, 430, "You write the yellow files; the rest is generated or comes from the library.", "note", "start"),
);
