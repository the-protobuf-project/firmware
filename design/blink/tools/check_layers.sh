#!/bin/sh
# check_layers.sh: fails when a layer includes what it must not. POSIX sh, nothing to install.
# Usage: check_layers.sh [ROOT]   ROOT is the sketch folder (default: the folder above this script).
# Low layers (fw/parts.hpp, hw/, sim/): no header that starts with "tpp/link" except tpp/link/codes.h, no "link/...", no "fw/runner.hpp".
# app/: no "tpp/hw.h", nothing from sim/, no Link driver header ("link/drivers/...").
ROOT=${1:-$(cd "$(dirname "$0")/.." && pwd)}

# forbidden LAYER HEADER: true (0) when a file of LAYER must not include HEADER.
forbidden() {
  case $1 in
    low)
      case $2 in
        tpp/link/codes.h) return 1 ;;
        tpp/link* | link/* | fw/runner.hpp) return 0 ;;
      esac ;;
    app)
      case $2 in
        tpp/hw.h | sim/* | link/drivers/*) return 0 ;;
      esac ;;
  esac
  return 1
}

# scan LAYER FILE...: prints one line for each forbidden include.
scan() {
  layer=$1
  shift
  for f in "$@"; do
    grep -n '^[[:space:]]*#[[:space:]]*include' "$f" | sed 's/^\([0-9]*\):[^<"]*[<"]\([^>"]*\).*/\1 \2/' |
      while read -r n header; do
        if forbidden "$layer" "$header"; then echo "$f:$n: $layer layer must not include $header"; fi
      done
  done
}

low_files="$ROOT/fw/parts.hpp $(find "$ROOT/hw" "$ROOT/sim" -type f 2>/dev/null | sort | tr '\n' ' ')"
app_files=$(find "$ROOT/app" -type f 2>/dev/null | sort | tr '\n' ' ')
for f in $low_files $app_files; do
  [ -f "$f" ] || { echo "check_layers: missing file $f" >&2; exit 2; }
done
[ -n "$app_files" ] || { echo "check_layers: no file under $ROOT/app" >&2; exit 2; }

# shellcheck disable=SC2086
found=$(scan low $low_files; scan app $app_files)
if [ -n "$found" ]; then
  echo "$found" >&2
  echo "check_layers: FAILED" >&2
  exit 1
fi
echo "check_layers: ok ($(echo $low_files | wc -w | tr -d ' ') low-layer files, $(echo $app_files | wc -w | tr -d ' ') app files)"
