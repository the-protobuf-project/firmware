#!/usr/bin/env bash
# Builds every example for this computer from its committed generated files, and runs its tests. It generates nothing and needs no board.
# Usage: scripts/test-examples.sh RUNTIME_CPP NANOPB [EXAMPLE ...]    (RUNTIME_CPP and NANOPB: checkouts of runtime-cpp and nanopb)
set -euo pipefail

if [ $# -lt 2 ]; then
  echo "usage: $0 RUNTIME_CPP NANOPB [EXAMPLE ...]" >&2
  exit 2
fi
runtime=$(cd "$1" && pwd)
nanopb=$(cd "$2" && pwd)
shift 2
root=$(cd "$(dirname "$0")/.." && pwd)
out=${TPP_EXAMPLES_BUILD:-$root/build/examples}
# find has only a firmware file, parking is a design, and blink-arduino has the same app as blink.
examples=("$@")
[ $# -gt 0 ] || examples=(bench blink blink-c build-light dial dial-c kinds parts parts-c)

failed=()
for name in "${examples[@]}"; do
  source=$root/examples/$name
  # A project with config/ has its build for a computer in host/; the older layout has it at the top.
  [ -f "$source/host/CMakeLists.txt" ] && source=$source/host
  settings=(-DTPP_RUNTIME_CPP="$runtime" -DTPP_NANOPB_DIR="$nanopb")
  # Its firmware.yaml names no pin until a person looks it up, so a build for a computer names the test pin.
  [ -f "$source/firmware.test-pin.yaml" ] && settings+=(-DTPP_WIRING=firmware.test-pin.yaml)
  echo "== $name"
  if cmake -S "$source" -B "$out/$name" "${settings[@]}" &&
    cmake --build "$out/$name" --parallel 4 &&
    ctest --test-dir "$out/$name" --output-on-failure --no-tests=error; then
    echo "ok: $name"
  else
    failed+=("$name")
  fi
done

if [ ${#failed[@]} -gt 0 ]; then
  echo "failed: ${failed[*]}" >&2
  exit 1
fi
echo "all ${#examples[@]} examples passed"
