// The standard device service: two rows, and the groups of commands inside the first.
import { box, boxWidth, type Hue, INK, line, MESSAGING, SOURCE, step, svg, text, zone } from "./kit/diagram.ts";

const groups: Array<[string, string]> = [
  ["info", "describe, supported"],
  ["pins", "pin_setup to pwm_write"],
  ["settings", "setting_list to settings_reset"],
  ["control", "health, log, restart"],
  ["batch", "up to four steps"],
];
export default svg(
  840,
  540,
  "The standard device service has two rows: ExecuteCommand, a call whose command is one of five groups, and PublishEvent, a topic from the device to the host that carries events.",
  box(20, 180, 260, MESSAGING, "ExecuteCommand", "id 32, call") +
    groups.map(([n, o], i) => line(280, 208, 398, 58 + i * 76) + box(400, 30 + i * 76, 330, INK, n, o)).join("") +
    box(20, 440, 260, MESSAGING, "PublishEvent", "id 33, topic, device to host") +
    line(280, 468, 398, 468) +
    box(400, 440, 400, INK, "events", "pin_changed, log_line, started, fault, setting_changed") +
    text(20, 525, "Two rows in every product, for ever. The service grows only by members of its oneofs.", "note", "start"),
);
