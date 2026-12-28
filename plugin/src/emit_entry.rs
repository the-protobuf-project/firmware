//! The two entries: main.cpp for a computer and app_main.cpp for the ESP32-S3.
//! Order in both: wire, boot (outputs at their safe levels), open the link,
//! bind, start, run. If the link cannot be opened the outputs stay safe.

use crate::emit_model::Proj;

/// The text that both entries share: the statics.
const START: &str = "  static @NS@::Store store;  // the memory of the link\n  static tpp::fw::Runner runner;\n  static App app;\n";

/// Returns NAME.main.cpp.
pub fn main_cpp(p: &Proj, head: &str) -> String {
    let body = format!(
        "{head}\n\n// The entry of the build for a computer: the device program of {name} on a serial line.\n// It runs the owner's App on the simulated chip over a tty or the slave side of a pseudo-terminal that the caller names, with the real clock.\n// It never opens a board's port by itself: the path is an argument.\n\n#include <cstdio>\n\n#include \"app.hpp\"\n#include \"link/drivers/serial/serial.hpp\"\n#include \"link/platforms/os/os.h\"\n\n/// Wires and boots the device, opens the line named by argv[1], starts and runs until the program is killed. 2 for a wrong call; 1 for a failure.\nint main(int argc, char** argv) {{\n  if (argc != 2) {{\n    std::fputs(\"usage: {name}_device SERIAL_DEVICE   (a tty, or the slave side of a pseudo-terminal)\\n\", stderr);\n    return 2;\n  }}\n{START}  const auto wired = app.wire(runner);\n  // boot() runs even when wire() failed: every part that was added goes to its safe state first. A faulty part does not stop the device: it must stay reachable to say so.\n  if (!runner.boot(tpp_os_now_ms()).ok()) std::fputs(\"{name}_device: a part is faulty at boot; going on\\n\", stderr);\n  if (!wired) {{\n    std::fputs(\"{name}_device: cannot wire; the outputs stay safe\\n\", stderr);\n    return 1;\n  }}\n  auto conn = tpp::link::serial::Connect(store, argv[1], @NS@::LinkConfig());\n  if (!conn) {{\n    std::fputs(\"{name}_device: cannot open the serial line; the outputs stay safe\\n\", stderr);\n    return 1;\n  }}\n  if (!app.bind(conn.value(), runner)) {{\n    std::fputs(\"{name}_device: cannot bind\\n\", stderr);\n    return 1;\n  }}\n  if (!runner.start(tpp_os_now_ms()).ok()) std::fputs(\"{name}_device: a part is faulty at start; going on\\n\", stderr);\n  runner.run();\n  return 0;\n}}\n",
        name = p.name
    );
    body.replace("@NS@", &p.ns)
}

/// What changes in app_main.cpp when Link runs over the chip's own USB socket. The console must be elsewhere: its text would be mixed with Link's frames.
const USB: [(&str, &str); 3] = [
    (
        "// Link's serial line is UART0, opened as \"uart0\" (GPIO 43 and 44); the console of ESP-IDF is on USB Serial/JTAG.\n",
        "// Link's serial line is the chip's own USB socket, opened as \"usb\"; the console of ESP-IDF is on UART0 (GPIO 43 and 44) or off.\n",
    ),
    (
        "#include \"link/platforms/os/os.h\"\n",
        "#include \"link/platforms/os/os.h\"\n#include \"sdkconfig.h\"\n\n#if CONFIG_ESP_CONSOLE_USB_SERIAL_JTAG || CONFIG_ESP_CONSOLE_SECONDARY_USB_SERIAL_JTAG\n#error \"Link uses the USB socket (transports: [usb]), so the console cannot: set CONFIG_ESP_CONSOLE_UART_DEFAULT=y and CONFIG_ESP_CONSOLE_SECONDARY_NONE=y in esp-idf/sdkconfig.defaults\"\n#endif\n",
    ),
    ("Connect(store, \"uart0\",", "Connect(store, \"usb\","),
];

/// Returns NAME.app_main.cpp. Link's serial line is UART0 ("uart0", GPIO 43 and 44) and the console is on USB Serial/JTAG, or the other way round with transports: [usb]; bluetooth.rs has the entry for Bluetooth.
pub fn app_main_cpp(p: &Proj, head: &str) -> String {
    let body = format!(
        "{head}\n\n// The entry of the build for the ESP32-S3 with ESP-IDF: app_main. The runner is the only task of the application.\n// Link's serial line is UART0, opened as \"uart0\" (GPIO 43 and 44); the console of ESP-IDF is on USB Serial/JTAG.\n\n#include \"app.hpp\"\n#include \"link/drivers/serial/serial.hpp\"\n#include \"link/platforms/os/os.h\"\n\n/// The entry of ESP-IDF. Returns only when something could not start; the outputs are then at their safe levels.\nextern \"C\" void app_main(void) {{\n{START}  const auto wired = app.wire(runner);\n  (void)runner.boot(tpp_os_now_ms());  // boot() runs even when wire() failed: every part that was added goes to its safe state; a faulty part does not stop the device\n  if (!wired) return;  // the outputs are at their safe levels\n  auto conn = tpp::link::serial::Connect(store, \"uart0\", @NS@::LinkConfig());\n  if (!conn) return;\n  if (!app.bind(conn.value(), runner)) return;\n  (void)runner.start(tpp_os_now_ms());  // same: a faulty part is not fatal\n  runner.run();\n}}\n"
    );
    let body = if let Some(name) = &p.bluetooth {
        crate::bluetooth::entry(body, p, name)
    } else if p.usb {
        USB.iter().fold(body, |b, (from, to)| b.replace(from, to))
    } else {
        body
    };
    body.replace("@NS@", &p.ns)
}
