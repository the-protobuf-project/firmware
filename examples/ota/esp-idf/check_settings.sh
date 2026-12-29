#!/bin/sh
# Refuses settings of ESP-IDF that burn an eFuse, now or at the first start: that cannot be undone. Also refuses a build without the return to the old program, and a partition
# table without two places for it. Usage: check_settings.sh SDKCONFIG PARTITIONS.CSV. Exit code: 0 good, 1 refused.
[ -f "$1" ] && [ -f "$2" ] || { echo "FAIL: usage: check_settings.sh SDKCONFIG PARTITIONS.CSV"; exit 1; }
bad=0
for key in \
  BOOTLOADER_APP_ANTI_ROLLBACK SECURE_BOOT SECURE_BOOT_V1_ENABLED SECURE_BOOT_V2_ENABLED SECURE_SIGNED_APPS_NO_SECURE_BOOT SECURE_FLASH_ENC_ENABLED \
  SECURE_DISABLE_ROM_DL_MODE SECURE_ENABLE_SECURE_ROM_DL_MODE NVS_ENCRYPTION NVS_SEC_KEY_PROTECT_USING_HMAC NVS_SEC_KEY_PROTECT_USING_FLASH_ENC \
  ESP_WIFI_NVS_ENCRYPTION BOOTLOADER_EFUSE_SECURE_VERSION_EMULATE; do
  if grep -q "^CONFIG_$key=[^n]" "$1"; then echo "FAIL: CONFIG_$key is on: this sample never burns an eFuse"; bad=1; fi
done
grep -q "^CONFIG_BOOTLOADER_APP_ROLLBACK_ENABLE=y" "$1" || { echo "FAIL: CONFIG_BOOTLOADER_APP_ROLLBACK_ENABLE is off: a broken program would stay"; bad=1; }
grep -q "^nvs, *data, *nvs, *0x9000, *0x6000" "$2" || { echo "FAIL: nvs is not at 0x9000 with 0x6000 bytes"; bad=1; }
[ "$(grep -c "^ota_[01], *app, *ota_[01]," "$2")" = 2 ] || { echo "FAIL: the table has no two places for the program"; bad=1; }
[ $bad = 0 ] && echo "PASS: no setting burns an eFuse, and the way back to the old program is on"
exit $bad
