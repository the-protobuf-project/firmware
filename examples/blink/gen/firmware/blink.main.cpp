// WRITTEN BY HAND for protoc-gen-firmware, which will write this file (it does not yet): the entry of the build for a computer: the device program of Blink on a serial line.
// It runs the owner's App on the simulated chip (tpp::firmware_hw_sim) over a tty or the slave side of a pseudo-terminal that the caller names, with the real clock.
// It never opens a board's port by itself: the path is an argument. The tests do not use it: they put the same App on Link's memory wire (test/).

#include <cstdio>

#include "app.hpp"
#include "link/drivers/serial/serial.hpp"
#include "link/platforms/os/os.h"

/// Opens the line named by argv[1], starts the device and runs it until the program is killed. 0 only if the runner ends; 2 for a wrong call; 1 for a failure.
int main(int argc, char** argv) {
  if (argc != 2) {
    std::fputs("usage: blink_device SERIAL_DEVICE   (a tty, or the slave side of a pseudo-terminal)\n", stderr);
    return 2;
  }
  static blink::v1::Store store;  // the memory of the link
  static tpp::fw::Runner runner;
  static App app;
  auto conn = tpp::link::serial::Connect(store, argv[1], blink::v1::LinkConfig());
  if (!conn) {
    std::fputs("blink_device: cannot open the serial line\n", stderr);
    return 1;
  }
  if (!app.bind(conn.value(), runner) || !runner.start(tpp_os_now_ms()).ok()) {
    std::fputs("blink_device: cannot start\n", stderr);
    return 1;
  }
  runner.run();
  return 0;
}
