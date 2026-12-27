// app.hpp: ALL the code the owner writes for the gadget. It names no framework and no pin: the base class and the parts come from the generated files.
#include "gadget.app.hpp"

/// The owner's application: it counts the button, reads the sensor and sets the dimmer.
struct App : gadget::v1::GadgetApp<App> {
  std::uint32_t presses = 0;   ///< How many times the button went down.
  std::uint32_t releases = 0;  ///< How many times it came up.

  /// The runner tells us that the button was pressed (debounced).
  void button_pressed() { ++presses; }
  /// The runner tells us that the button was released.
  void button_released() { ++releases; }

  /// Answers GetGadget: the counts, the voltage now and the dimmer.
  tpp::link::Rpc GetGadget(const gadget::v1::GetGadgetRequest&, gadget::v1::GadgetState& g) {
    std::uint32_t mv = 0;
    if (parts.sensor.read(mv) != 0) return tpp::link::Rpc::Unavailable;
    g.presses = presses;
    g.releases = releases;
    g.sensor_mv = mv;
    g.dim_permille = parts.dimmer.value();
    return tpp::link::Rpc::Ok;
  }

  /// Answers SetDim: sets the dimmer, then says the state.
  tpp::link::Rpc SetDim(const gadget::v1::SetDimRequest& request, gadget::v1::GadgetState& g) {
    if (parts.dimmer.set(request.dim_permille) != 0) return tpp::link::Rpc::InvalidArgument;
    g.presses = presses;
    g.releases = releases;
    g.dim_permille = parts.dimmer.value();
    return tpp::link::Rpc::Ok;
  }
};
