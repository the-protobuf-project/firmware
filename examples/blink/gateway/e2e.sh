#!/bin/sh
# A backend's gRPC call reaches the LED and comes back, on this computer: grpcurl -> blink_gateway -> Link -> the device program, over a serial line (a pair of
# pseudo-terminals) and over UDP; then with the device gone. Usage: e2e.sh GATEWAY DEVICE DEVICE_UDP PTY_WIRE GRPCURL
set -u
GATEWAY=$1; DEVICE=$2; DEVICE_UDP=$3; WIRE=$4; CURL=$5
DIR=$(mktemp -d "${TMPDIR:-/tmp}/blink-gateway.XXXXXX")
PIDS=""
trap 'kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*" >&2; cat "$DIR"/*.err >&2; exit 1; }

# Waits until a file has a line.
wait_line() { i=0; while [ ! -s "$1" ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i + 1)); done; [ -s "$1" ] || fail "$2"; }

# Starts the gateway on a free port for the target of the argument; sets ADDR and GPID.
start_gateway() {
  : > "$DIR/gw.out"
  "$GATEWAY" 127.0.0.1:0 "$1" > "$DIR/gw.out" 2> "$DIR/gw.err" &
  GPID=$!; PIDS="$PIDS $GPID"
  wait_line "$DIR/gw.out" "the gateway did not start"
  ADDR="127.0.0.1:$(sed -n 's/^listening on port //p' "$DIR/gw.out")"
}

# Makes one gRPC call and checks that "on" is what is wanted. proto3 JSON leaves false out, so -emit-defaults.
expect() {
  out=$("$CURL" -plaintext -emit-defaults -d "$2" "$ADDR" "blink.v1.Blink/$1" 2>&1) || fail "$1: $out"
  echo "$out" | grep -q "\"on\": $3" || fail "$1 said $out, wanted on: $3"
  echo "ok: gRPC $1 $2 -> on: $3"
}
round() {
  expect GetLed '{"name":"led"}' false
  expect SwitchLed '{"name":"led","on":true}' true
  expect GetLed '{"name":"led"}' true
  expect SwitchLed '{"name":"led","on":false}' false
}
# Makes one gRPC call that must fail with the code of the third argument.
refuse() {
  if out=$("$CURL" -plaintext -d "$2" "$ADDR" "blink.v1.Blink/$1" 2>&1); then fail "$1 worked: $out"; fi
  echo "$out" | grep -q "$3" || fail "$1 failed with $out, wanted $3"
  echo "ok: gRPC $1 $2 -> $3"
}

echo "== serial"
"$WIRE" > "$DIR/wire.out" &
PIDS="$PIDS $!"
wait_line "$DIR/wire.out" "pty_wire gave no ports"
read A B < "$DIR/wire.out"
"$DEVICE" "$A" 2> "$DIR/dev.err" &
PIDS="$PIDS $!"
start_gateway "serial:$B"
round
refuse GetLed '{"name":"lamp"}' InvalidArgument
kill $GPID 2>/dev/null

echo "== udp"
P1=$((20000 + $$ % 20000)); P2=$((P1 + 1))
"$DEVICE_UDP" $P1 127.0.0.1:$P2 2> "$DIR/udp.err" &
UPID=$!; PIDS="$PIDS $UPID"
start_gateway "udp:$P2:127.0.0.1:$P1"
round

echo "== the device goes away, then comes back"
kill $UPID; wait $UPID 2>/dev/null
refuse GetLed '{"name":"led"}' 'Unavailable\|DeadlineExceeded'
"$DEVICE_UDP" $P1 127.0.0.1:$P2 2> "$DIR/udp.err" &
PIDS="$PIDS $!"
i=0
until "$CURL" -plaintext -d '{"name":"led"}' "$ADDR" blink.v1.Blink/GetLed > /dev/null 2>&1; do i=$((i + 1)); [ $i -lt 10 ] || fail "no answer after the device came back"; done
expect GetLed '{"name":"led"}' false
echo "PASS"
