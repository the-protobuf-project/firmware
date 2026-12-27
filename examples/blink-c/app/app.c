/* app.c: ALL the code the owner writes for Blink, in C. It names no framework and no pin: the parts and the table come from the generated header. */
#include "blink.app.h"

/* Answers GetLed: says whether the LED is on. */
static int32_t get_led(blink_app *app, const blink_v1_GetLedRequest *request, blink_v1_Led *led) {
  (void)request;
  led->on = tpp_fw_led_is_on(&app->parts.led);
  return 0;
}

/* Answers SwitchLed: switches the LED as asked, then says whether it is on. */
static int32_t switch_led(blink_app *app, const blink_v1_SwitchLedRequest *request, blink_v1_Led *led) {
  (void)tpp_fw_led_set(&app->parts.led, request->on);
  led->on = tpp_fw_led_is_on(&app->parts.led);
  return 0;
}

const blink_handlers blink_app_handlers = {.get_led = get_led, .switch_led = switch_led};
