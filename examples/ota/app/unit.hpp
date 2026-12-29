// unit.hpp: the whole light, put together in the one order that is safe: the outputs, the update core, the link, the services. The board's entry and the tests use the same one.
#ifndef OTALIGHT_UNIT_HPP_
#define OTALIGHT_UNIT_HPP_

#include "setup.hpp"

namespace otalight {

/// The runner, the application and the updates.
struct Unit {
  tpp::fw::Runner runner;                          ///< The loop of the device.
  App app;                                         ///< The owner's application.
  ota::Device updates;                             ///< The device side of updates.
  std::int32_t code = TPP_UPDATES_E_NOT_FOUND;     ///< What the update core said when it started.

  /// Puts the outputs at their safe levels and starts the update core over platform (null: this device has none). False when the outputs cannot be wired.
  bool Boot(const ota::Platform* platform, std::uint64_t now) {
    const bool wired = app.wire(runner).ok();
    (void)runner.boot(now);  // also when the wiring failed: what was added goes to its safe state
    if (platform != nullptr) code = updates.start(*platform, kIdentity, Works, &app);
    return wired;
  }

  /// Serves the application and the updates on conn and starts the application. False when the application cannot be served. Without an update core the light still works.
  bool Start(tpp::link::Connection conn, std::uint64_t now) {
    if (!app.bind(conn, runner).ok()) return false;
    if (code == TPP_UPDATES_OK && !updates.bind(conn, runner).ok()) code = TPP_UPDATES_E_UNSUPPORTED;
    (void)runner.start(now);  // a faulty part does not stop the device
    return true;
  }
};

/// What Link needs to know about this side.
inline tpp::link::Config LinkConfig() { return v1::LinkConfig(); }

}  // namespace otalight

#endif  // OTALIGHT_UNIT_HPP_
