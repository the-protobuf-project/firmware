#!/bin/sh
# A backend's gRPC call reaches the light and comes back, on this computer: grpcurl -> buildlight_gateway -> Link -> the device program. Then the board is unplugged and
# plugged in, swapped, and silent for a while. Usage: gateway_e2e.sh GATEWAY DEVICE PTY_WIRE GRPCURL
. "$(dirname "$0")/rig.sh"

# Reports a phase and checks the answer.
report() {
  call ReportBuild "{\"name\":\"light\",\"phase\":\"$1\",\"build\":\"make test\"}" || fail "ReportBuild $1: $OUT"
  echo "$OUT" | grep -q "\"phase\": \"$1\"" || fail "ReportBuild $1 said $OUT"
}
# Makes one gRPC call that must fail with the code of the third argument.
refuse() {
  if call "$1" "$2"; then fail "$1 $2 worked: $OUT"; fi
  echo "$OUT" | grep -q "$3" || fail "$1 $2 failed with $OUT, wanted $3"
  echo "ok: $1 $2 -> $3"
}

echo "== the gateway starts with no board"
start_gateway
refuse GetLight '{"name":"light"}' Unavailable
plug
wait_board 10
shows CLEARED

echo "== each phase"
for phase in RUNNING PASSED FAILED CLEARED PASSED; do report $phase; shows $phase "make test"; done
call ReportBuild '{"name":"light","phase":"RUNNING","build":"0123456789abcdef0123456789abcdef"}' || fail "a build of 32 bytes: $OUT"
shows RUNNING 0123456789abcdef0123456789abcdef

echo "== a color that a person chose, until the next report"
call ShowColor '{"name":"light","color":{"hueDegrees":200,"saturationPercent":40,"brightnessPercent":60}}' || fail "ShowColor: $OUT"
for n in 1 2; do
  [ "$(echo "$OUT" | tr -d ' \n' | grep -c '"phase":"CLEARED","build":"","color":{"hueDegrees":200,"saturationPercent":40,"brightnessPercent":60}')" = 1 ] || fail "the color came back as $OUT"
  shows CLEARED ""
done
refuse ShowColor '{"name":"lamp","color":{}}' InvalidArgument
refuse ShowColor '{"name":"light"}' InvalidArgument
for c in '"hueDegrees":360' '"hueDegrees":-1' '"saturationPercent":101' '"saturationPercent":-1' '"brightnessPercent":101' '"brightnessPercent":-1'; do
  refuse ShowColor "{\"name\":\"light\",\"color\":{$c}}" InvalidArgument
done
shows CLEARED ""
echo "$OUT" | grep -q '"hueDegrees": 200' || fail "a refused color changed the light: $OUT"
call ReportBuild '{"name":"light","phase":"RUNNING","build":"0123456789abcdef0123456789abcdef"}' || fail "a report after a color: $OUT"
echo "$OUT" | grep -q hueDegrees && fail "the color outlived a report: $OUT"
shows RUNNING 0123456789abcdef0123456789abcdef

echo "== requests that are wrong"
refuse GetLight '{"name":"lamp"}' InvalidArgument
refuse GetLight '{}' InvalidArgument
refuse ReportBuild '{"name":"lamp","phase":"PASSED"}' InvalidArgument
refuse ReportBuild '{"name":"light"}' InvalidArgument
refuse ReportBuild '{"name":"light","phase":99}' InvalidArgument
refuse ReportBuild '{"name":"light","phase":"PASSED","build":"0123456789abcdef0123456789abcdefX"}' InvalidArgument
refuse ReportBuild '{"name":"light","phase":"PASSED","build":"a\u0000b"}' InvalidArgument
shows RUNNING 0123456789abcdef0123456789abcdef

echo "== many calls at once"
i=0; jobs=""
while [ $i -lt 8 ]; do "$CURL" -plaintext -d '{"name":"light","phase":"PASSED"}' "$ADDR" buildlight.v1.BuildLight/ReportBuild > "$DIR/many.$i" 2>&1 & jobs="$jobs $!"; i=$((i + 1)); done
for j in $jobs; do wait $j || fail "one of eight calls at once failed: $(cat "$DIR"/many.*)"; done
shows PASSED

echo "== unplugged, and plugged in again, three times"
for n in 1 2 3; do
  unplug
  refuse GetLight '{"name":"light"}' Unavailable
  plug
  wait_board 10
  shows CLEARED
  report PASSED
done

echo "== another board under the same name, with no gap"
OLD="$DPID $WPID"
plug
kill $OLD
wait_board 10
shows CLEARED
report FAILED

echo "== a board that is silent for 20 s, with its port there"
kill -STOP $DPID
refuse GetLight '{"name":"light"}' 'Unavailable\|DeadlineExceeded'
sleep 20
kill -CONT $DPID
wait_board 30
report RUNNING

echo "== one gateway on a port, on this computer only"
if "$GATEWAY" "${ADDR##*:}" "$DIR/none" > /dev/null 2> "$DIR/second.err"; then fail "a second gateway took the same port"; fi
if command -v lsof > /dev/null; then
  lsof -nP -a -p $GPID -iTCP -sTCP:LISTEN | grep LISTEN > "$DIR/listen"
  [ "$(wc -l < "$DIR/listen")" -eq 1 ] && grep -q "TCP 127.0.0.1:" "$DIR/listen" || fail "it listens on: $(cat "$DIR/listen")"
fi
for args in "" "50051" "x $DIR/board" "70000 $DIR/board" "0.0.0.0:0 $DIR/board"; do
  "$GATEWAY" $args 2> /dev/null; [ $? -eq 2 ] || fail "light_gateway $args did not say how it is called"
done

echo "== the gateway leaves and comes back"
kill $GPID; wait $GPID || fail "the gateway ended badly"
start_gateway
wait_board 10
shows CLEARED
echo "PASS"
