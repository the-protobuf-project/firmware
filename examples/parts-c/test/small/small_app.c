/* small_app.c: another owner's file, for small_test.cpp: AdjustDimmer and button_released are left out, and a press sets the dimmer to what the sensor said last. */
#include "small_app.h"

#include "gadget.app.h"

small_seen small;

/* Looks at what the gadget remembers. */
static void started(gadget_app *app) {
  gadget_v1_GadgetState state = gadget_v1_GadgetState_init_zero;
  small.kept = -1;
  (void)gadget_remembered_presses_get(app, &small.kept);
  (void)gadget_remembered_label_get(app, small.label);
  small.mv = gadget_remembered_state_get(app, &state) ? state.sensor_mv : -1;
}

/* Sets the dimmer from the event: 1 per mille for each millivolt, so a high voltage asks for too much. */
static void button_pressed(gadget_app *app) {
  small.presses++;
  small.down = tpp_fw_button_is_pressed(&app->parts.button);
  const int32_t presses = (int32_t)small.presses;
  (void)gadget_remembered_presses_keep(app, &presses);
  (void)gadget_remembered_label_keep(app, "somebody");
  small.set = tpp_fw_dimmer_set(&app->parts.dimmer, tpp_fw_analog_last_mv(&app->parts.sensor));
}

/* Answers GetGadgetState from what is known, with no new reading. */
static int32_t get_gadget_state(gadget_app *app, const gadget_v1_GetGadgetStateRequest *request, gadget_v1_GadgetState *state) {
  (void)request;
  if (!tpp_fw_analog_is_valid(&app->parts.sensor)) return TPP_LINK_STATUS_UNAVAILABLE;
  state->sensor_mv = (int32_t)tpp_fw_analog_last_mv(&app->parts.sensor);
  state->dim_permille = (int32_t)tpp_fw_dimmer_value(&app->parts.dimmer);
  (void)gadget_remembered_state_keep(app, state);
  return 0;
}

const gadget_handlers gadget_app_handlers = {.get_gadget_state = get_gadget_state, .started = started, .button_pressed = button_pressed};
