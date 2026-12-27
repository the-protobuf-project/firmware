#!/bin/sh
# End-to-end test on this computer: the real blink_device and the real blink_ctl on the two ends of a pair of pseudo-terminals (pty_wire joins them).
# Usage: e2e.sh BLINK_DEVICE BLINK_CTL PTY_WIRE. Checks: get/on/get/off/get; the same after boot text (garbage) on the line; and no device: a clear failure.
set -u
DEVICE=$1; CTL=$2; WIRE=$3
DIR=$(mktemp -d "${TMPDIR:-/tmp}/blink-e2e.XXXXXX")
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

# Runs blink_ctl on B with one command and checks its output line.
expect() {
  out=$("$CTL" "$B" "$1" 2>"$DIR/err") || fail "blink_ctl $1: $(cat "$DIR/err")"
  [ "$out" = "$2" ] || fail "blink_ctl $1 said '$out', wanted '$2'"
  echo "ok: $1 -> $out"
}

for mode in "" "--garbage"; do
  echo "== wire $mode"
  start_wire "$mode"
  "$DEVICE" "$A" 2>"$DIR/dev.err" &
  DPID=$!
  PIDS="$PIDS $DPID"
  expect get "led off"
  expect on "led on"
  expect get "led on"
  expect off "led off"
  expect get "led off"
  kill $DPID 2>/dev/null
done

echo "== nobody answers"
start_wire "--solo"
if "$CTL" "$B" get >"$DIR/out" 2>"$DIR/err"; then fail "blink_ctl succeeded with no device"; fi
grep -q "nothing answered" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
echo "ok: no device -> $(cat "$DIR/err")"
if "$CTL" "$DIR/no-such-port" get 2>"$DIR/err"; then fail "blink_ctl opened a missing port"; fi
grep -q "cannot open the port" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
echo "ok: missing port -> $(cat "$DIR/err")"
echo "PASS"
