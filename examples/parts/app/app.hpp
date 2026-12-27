// app.hpp: ALL the code the owner writes for the gadget. It names no framework and no pin: the base class and the parts come from the generated files.
#include <cstdint>
#include <limits>

#include "gadget.app.hpp"

/// The owner's application: it counts the button, reads the sensor and sets the dimmer.
struct App : gadget::v1::GadgetApp<App> {
  std::int32_t presses = 0;   ///< How many times the button went down.
  std::int32_t releases = 0;  ///< How many times it came up.

  /// Adds one. A count stops at the largest int32.
  static void count(std::int32_t& n) { if (n < std::numeric_limits<std::int32_t>::max()) ++n; }
  /// The runner tells us that the button was pressed (debounced).
  void button_pressed() { count(presses); }
  /// The runner tells us that the button was released.
  void button_released() { count(releases); }

  /// Answers GetGadgetState: the counts, the voltage now and the dimmer.
  tpp::link::Rpc GetGadgetState(const gadget::v1::GetGadgetStateRequest&, gadget::v1::GadgetState& g) {
    std::uint32_t mv = 0;
    if (parts.sensor.read(mv) != 0) return tpp::link::Rpc::Unavailable;
    g.presses = presses;
    g.releases = releases;
    g.sensor_mv = static_cast<std::int32_t>(mv);
    g.dim_permille = static_cast<std::int32_t>(parts.dimmer.value());
    return tpp::link::Rpc::Ok;
  }

  /// Answers AdjustDimmer: sets the dimmer, then says the state.
  tpp::link::Rpc AdjustDimmer(const gadget::v1::AdjustDimmerRequest& request, gadget::v1::GadgetState& g) {
    if (request.dim_permille < 0 || parts.dimmer.set(static_cast<std::uint32_t>(request.dim_permille)) != 0) return tpp::link::Rpc::InvalidArgument;
    g.presses = presses;
    g.releases = releases;
    g.dim_permille = static_cast<std::int32_t>(parts.dimmer.value());
    return tpp::link::Rpc::Ok;
  }
};
