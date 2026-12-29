#!/bin/sh
# The check of the board's settings (esp-idf/check_settings.sh) takes good ones and refuses each that burns an eFuse. Usage: settings_test.sh ESP-IDF-FOLDER
set -u
DIR=$(mktemp -d "${TMPDIR:-/tmp}/ota-settings.XXXXXX")
trap 'rm -rf "$DIR"' EXIT
check() { sh "$1/check_settings.sh" "$2" "$3" > "$DIR/out" 2>&1; }
fail() { echo "FAIL: $*"; cat "$DIR/out"; exit 1; }
check "$1" "$1/sdkconfig.defaults" "$1/partitions.csv" || fail "the settings of the sample were refused"
for bad in BOOTLOADER_APP_ANTI_ROLLBACK SECURE_BOOT SECURE_BOOT_V2_ENABLED SECURE_FLASH_ENC_ENABLED SECURE_DISABLE_ROM_DL_MODE NVS_ENCRYPTION NVS_SEC_KEY_PROTECT_USING_HMAC; do
  { cat "$1/sdkconfig.defaults"; echo "CONFIG_$bad=y"; } > "$DIR/sdkconfig"
  check "$1" "$DIR/sdkconfig" "$1/partitions.csv" && fail "$bad was taken"
  grep -q "CONFIG_$bad is on" "$DIR/out" || fail "$bad was refused for another reason"
done
grep -v APP_ROLLBACK "$1/sdkconfig.defaults" > "$DIR/sdkconfig"
check "$1" "$DIR/sdkconfig" "$1/partitions.csv" && fail "a build without the way back was taken"
sed 's/^nvs, .*/nvs, data, nvs, 0xa000, 0x5000/' "$1/partitions.csv" > "$DIR/table.csv"
check "$1" "$1/sdkconfig.defaults" "$DIR/table.csv" && fail "a table with nvs in another place was taken"
grep -v '^ota_1' "$1/partitions.csv" > "$DIR/table.csv"
check "$1" "$1/sdkconfig.defaults" "$DIR/table.csv" && fail "a table with one slot was taken"
echo PASS
