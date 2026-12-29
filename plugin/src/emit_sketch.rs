//! The entry for Arduino: the sketch NAME.ino, with setup() and loop().
//!
//! Arduino changes a sketch before the compiler sees it: it puts Arduino.h in
//! front and writes a declaration of each function above the first one. It takes
//! a function for a static one when the word stands in the line of its name, so
//! setup() and loop() have a line of their own, and there is no other function.

use crate::emit_model::Proj;

/// The stack of the core's loop task when the build does not name one, in bytes (the core's own default).
pub const LOOP_STACK: u32 = 8192;

/// The sketch. @NAME@ is the project, @NS@ the namespace of the messages, @DEVICE@ the line of the standard service.
const SKETCH: &str = r#"
// The entry of the build for the ESP32-S3 with Arduino: setup() starts the device, loop() runs it. The runner is the only task of the application; it runs in the core's loop task.
// Link's serial line is UART0, opened as "uart0": the application must not use that UART.
// loop() does not return while the device runs, it waits in the runner. So never call enableLoopWDT(): the runner has a watchdog of its own.

// Arduino finds a library by a header at its top. fw writes these, and they are empty; the headers that the code uses follow.
#include <nanopb.h>
#include <tpp_link.h>
#include <tpp_firmware.h>
@DEVICE@#include <@NAME@_messages.h>

#include "app.hpp"
#include "link/drivers/serial/serial.hpp"
#include "link/platforms/os/os.h"

#ifndef TPP_FW_LOOP_STACK
#define TPP_FW_LOOP_STACK @STACK@  ///< The stack of the loop task in bytes; fw build sets it in build_opt.h.
#endif
SET_LOOP_TASK_STACK_SIZE(TPP_FW_LOOP_STACK)

/// The runner, once the device has started; null before, and when something could not start.
static tpp::fw::Runner* tpp_fw_running = nullptr;

/// Arduino calls it once. It returns early when something could not start; the outputs are then at their safe levels.
void setup() {
  static @NS@::Store store;  // the memory of the link
  static tpp::fw::Runner runner;
  static App app;
  const auto wired = app.wire(runner);
  (void)runner.boot(tpp_os_now_ms());  // boot() runs even when wire() failed: every part that was added goes to its safe state; a faulty part does not stop the device
  if (!wired) return;  // the outputs are at their safe levels
  auto conn = tpp::link::serial::Connect(store, "uart0", @NS@::LinkConfig());
  if (!conn) return;
  if (!app.bind(conn.value(), runner)) return;
  (void)runner.start(tpp_os_now_ms());  // same: a faulty part is not fatal
  tpp_fw_running = &runner;
}

/// Arduino calls it again whenever it returns, which it does only when nothing runs.
void loop() {
  if (tpp_fw_running != nullptr) tpp_fw_running->run();
  tpp_fw_running = nullptr;
  delay(1000);  // a loop() that returns at once would starve the idle task, whose watchdog restarts the chip
}
"#;

/// What changes in the sketch when Link runs over the chip's own USB socket.
const USB: [(&str, &str); 2] = [
    (
        "// Link's serial line is UART0, opened as \"uart0\": the application must not use that UART.\n",
        "// Link's serial line is the chip's own USB socket, opened as \"usb\": the application must not call Serial.begin(), because Serial is that socket.\n",
    ),
    ("Connect(store, \"uart0\",", "Connect(store, \"usb\","),
];

/// Returns NAME.ino.
pub fn sketch(p: &Proj, head: &str) -> String {
    let device = if p.device {
        "#include <tpp_device.h>\n"
    } else {
        ""
    };
    let body = if p.usb {
        USB.iter()
            .fold(SKETCH.to_owned(), |b, (from, to)| b.replace(from, to))
    } else {
        SKETCH.to_owned()
    };
    let body = body
        .replace("@DEVICE@", device)
        .replace("@STACK@", &LOOP_STACK.to_string())
        .replace("@NAME@", &p.name)
        .replace("@NS@", &p.ns);
    format!("{head}\n{body}")
}
