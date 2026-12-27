/* small_app.c: another owner's file, for small_test.cpp: SwitchLed is left out, GetLed can fail, and the three optional functions are there. */
#include "small_app.h"

#include "blink.app.h"

small_seen small = {0, 0, 0, 0, 0};

/* Counts the alarm that started() set. */
static void on_alarm(void *user, uint64_t now_ms) {
  (void)now_ms;
  ((small_seen *)user)->alarms++;
}

/* Answers GetLed with the status that the test chose. */
static int32_t get_led(blink_app *app, const blink_v1_GetLedRequest *request, blink_v1_Led *led) {
  (void)request;
  led->on = tpp_fw_led_is_on(&app->parts.led);
  return small.answer;
}

/* Sets an alarm every 10 ms: the runner is there when the application starts. */
static void started(blink_app *app) {
  small.started++;
  (void)tpp_fw_runner_every(app->runner, 10, on_alarm, &small, NULL);
}

/* The two others only count. */
static void link_up(blink_app *app) { small.up += app->runner != NULL; }
static void link_lost(blink_app *app) { small.lost += app->runner != NULL; }

const blink_handlers blink_app_handlers = {.get_led = get_led, .started = started, .link_up = link_up, .link_lost = link_lost};
