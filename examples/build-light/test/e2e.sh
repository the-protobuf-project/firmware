#!/bin/sh
# End-to-end test on this computer: the real buildlight_device and the real light_ctl on the two ends of a pair of pseudo-terminals (pty_wire joins them).
# Usage: e2e.sh BUILDLIGHT_DEVICE LIGHT_CTL PTY_WIRE
set -u
DEVICE=$1; CTL=$2; WIRE=$3
DIR=$(mktemp -d "${TMPDIR:-/tmp}/buildlight-e2e.XXXXXX")
PIDS=""
trap 'kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*" >&2; exit 1; }

# Starts a wire (mode as the argument of pty_wire, or none); sets A and B to its two slave paths.
start_wire() {
  : > "$DIR/wire.out"
  "$WIRE" $1 > "$DIR/wire.out" &
  PIDS="$PIDS $!"
  i=0
  while [ ! -s "$DIR/wire.out" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
  read A B < "$DIR/wire.out" || fail "pty_wire gave no ports"
}

# Runs light_ctl on B with one command, leaves at once, and checks its output line.
expect() {
  out=$("$CTL" "$B" $1 0 2>"$DIR/err") || fail "light_ctl $1: $(cat "$DIR/err")"
  [ "$out" = "$2" ] || fail "light_ctl $1 said '$out', wanted '$2'"
  echo "ok: $1 -> $out"
}

for mode in "" "--garbage"; do
  echo "== wire $mode"
  start_wire "$mode"
  "$DEVICE" "$A" 2>"$DIR/dev.err" &
  DPID=$!
  PIDS="$PIDS $DPID"
  expect get "light cleared"
  expect running "light running"
  expect passed "light passed"
  expect failed "light failed"
  expect clear "light cleared"
  expect "color 200 40 60" "light color 200 40 60"
  expect "color 0 100 100" "light color 0 100 100"
  expect passed "light passed"
  expect get "light color 0 100 100"  # another program is another computer: the device forgot the report when the last one left, and not the color that a person chose
  expect clear "light cleared"
  expect passed "light passed"
  expect get "light cleared"
  kill $DPID 2>/dev/null
done

echo "== it stays as long as it is told"
start_wire ""
"$DEVICE" "$A" 2>"$DIR/dev.err" &
PIDS="$PIDS $!"
t0=$(date +%s)
"$CTL" "$B" running 2 > /dev/null || fail "light_ctl running 2 failed"
[ $(($(date +%s) - t0)) -ge 2 ] || fail "light_ctl left too early"

echo "== wrong calls and nobody there"
for args in "" "$B" "$B on" "$B passed x" "$B passed -1" "$B passed 99999999" "$B passed 1 2" "$B color" "$B color 360" "$B color -1" "$B color 10 50" "$B color 10 101 50" "$B color 10 50 101" "$B color 10 50 50 x" "$B color 1 2 3 4 5"; do
  "$CTL" $args 2>/dev/null; [ $? -eq 2 ] || fail "light_ctl $args did not say how it is called"
done
start_wire "--solo"
if "$CTL" "$B" get >"$DIR/out" 2>"$DIR/err"; then fail "light_ctl succeeded with no device"; fi
grep -q "nothing answered" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
if "$CTL" "$DIR/no-such-port" get 2>"$DIR/err"; then fail "light_ctl opened a missing port"; fi
grep -q "cannot open the port" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
echo "PASS"
