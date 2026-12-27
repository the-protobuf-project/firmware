/* app.c: ALL the code the owner writes for the dial, in C: the lamp shines as the settings say. */
#include "dial.app.h"

/* Sets the lamp from the settings. */
static void shine(dial_app *app) {
  const dial_settings *s = &app->settings;
  int64_t ratio = tpp_fw_number_setting_get(&s->brightness) + tpp_fw_number_setting_get(&s->trim);
  if (tpp_fw_flag_setting_get(&s->night)) ratio /= 10;
  if (tpp_fw_number_setting_get(&s->mode) != dial_v1_Settings_Mode_MODE_STEADY) ratio = 0;
  if (ratio < 0) ratio = 0;
  if (ratio > TPP_FW_DIMMER_FULL) ratio = TPP_FW_DIMMER_FULL;
  (void)tpp_fw_dimmer_set(&app->parts.lamp, (uint32_t)ratio);
}

/* Answers GetLamp. */
static int32_t get_lamp(dial_app *app, const dial_v1_GetLampRequest *request, dial_v1_Lamp *lamp) {
  (void)request;
  lamp->ratio_permille = (int32_t)tpp_fw_dimmer_value(&app->parts.lamp);
  return 0;
}

/* The lamp takes the values that are kept when the device runs, and each new one. */
const dial_handlers dial_app_handlers = {.get_lamp = get_lamp, .started = shine, .settings_changed = shine};
