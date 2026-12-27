/* small_app.c: another owner's file, for small_test.cpp: SetDim and button_released are left out, and a press sets the dimmer to what the sensor said last. */
#include "small_app.h"

#include "gadget.app.h"

small_seen small = {0, false, 0};

/* Sets the dimmer from the event: 1 per mille for each millivolt, so a high voltage asks for too much. */
static void button_pressed(gadget_app *app) {
  small.presses++;
  small.down = tpp_fw_button_is_pressed(&app->parts.button);
  small.set = tpp_fw_dimmer_set(&app->parts.dimmer, tpp_fw_analog_last_mv(&app->parts.sensor));
}

/* Answers GetGadget from what is known, with no new reading. */
static int32_t get_gadget(gadget_app *app, const gadget_v1_GetGadgetRequest *request, gadget_v1_GadgetState *state) {
  (void)request;
  if (!tpp_fw_analog_is_valid(&app->parts.sensor)) return TPP_LINK_STATUS_UNAVAILABLE;
  state->sensor_mv = tpp_fw_analog_last_mv(&app->parts.sensor);
  state->dim_permille = tpp_fw_dimmer_value(&app->parts.dimmer);
  return 0;
}

const gadget_handlers gadget_app_handlers = {.get_gadget = get_gadget, .button_pressed = button_pressed};
