// app.hpp: ALL the code the owner writes for Blink. It names no framework and no pin: the base class and the parts come from the generated files.
#include "blink.app.hpp"

/// The owner's application: it answers the two methods of Blink with the LED part.
struct App : blink::v1::BlinkApp<App> {
  /// Answers GetLed: says whether the LED is on.
  tpp::link::Rpc GetLed(const blink::v1::GetLedRequest&, blink::v1::Led& led) {
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }

  /// Answers SwitchLed: switches the LED as asked, then says whether it is on.
  tpp::link::Rpc SwitchLed(const blink::v1::SwitchLedRequest& request, blink::v1::Led& led) {
    parts.led.set(request.on);
    led.on = parts.led.is_on();
    return tpp::link::Rpc::Ok;
  }
};
