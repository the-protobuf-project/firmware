#!/bin/sh
# What the gateway must refuse: another address than this computer without a certificate, and a device with encryption, which it says in words.
# Usage: gateway_guard_e2e.sh GATEWAY DEVICE PTY_WIRE GRPCURL [secure]; with the last word, DEVICE is a device with encryption.
. "$(dirname "$0")/rig.sh"

# Starts the gateway with the variables given; it must stop by itself, with status 1 and these words.
closed() {
  words=$1; shift
  env "$@" "$GATEWAY" 0 "$DIR/board" > "$DIR/no.out" 2> "$DIR/no.err" &
  NPID=$!; PIDS="$PIDS $NPID"
  i=0; while kill -0 $NPID 2>/dev/null && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
  kill -0 $NPID 2>/dev/null && fail "the gateway runs with $*"
  wait $NPID; [ $? -eq 1 ] || fail "another status with $*"
  [ ! -s "$DIR/no.out" ] || fail "it listened with $*: $(cat "$DIR/no.out")"
  grep -q "$words" "$DIR/no.err" || fail "it did not say why with $*"
  echo "ok: $* is refused"
}

echo "== this computer only"
start_gateway
case $ADDR in 127.0.0.1:*) echo "ok: it listens on 127.0.0.1" ;; *) fail "it listens on $ADDR" ;; esac
kill $GPID; wait $GPID || fail "it did not end well"
for name in BUILDLIGHT_SERVER__GRPC__HOST BUILDLIGHT_HYBRID_GRPC_HOST; do
  for host in 0.0.0.0 ::; do closed "needs a certificate" $name=$host; done
done
closed "needs a certificate" BUILDLIGHT_SERVER__ENABLE_HTTP=true BUILDLIGHT_SERVER__HTTP__HOST=0.0.0.0
printf '[server.grpc]\nhost = "0.0.0.0"\n' > "$DIR/open.toml"
closed "needs a certificate" BUILDLIGHT_CONFIG="$DIR/open.toml"
"$GATEWAY" 2> /dev/null; [ $? -eq 2 ] || fail "without arguments it did not say how it is called"
"$GATEWAY" 70000 x 2> /dev/null; [ $? -eq 2 ] || fail "it took the port 70000"

[ "${5:-}" = secure ] || { echo PASS; exit 0; }
echo "== a device with encryption"
plug
start_gateway
i=0; until grep -q "has encryption, which this program cannot do yet" "$DIR/gw.err"; do
  [ $i -lt 100 ] || fail "it did not say that the device has encryption"
  sleep 0.1; i=$((i + 1))
done
if call GetLight '{"name":"light"}'; then fail "it reached a device with encryption"; fi
echo "$OUT" | grep -q "has encryption" || fail "the backend was told $OUT"
echo "ok: a device with encryption is refused in words"
echo PASS
