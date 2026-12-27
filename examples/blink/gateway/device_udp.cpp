// device_udp.cpp: the same App as blink_device, on the simulated chip, over UDP instead of a serial line. Only the Connect line differs from the generated
// entry (gen/firmware/blink.main.cpp): app/app.hpp is not touched. For the test of the gateway; the generator writes no UDP entry yet.
#include <cstdint>
#include <cstdio>
#include <cstdlib>

#include "app.hpp"
#include "link/drivers/udp/udp.hpp"
#include "link/platforms/os/os.h"

/// blink_device_udp LOCAL_PORT GATEWAY_IP:PORT: runs until it is killed.
int main(int argc, char** argv) {
  const unsigned long port = argc == 3 ? std::strtoul(argv[1], nullptr, 10) : 0;
  if (port == 0 || port > 65535) {
    std::fputs("usage: blink_device_udp LOCAL_PORT GATEWAY_IP:PORT\n", stderr);
    return 2;
  }
  static blink::v1::Store store;
  static tpp::fw::Runner runner;
  static App app;
  if (!app.wire(runner)) return 1;
  (void)runner.boot(tpp_os_now_ms());  // a faulty part does not stop the device
  auto conn = tpp::link::udp::Connect(store, argv[2], blink::v1::LinkConfig(), tpp::link::udp::Options{.bind_port = static_cast<std::uint16_t>(port)});
  if (!conn || !app.bind(conn.value(), runner)) {
    std::fputs("blink_device_udp: cannot open the link\n", stderr);
    return 1;
  }
  (void)runner.start(tpp_os_now_ms());
  runner.run();
  return 0;
}
