// rig.hpp: the product device and one tool on one memory wire, a clock that a test moves, and the printing of what each side was told.
#ifndef TPP_PREFIX_TEST_RIG_HPP_
#define TPP_PREFIX_TEST_RIG_HPP_

#include <string>
#include <utility>

#include "check.hpp"
#include "iface.hpp"

namespace prefix {

/// The name of an event of the link.
inline const char* Name(tpp::link::Ev e) {
  using tpp::link::Ev;
  switch (e) {
    case Ev::Open: return "Open";
    case Ev::Lost: return "Lost";
    case Ev::CanSend: return "CanSend";
    case Ev::NamesDiffer: return "NamesDiffer";
    case Ev::SchemasDiffer: return "SchemasDiffer";
    default: return "other";
  }
}

/// The name of a session state.
inline const char* Name(tpp::link::State s) {
  switch (s) {
    case tpp::link::State::Closed: return "Closed";
    case tpp::link::State::Hello: return "Hello";
    case tpp::link::State::Established: return "Established";
    default: return "Open";
  }
}

/// Prints what the link told the application of side, and the agreed facts, as numbers.
inline void ShowSide(const char* who, const Endpoint& side) {
  std::string events;
  for (const tpp::link::Event& e : side.told.events) events += std::string(events.empty() ? "" : ", ") + Name(e.code) + "(arg " + std::to_string(e.arg) + ")";
  const tpp_link_peer_info p = side.peer();
  SHOW("%-6s told: [%s]", who, events.c_str());
  SHOW("%-6s own rows %u, agreed rows %u, schemas_equal %u, session %s", who, side.table.rows, p.agreed_names, p.schemas_equal, Name(side.state()));
}

/// The device, a tool, the wire between them and the clock.
struct Rig {
  Wire wire;                       ///< The wire (last to go).
  std::unique_ptr<Device> device;  ///< The product device.
  std::unique_ptr<Tool> tool;      ///< The tool under test.
  std::uint64_t now = 1000;        ///< The clock in milliseconds.

  /// Starts the device on end a and the tool on end b; false when any of it failed.
  bool Start(std::unique_ptr<Tool> t) {
    device = MakeDevice();
    tool = std::move(t);
    return wire.status().ok() && device->start(wire.a()) && tool->start(wire.b());
  }
  /// Pumps both sides one millisecond at a time until done() or ms have passed.
  template <class F>
  bool RunUntil(const F& done, std::uint32_t ms = 3000) {
    for (std::uint32_t i = 0; i < ms && !done(); ++i, ++now) device->pump(now), tool->pump(now);
    return done();
  }
  /// Runs until the session is open on both sides, then a little more so that the events of the open are all delivered.
  bool RunOpen() {
    const bool open = RunUntil([this] { return device->state() == tpp::link::State::Open && tool->state() == tpp::link::State::Open; });
    RunUntil([] { return false; }, 100);
    return open;
  }
  /// Closes both ends before the wire goes.
  ~Rig() {
    if (tool) tool->close();
    if (device) device->close();
  }
};

}  // namespace prefix

#endif  // TPP_PREFIX_TEST_RIG_HPP_
