// From boot to a switched LED in Blink: six steps, in order.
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

const items: Item[] = [
  ["boot", "outputs safe", INK],
  ["link", "opens on UART0", MESSAGING],
  ["handshake", "up to 8 s", MESSAGING],
  ["blink_ctl on", "3 s deadline", MESSAGING],
  ["LED", "on, set by the app", INK],
  ["answer", "led on", MESSAGING],
];
const r = row(60, items, 20, [], true);
export default svg(
  r.end + 20,
  150,
  "From boot to a switched LED: the device sets its outputs safe, the link opens and the handshake runs; then blink_ctl on switches the LED and the device answers.",
  r.body,
);
