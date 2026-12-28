// device_link.hpp: the Link side of the gateway: one light on one serial port. It names no nanopb and no gRPC type, because both make a class
// buildlight::v1::Light from buildlight.proto and the two must not meet in one source file.
#pragma once
#include <memory>
#include <string>

/// What a call to the light ended with. code is a Link status; Link's numbers have gRPC's names (gateway.cpp maps them).
struct LightAnswer {
  unsigned code = 14;  ///< 0 is Ok; 14, Unavailable, when no session is open.
  int phase = 0;       ///< What the light shows, by the numbers of the proto, when code is 0.
  std::string build;   ///< The build of the last report, when code is 0.
  bool chosen = false;  ///< The light shows a color that a person chose: the three numbers below.
  int hue = 0;         ///< Its hue in degrees.
  int saturation = 0;  ///< Its saturation in percent.
  int brightness = 0;  ///< Its brightness in percent.
};

/// The light behind the gateway. A thread of its own keeps the link open, opens the port again when the board was unplugged and is back, and asks the board every two
/// seconds whether it is there. The calls may come from any thread. It says on stderr when the light comes and goes.
class DeviceLink {
 public:
  /// Takes the port by its path, such as /dev/NAME. The port need not be there yet.
  explicit DeviceLink(const std::string& path);
  /// Says goodbye to the board, which then stops showing the last report, and closes the port.
  ~DeviceLink();
  DeviceLink(const DeviceLink&) = delete;
  DeviceLink& operator=(const DeviceLink&) = delete;
  /// Calls GetLight on the device and waits for the answer.
  LightAnswer GetLight();
  /// Calls ReportBuild on the device and waits for the answer. build has at most 32 bytes.
  LightAnswer ReportBuild(int phase, const std::string& build);
  /// Calls ShowColor on the device and waits for the answer. hue is 0 to 359, the others are 0 to 100.
  LightAnswer ShowColor(int hue, int saturation, int brightness);

 private:
  struct Impl;
  std::unique_ptr<Impl> impl_;
};
