/* app.c: ALL the code the owner writes for the gadget, in C. It names no framework and no pin: the parts and the table come from the generated header. */
#include "gadget.app.h"

static int32_t presses;  /* How many times the button went down. */
static int32_t releases; /* How many times it came up. */

/* Adds one. A count stops at the largest int32. */
static void count(int32_t *n) {
  if (*n < INT32_MAX) ++*n;
}

/* The device starts: nothing is counted yet. */
static void started(gadget_app *app) {
  (void)app;
  presses = 0;
  releases = 0;
}

/* The button was pressed (debounced). */
static void button_pressed(gadget_app *app) {
  (void)app;
  count(&presses);
}

/* The button was released. */
static void button_released(gadget_app *app) {
  (void)app;
  count(&releases);
}

/* Answers GetGadgetState: the counts, the voltage now and the dimmer. */
static int32_t get_gadget_state(gadget_app *app, const gadget_v1_GetGadgetStateRequest *request, gadget_v1_GadgetState *state) {
  (void)request;
  uint32_t mv = 0;
  if (tpp_fw_analog_read(&app->parts.sensor, &mv) != 0) return TPP_LINK_STATUS_UNAVAILABLE;
  state->presses = presses;
  state->releases = releases;
  state->sensor_mv = (int32_t)mv;
  state->dim_permille = (int32_t)tpp_fw_dimmer_value(&app->parts.dimmer);
  return 0;
}

/* Answers AdjustDimmer: sets the dimmer, then says the state. */
static int32_t adjust_dimmer(gadget_app *app, const gadget_v1_AdjustDimmerRequest *request, gadget_v1_GadgetState *state) {
  if (request->dim_permille < 0 || tpp_fw_dimmer_set(&app->parts.dimmer, (uint32_t)request->dim_permille) != 0) return TPP_LINK_STATUS_INVALID_ARGUMENT;
  state->presses = presses;
  state->releases = releases;
  state->dim_permille = (int32_t)tpp_fw_dimmer_value(&app->parts.dimmer);
  return 0;
}

const gadget_handlers gadget_app_handlers = {
    .get_gadget_state = get_gadget_state,
    .adjust_dimmer = adjust_dimmer,
    .started = started,
    .button_pressed = button_pressed,
    .button_released = button_released,
};
