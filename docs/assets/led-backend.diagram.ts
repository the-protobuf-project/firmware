// One call from a backend to the LED and back, through the gateway, Link and a wire.
import { box, boxWidth, type Hue, INK, line, loop, MESSAGING, SOURCE, DATA, svg, text, zone } from "./kit/diagram.ts";

const later = (s: string) => s.replace(/class="node( ink)?"/, (m) => m.slice(0, -1) + ' dash"');
export default svg(
  1120,
  385,
  "A backend in any gRPC language calls the Blink service over gRPC on blink_gateway, which makes the same call over Link, on a serial line or UDP (Bluetooth later), to the ESP32-S3 whose app.hpp switches the LED; the answer returns the same way.",
  box(20, 130, 190, INK, "your backend", "any gRPC language") +
    line(210, 158, 268, 158, "gRPC") +
    box(270, 130, 260, INK, "blink_gateway", "the same Blink on both sides") +
    zone(570, 10, 210, 272, "Link") +
    [["serial", "a USB cable", false], ["udp", "not on the chip yet", false], ["bluetooth", "later", true]]
      .map(([n, o, d], i) => line(530, 158, 588, 78 + i * 80) + (d ? later(box(590, 50 + i * 80, 170, MESSAGING, n as string, o as string)) : box(590, 50 + i * 80, 170, MESSAGING, n as string, o as string)) + line(760, 78 + i * 80, 798, 158))
      .join("") +
    box(800, 130, 140, INK, "ESP32-S3", "app.hpp") +
    line(940, 158, 978, 158) +
    box(980, 130, 110, INK, "LED") +
    loop(870, 115, 186, 150, "the answer returns the same way") +
    text(20, 372, "Runs on one computer today, over serial and UDP. Development only: the gateway has no TLS and no sign-in yet.", "note", "start"),
);
