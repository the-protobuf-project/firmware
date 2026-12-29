/* app.c: what the device does. This is your code; everything around it is generated. It names no framework and no pin. */
#include "@NAME@.app.h"

/* Answers GetLed: says whether the LED is on. */
static int32_t get_led(@NAME@_app *app, const @NAME@_v1_GetLedRequest *request, @NAME@_v1_Led *led) {
  (void)request;
  led->on = tpp_fw_led_is_on(&app->parts.led);
  return 0;
}

/* Answers SwitchLed: switches the LED as asked, then says whether it is on. */
static int32_t switch_led(@NAME@_app *app, const @NAME@_v1_SwitchLedRequest *request, @NAME@_v1_Led *led) {
  (void)tpp_fw_led_set(&app->parts.led, request->on);
  led->on = tpp_fw_led_is_on(&app->parts.led);
  return 0;
}

/* One entry for each method; started, link_up and link_lost can be here too. tpp_fw_use_bluetooth() chooses when config/bluetooth.ini says enabled = switchable. */
const @NAME@_handlers @NAME@_app_handlers = {.get_led = get_led, .switch_led = switch_led};
