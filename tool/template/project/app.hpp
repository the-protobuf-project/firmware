// app.hpp: what the device does. This is your code; everything around it is generated. It names no framework and no pin.
#include "@NAME@.app.hpp"

/// The application: one function for each method of the service in proto/@NAME@/v1/@NAME@.proto.
struct App : @NAME@::v1::@BASE@App<App> {
  /// Answers GetLed: says whether the LED is on.
  tpp::link::Rpc GetLed(const @NAME@::v1::GetLedRequest&, @NAME@::v1::Led& led) {
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }

  /// Answers SwitchLed: switches the LED as asked, then says whether it is on.
  tpp::link::Rpc SwitchLed(const @NAME@::v1::SwitchLedRequest& request, @NAME@::v1::Led& led) {
    parts.led.set(request.on);
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }

  // Also there when you need them: started(), link_up() and link_lost(); runner() for alarms; a message Remembered in the proto for values that come back after a power cut;
  // and use_bluetooth(true or false) when config/bluetooth.ini says enabled = switchable.
};
