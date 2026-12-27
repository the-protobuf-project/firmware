// device_link.hpp: the Link side of the gateway: one device, over a serial line or UDP. It names no nanopb and no gRPC type, because both make a class
// blink::v1::Led from blink.proto and the two must not meet in one source file.
#pragma once
#include <memory>
#include <string>

/// What a call to the device ended with. code is a Link status; Link's numbers have gRPC's names (gateway.cpp maps them).
struct DeviceAnswer {
  unsigned code = 14;  ///< 0 is Ok; 14, Unavailable, when no session is open.
  bool on = false;     ///< The LED, when code is 0.
};

/// The device behind the gateway. A thread of its own keeps the link alive and shakes hands again after a loss; the calls may come from any thread.
class DeviceLink {
 public:
  DeviceLink();
  ~DeviceLink();
  DeviceLink(const DeviceLink&) = delete;
  DeviceLink& operator=(const DeviceLink&) = delete;
  /// Opens target: "serial:/dev/NAME" or "udp:LOCAL_PORT:DEVICE_IP:DEVICE_PORT". Empty, or one sentence that says why not.
  std::string Open(const std::string& target);
  /// Calls GetLed on the device and waits for the answer.
  DeviceAnswer GetLed();
  /// Calls SwitchLed on the device and waits for the answer.
  DeviceAnswer SwitchLed(bool on);

 private:
  struct Impl;
  std::unique_ptr<Impl> impl_;
};
