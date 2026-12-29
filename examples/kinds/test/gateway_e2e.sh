#!/bin/sh
# Every kind of call through the generated gateway: grpcurl -> kinds_gateway -> Link -> the device of the test, on a pair of pseudo-terminals.
# Usage: gateway_e2e.sh KINDS_DEVICE KINDS_GATEWAY PTY_WIRE GRPCURL
set -u
DEVICE=$1; GATEWAY=$2; WIRE=$3; CURL=$4
DIR=$(mktemp -d "${TMPDIR:-/tmp}/kinds-gateway.XXXXXX")
PIDS=""
trap 'kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*" >&2; cat "$DIR"/*.err >&2; exit 1; }
wait_line() { i=0; while [ ! -s "$1" ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i + 1)); done; [ -s "$1" ] || fail "$2"; }

"$WIRE" > "$DIR/wire.out" &
WPID=$!; PIDS="$PIDS $WPID"
wait_line "$DIR/wire.out" "pty_wire gave no ports"
read A B < "$DIR/wire.out"
"$DEVICE" "$A" 2>"$DIR/dev.err" &
PIDS="$PIDS $!"
"$GATEWAY" 0 "$B" > "$DIR/gw.out" 2>"$DIR/gw.err" &
PIDS="$PIDS $!"
wait_line "$DIR/gw.out" "the gateway did not start"
ADDR=$(sed -n 's/^listening on //p' "$DIR/gw.out")

# Makes one call; the requests come from standard input. The output has one answer in a line: call METHOD [OPTIONS]
call() { method=$1; shift; "$CURL" -plaintext -emit-defaults "$@" -d @ "$ADDR" "kinds.v1.Kinds/$method" 2>"$DIR/curl.err" | tr -d ' \n' | sed 's/}{/}\
{/g'; }
# Compares what a call said: same WHAT GOT WANTED
same() { [ "$2" = "$3" ] || fail "$1 said '$2', wanted '$3'; $(cat "$DIR/curl.err")"; echo "ok: $1"; }

echo "== one request, one answer"
same echo "$(echo '{"all":{"small":-7,"text":"ab","numbers":[1,2,3],"point":{"x":-1}}}' | call Echo | grep -o '"small":-7\|"text":"ab"\|"numbers":\[1,2,3\]\|"x":-1' | wc -l | tr -d ' ')" 4

echo "== a stream of answers"
same "count to 3" "$(echo '{"last":3}' | call CountUp)" "$(printf '{"number":1}\n{"number":2}\n{"number":3}')"
same "count to 500, in order" "$(echo '{"last":500}' | call CountUp | tr -dc '0-9\n')" "$(i=1; while [ $i -le 500 ]; do echo $i; i=$((i + 1)); done)"
echo '{}' | call CountUp -max-time 1 > "$DIR/out"
[ "$(wc -l < "$DIR/out")" -gt 10 ] || fail "few items in a second"
grep -q DeadlineExceeded "$DIR/curl.err" || fail "no clear end: $(cat "$DIR/curl.err")"
i=0; until grep -q "the caller has enough" "$DIR/dev.err"; do [ $i -lt 30 ] || fail "the device was not told that the backend left"; sleep 0.1; i=$((i + 1)); done
echo "ok: a backend that leaves ends the call on the device"

echo "== a stream of requests"
same "add up 2 items" "$(echo '{"number":5,"note":"a"}{"number":-2}' | call AddUp)" '{"sum":3,"items":2}'
same "add up nothing" "$(: | call AddUp)" '{"sum":0,"items":0}'
same "add up 300 items" "$(i=0; while [ $i -lt 300 ]; do echo "{\"number\":$i}"; i=$((i + 1)); done | call AddUp)" '{"sum":44850,"items":300}'
printf '{"number":1}{"number":2,"note":"a%su0000b"}' '\' > "$DIR/zero"
printf '{"number":1}{"number":2,"note":"12345678901234567"}' > "$DIR/long"
for wrong in zero long; do
  same "a note that is wrong ($wrong)" "$(call AddUp < "$DIR/$wrong")" ""
  grep -q InvalidArgument "$DIR/curl.err" || fail "the note: $(cat "$DIR/curl.err")"
done

echo "== both"
same double "$(echo '{"number":1}{"number":21}' | call Double)" "$(printf '{"number":2}\n{"number":42}')"
{ echo '{"number":3}'; sleep 1; echo '{"number":4}'; } | "$CURL" -plaintext -d @ "$ADDR" kinds.v1.Kinds/Double > "$DIR/out" 2>"$DIR/curl.err" &
sleep 0.7; grep -q '"number": 6' "$DIR/out" || fail "an answer waited for the next request"
wait $!; grep -q '"number": 8' "$DIR/out" || fail "the second answer is missing"
echo "ok: an answer comes before the next request"

echo "== a call beside a stream, and the wire cut during it"
echo '{}' | "$CURL" -plaintext -d @ "$ADDR" kinds.v1.Kinds/CountUp > "$DIR/out" 2>"$DIR/cut.txt" &
SPID=$!
sleep 0.5
same "echo beside a stream" "$(echo '{}' | call Echo)" '{"all":null}'
kill $WPID
wait $SPID && fail "a stream that was cut ended well"
grep -q Unavailable "$DIR/cut.txt" || fail "the cut stream said $(cat "$DIR/cut.txt")"
echo "ok: a cut wire ends the stream with Unavailable"
echo "PASS"
