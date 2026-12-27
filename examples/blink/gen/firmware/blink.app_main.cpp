// WRITTEN BY HAND for protoc-gen-firmware, which will write this file (it does not yet): the entry of the build for the ESP32-S3 with ESP-IDF: app_main.
// The runner is the only task of the application: it runs in the main task of ESP-IDF, which never returns. Link's serial line is the UART that the board
// lists as "uart1" (Link's Kconfig: its pins are settings of the build, the console is UART0). The memory of the link, the runner and the app are static.

#include "app.hpp"
#include "link/drivers/serial/serial.hpp"
#include "link/platforms/os/os.h"

/// The entry of ESP-IDF. Returns only when the link or the runner could not start; the main task then ends and the device stays at its safe levels.
extern "C" void app_main(void) {
  static blink::v1::Store store;  // the memory of the link
  static tpp::fw::Runner runner;
  static App app;
  auto conn = tpp::link::serial::Connect(store, "uart1", blink::v1::LinkConfig());
  if (!conn) return;
  if (!app.bind(conn.value(), runner) || !runner.start(tpp_os_now_ms()).ok()) return;
  runner.run();
}
