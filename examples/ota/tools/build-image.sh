#!/bin/sh
# Builds one image for the board, without the network. Usage: tools/build-image.sh 1|2|3 BUILD-FOLDER [OTA_BLUETOOTH=ON] [OTA_KEYS=FILE]
# The image is BUILD-FOLDER/otalight.bin; what goes to the board by cable is listed in BUILD-FOLDER/flash_args. The tools are the ones that fw uses, by the same variables.
set -eu
cd "$(dirname "$0")/.."
[ $# -ge 2 ] || { sed -n 2p "$0" >&2; exit 2; }
for v in TPP_RUNTIME_CPP TPP_NANOPB_DIR TPP_IDF_PATH TPP_IDF_PYTHON TPP_XTENSA_BIN TPP_NINJA TPP_ESPTOOL_DIR TPP_ESP_ROM_ELFS; do
  eval "test -n \"\${$v:-}\"" || { echo "build-image: set $v (see tool/README.md)" >&2; exit 2; }
done
program=$1; mkdir -p "$2"; out=$(cd "$2" && pwd); shift 2
options=""
for o in "$@"; do options="$options -D$o"; done
CMAKE=${TPP_CMAKE:-$(command -v cmake)}
export IDF_PATH="$TPP_IDF_PATH" IDF_COMPONENT_MANAGER=0 PYTHONDONTWRITEBYTECODE=1 PIP_NO_INDEX=1 PYTHONPATH="$TPP_ESPTOOL_DIR" ESP_ROM_ELF_DIR="$TPP_ESP_ROM_ELFS"
export HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 http_proxy=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 # nobody answers there
export PATH="$TPP_XTENSA_BIN:$(dirname "$CMAKE"):$(dirname "$TPP_NINJA"):$(dirname "$TPP_IDF_PYTHON"):/usr/bin:/bin:/usr/sbin:/sbin"
# shellcheck disable=SC2086
"$CMAKE" -G Ninja -S esp-idf -B "$out" -DIDF_TARGET=esp32s3 -DPYTHON_DEPS_CHECKED=1 "-DPYTHON=$TPP_IDF_PYTHON" "-DTPP_RUNTIME_CPP=$TPP_RUNTIME_CPP" \
  "-DTPP_NANOPB_DIR=$TPP_NANOPB_DIR" "-DOTA_PROGRAM=$program" $options
"$CMAKE" --build "$out" -j "${TPP_JOBS:-4}"
