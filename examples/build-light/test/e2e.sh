#!/bin/sh
# End-to-end test on this computer: the real buildlight_device and the generated buildlight_ctl on the two ends of a pair of pseudo-terminals (pty_wire joins them).
# Usage: e2e.sh BUILDLIGHT_DEVICE BUILDLIGHT_CTL PTY_WIRE [KEY_FILE]   (KEY_FILE: of a device with encryption)
set -u
DEVICE=$1; PROGRAM=$2; WIRE=$3; KEY=${4:-}
DIR=$(mktemp -d "${TMPDIR:-/tmp}/buildlight-e2e.XXXXXX")
PIDS=""
trap 'kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*" >&2; exit 1; }
ctl() { if [ -n "$KEY" ]; then "$PROGRAM" --key-file "$KEY" "$@"; else "$PROGRAM" "$@"; fi; }

# Starts a wire (mode as the argument of pty_wire, or none); sets A and B to its two slave paths.
start_wire() {
  : > "$DIR/wire.out"
  "$WIRE" $1 > "$DIR/wire.out" &
  PIDS="$PIDS $!"
  i=0
  while [ ! -s "$DIR/wire.out" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
  read A B < "$DIR/wire.out" || fail "pty_wire gave no ports"
}

# Runs one command on B, leaves at once, and checks the line it prints; name and build are always the same here.
expect() {
  out=$(ctl "$B" $1 2>"$DIR/err") || fail "$1: $(cat "$DIR/err")"
  [ "$out" = "{\"name\":\"light\",$2}" ] || fail "$1 said '$out', wanted $2"
  echo "ok: $1 -> $out"
}
report() { expect "report-build --phase $1 --build e2e" "\"phase\":\"$1\",\"build\":\"e2e\""; }
color() { expect "$1" "\"phase\":\"CLEARED\",\"build\":\"\",\"color\":{\"hue_degrees\":$2,\"saturation_percent\":$3,\"brightness_percent\":$4}"; }
choose() { color "show-color --color.hue_degrees $1 --color.saturation-percent=$2 --color.brightness_percent $3" $1 $2 $3; }
dark() { expect get-light '"phase":"CLEARED","build":""'; }

for mode in "" "--garbage"; do
  echo "== wire $mode"
  start_wire "$mode"
  "$DEVICE" "$A" 2>"$DIR/dev.err" &
  DPID=$!
  PIDS="$PIDS $DPID"
  dark
  report RUNNING
  report PASSED
  report FAILED
  report CLEARED
  choose 200 40 60
  choose 0 100 100
  report PASSED
  color get-light 0 100 100  # another program is another computer: the device forgot the report when the last one left, and not the color that a person chose
  report CLEARED
  report PASSED
  dark
  kill $DPID 2>/dev/null
done

echo "== it stays as long as it is told"
start_wire ""
"$DEVICE" "$A" 2>"$DIR/dev.err" &
PIDS="$PIDS $!"
t0=$(date +%s)
ctl --stay 2 "$B" report-build --phase RUNNING > /dev/null || fail "report-build with --stay 2 failed"
[ $(($(date +%s) - t0)) -ge 2 ] || fail "it left too early"

echo "== the device refuses"
if ctl "$B" show-color --color.hue_degrees 360 >"$DIR/out" 2>"$DIR/err"; then fail "a hue of 360 was taken"; fi
grep -q "the call ended with INVALID_ARGUMENT" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
if ctl "$B" get-light --name lamp 2>"$DIR/err"; then fail "another name was taken"; fi

echo "== wrong calls and nobody there"
"$PROGRAM" 2>/dev/null; [ $? -eq 2 ] || fail "no words at all"
for args in "" "on" "get-light x" "get-light --phase PASSED" "report-build --phase GREEN" "report-build --phase" "report-build --build a-name-that-is-longer-than-the-32-bytes" \
            "show-color --color 5" "show-color --color.hue_degrees x" "show-color --color.hue_degrees 99999999999" "show-color --color.hue_degrees.x 1"; do
  ctl "$B" $args 2>/dev/null; [ $? -eq 2 ] || fail "$args did not say how it is called"
done
ctl --stay x "$B" get-light 2>/dev/null; [ $? -eq 2 ] || fail "--stay x was taken"
"$PROGRAM" help show-color | grep -q -- "--color.hue_degrees NUMBER" || fail "the help lacks a field"
"$PROGRAM" --key-file "$DIR/none" "$B" get-light 2>"$DIR/err"; [ $? -eq 2 ] || fail "it took a key file that is missing"
grep -q "without encryption\|cannot read the key file" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
start_wire "--solo"
if ctl "$B" get-light >"$DIR/out" 2>"$DIR/err"; then fail "it succeeded with no device"; fi
grep -q "nothing answered" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
if ctl "$DIR/no-such-port" get-light 2>"$DIR/err"; then fail "it opened a missing port"; fi
grep -q "cannot open the port" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
echo "PASS"
