// main.cpp: the entry for the ESP32-S3: ESP-IDF's slots, bootloader and store for the update core, one link, and the light. The runner is the only task of the application.
#include <cstdio>

#include "esp_ota_ops.h"
#include "esp_system.h"
#include "nvs_flash.h"
#include "ota_crypto.h"
#include "tpp_updates_esp.h"
#include "unit.hpp"

#include "link/platforms/os/os.h"
#ifdef CONFIG_BT_NIMBLE_ENABLED
#include "link/drivers/bluetooth/bluetooth.hpp"
#include "tpp/hw_radio.h"
#else
#include "link/drivers/serial/serial.hpp"
#endif

namespace {

/// The tables of the update core. Null when the board has no second slot or no store: the light then runs without updates.
const ota::Platform* OpenPlatform() {
  static tpp_updates_esp esp;
  static tpp_updates_boot_ops boot;
  static tpp_updates_slot_ops slot;
  static tpp_updates_store_ops store;
  static tpp_updates_crypto_ops crypto;
  static tpp_updates_clock_ops clock;
  static const ota::Platform kPlatform{&boot, &slot, &store, &crypto, &clock};
  // A store that cannot be read is not erased here: it holds what the device knows about its updates, and the settings of other programs.
  if (nvs_flash_init() != ESP_OK || tpp_updates_esp_open(&esp, "ota") != TPP_UPDATES_OK) return nullptr;
  if (ota_crypto_open(&crypto, &ota_trusted_keys) != TPP_UPDATES_OK) return nullptr;
  tpp_updates_esp_boot(&esp, &boot);
  tpp_updates_esp_slot(&esp, &slot);
  tpp_updates_esp_store(&esp, &store);
  tpp_updates_esp_clock(&clock);
  return &kPlatform;
}

/// True while this program is on trial. A program on trial that cannot take a call can never be confirmed.
bool OnTrial() {
  esp_ota_img_states_t state = ESP_OTA_IMG_UNDEFINED;
  return esp_ota_get_state_partition(esp_ota_get_running_partition(), &state) == ESP_OK && state == ESP_OTA_IMG_PENDING_VERIFY;
}

/// Something could not start: a program on trial restarts, and the bootloader brings the old one back. Another one stays, with its outputs at their safe levels.
void GiveUp(const char* what) {
  std::printf("otalight: %s did not start\n", what);
  if (OnTrial()) esp_restart();
}

/// Opens the one link of this build.
auto OpenLink(otalight::LinkStore& store) {
#ifdef CONFIG_BT_NIMBLE_ENABLED
  static tpp::link::bluetooth::Memory<> memory;
  tpp_hw_radio_starts();  // from here on the radio feeds the random numbers
  auto made = tpp::link::bluetooth::Connect(store, memory, "OTA light", otalight::LinkConfig());
  if (!made) tpp_hw_radio_failed();
  return made;
#else
  return tpp::link::serial::Connect(store, "usb", otalight::LinkConfig());
#endif
}

}  // namespace

/// The entry of ESP-IDF. Returns only when something could not start.
extern "C" void app_main(void) {
  static otalight::LinkStore store;
  static otalight::Unit unit;
  const ota::Platform* platform = OpenPlatform();
  const bool wired = unit.Boot(platform, tpp_os_now_ms());
  std::printf("otalight: version %s, updates: code %d\n", unit.app.program->version, static_cast<int>(unit.code));
  if (!wired) return GiveUp("the wiring");
  if (unit.code != TPP_UPDATES_OK && OnTrial()) return GiveUp("the update core");
  auto conn = OpenLink(store);
  if (!conn) return GiveUp("the link");
  if (!unit.Start(conn.value(), tpp_os_now_ms())) return GiveUp("the service");
  unit.runner.run();
}
