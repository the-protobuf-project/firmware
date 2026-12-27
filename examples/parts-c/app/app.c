/* app.c: ALL the code the owner writes for the gadget, in C. It names no framework and no pin: the parts and the table come from the generated header. */
#include "gadget.app.h"

static uint32_t presses;  /* How many times the button went down. */
static uint32_t releases; /* How many times it came up. */

/* The device starts: nothing is counted yet. */
static void started(gadget_app *app) {
  (void)app;
  presses = 0;
  releases = 0;
}

/* The button was pressed (debounced). */
static void button_pressed(gadget_app *app) {
  (void)app;
  presses++;
}

/* The button was released. */
static void button_released(gadget_app *app) {
  (void)app;
  releases++;
}

/* Answers GetGadget: the counts, the voltage now and the dimmer. */
static int32_t get_gadget(gadget_app *app, const gadget_v1_GetGadgetRequest *request, gadget_v1_GadgetState *state) {
  (void)request;
  uint32_t mv = 0;
  if (tpp_fw_analog_read(&app->parts.sensor, &mv) != 0) return TPP_LINK_STATUS_UNAVAILABLE;
  state->presses = presses;
  state->releases = releases;
  state->sensor_mv = mv;
  state->dim_permille = tpp_fw_dimmer_value(&app->parts.dimmer);
  return 0;
}

/* Answers SetDim: sets the dimmer, then says the state. */
static int32_t set_dim(gadget_app *app, const gadget_v1_SetDimRequest *request, gadget_v1_GadgetState *state) {
  if (tpp_fw_dimmer_set(&app->parts.dimmer, request->dim_permille) != 0) return TPP_LINK_STATUS_INVALID_ARGUMENT;
  state->presses = presses;
  state->releases = releases;
  state->dim_permille = tpp_fw_dimmer_value(&app->parts.dimmer);
  return 0;
}

const gadget_handlers gadget_app_handlers = {
    .get_gadget = get_gadget,
    .set_dim = set_dim,
    .started = started,
    .button_pressed = button_pressed,
    .button_released = button_released,
};
