//! app_main.cpp of a project with the folder config/. The text is the same for
//! every value of the ini files: the build gives them as TPP_FW_... definitions
//! in the header firmware_build.h, so an edit of an ini file needs a new build and no new generation.

use crate::emit_model::Proj;

/// The entry. @HEAD@ is the comment at the top, @NS@ the namespace, @PROJECT@ the name, @REACH@ the third argument of bind.
const ENTRY: &str = r#"@HEAD@

// The entry of the build for the ESP32-S3 with ESP-IDF: app_main. The runner is the only task of the application.
// Link runs over the wire, over Bluetooth, or over the one that the device keeps in its flash. The ini files in config/ decide, and the build hands them over:
//   TPP_FW_HAS_WIRE, TPP_FW_HAS_BLUETOOTH  1 or 0: which of the two are in the program
//   TPP_FW_START_BLUETOOTH                 1 or 0: with both, which one a device uses that nobody told otherwise
//   TPP_FW_PORT, TPP_FW_NAME               the port of the wire; the name that phones see
// config/encryption.ini says who can use the service over Bluetooth. enabled = yes: a phone without the key of this device can connect, and Link then opens no session.
// enabled = no: nothing is encrypted and nobody is asked who they are, so any phone in range can use it. Bluetooth's own pairing is not used in either case.

#include <cstdio>

#include "firmware_build.h"  // the definitions below, from config/; it is before the app, which can use them too
#include "app.hpp"
#include "link/platforms/os/os.h"
#if TPP_FW_HAS_WIRE
#include "link/drivers/serial/serial.hpp"
#endif
#if TPP_FW_HAS_BLUETOOTH
#include "link/drivers/bluetooth/bluetooth.hpp"
#include "tpp/hw_radio.h"
#endif
#if !TPP_FW_HAS_WIRE && !TPP_FW_HAS_BLUETOOTH
#error "Link needs the wire or Bluetooth: build with pio run or fw build, which read config/"
#endif

/// The entry of ESP-IDF. Returns only when something could not start; the outputs are then at their safe levels.
extern "C" void app_main(void) {
#if TPP_FW_HAS_BLUETOOTH
  static tpp::link::bluetooth::Memory<> memory;  // the queue of the radio: before the store, which ends first
#endif
  static @NS@::Store store;  // the memory of the link
  static tpp::fw::Runner runner;
  static App app;
  const auto wired = app.wire(runner);
  (void)runner.boot(tpp_os_now_ms());  // boot() runs even when wire() failed: every part that was added goes to its safe state; a faulty part does not stop the device
  if (!wired) return;  // the outputs are at their safe levels
#if TPP_FW_HAS_WIRE
  const auto wire = [] { return tpp::link::serial::Connect(store, TPP_FW_PORT, @NS@::LinkConfig()); };
#endif
#if TPP_FW_HAS_BLUETOOTH
  const auto radio = [] {
    tpp_hw_radio_starts();  // from here on the radio feeds the random numbers, and the ADC, which fed them since boot(), must be off
    int stack_error = 0;
    auto made = tpp::link::bluetooth::Connect(store, memory, TPP_FW_NAME, @NS@::LinkConfig(), {.os_error = &stack_error});
    if (!made) {
      std::printf("@PROJECT@: Bluetooth did not start: code %d of Link, %d of the stack\n", static_cast<int>(made.status().value()), stack_error);
      tpp_hw_radio_failed();  // the ADC feeds them again
    }
    return made;
  };
#endif
#if TPP_FW_HAS_WIRE && TPP_FW_HAS_BLUETOOTH
  static tpp::fw::TransportChoice choice(TPP_FW_START_BLUETOOTH ? tpp::fw::Transport::Bluetooth : tpp::fw::Transport::Wire);
  auto conn = choice.open(runner.life() == tpp::fw::Life::Safe, wire, radio);  // exactly one of the two is open; one that cannot start gives way to the other
#elif TPP_FW_HAS_BLUETOOTH
  auto conn = radio();
#else
  auto conn = wire();
#endif
  if (!conn) return;
  if (!app.bind(conn.value(), runner@REACH@)) return;
  (void)runner.start(tpp_os_now_ms());  // same: a faulty part is not fatal
  runner.run();
}
"#;

/// The reach of the standard service: over the radio a host may only read.
const REACH: &str =
    ", !TPP_FW_HAS_WIRE || tpp::fw::OnBluetooth() ? tpp::fw::Reach::Radio : tpp::fw::Reach::Cable";

/// Returns NAME.app_main.cpp.
pub fn app_main_cpp(p: &Proj, head: &str) -> String {
    ENTRY
        .replace("@HEAD@", head)
        .replace("@REACH@", if p.device { REACH } else { "" })
        .replace("@PROJECT@", &p.name)
        .replace("@NS@", &p.ns)
}
