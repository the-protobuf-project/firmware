#!/bin/sh
# End-to-end test on this computer: the generated kinds_ctl and a device with every kind of call on the two ends of a pair of pseudo-terminals.
# Usage: e2e.sh KINDS_DEVICE KINDS_CTL PTY_WIRE
set -u
DEVICE=$1; CTL=$2; WIRE=$3
DIR=$(mktemp -d "${TMPDIR:-/tmp}/kinds-e2e.XXXXXX")
PIDS=""
trap 'kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*" >&2; exit 1; }

: > "$DIR/wire.out"
"$WIRE" > "$DIR/wire.out" &
PIDS="$PIDS $!"
i=0
while [ ! -s "$DIR/wire.out" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
read A B < "$DIR/wire.out" || fail "pty_wire gave no ports"
"$DEVICE" "$A" 2>"$DIR/dev.err" &
PIDS="$PIDS $!"

# Runs one command and compares its whole output: check WANTED WORDS...
check() {
  want=$1; shift
  out=$("$CTL" "$B" "$@" 2>"$DIR/err") || fail "$*: $(cat "$DIR/err")"
  [ "$out" = "$want" ] || fail "$* said '$out', wanted '$want'"
  echo "ok: $* -> $(echo "$out" | tr '\n' ' ')"
}
# A command line that is wrong: refuse WHAT_IT_SAYS WORDS...
refuse() {
  want=$1; shift
  "$CTL" "$B" "$@" >/dev/null 2>"$DIR/err" </dev/null; [ $? -eq 2 ] || fail "$* was taken"
  grep -q -- "$want" "$DIR/err" || fail "$*: '$(tail -1 "$DIR/err")' lacks '$want'"
}

echo "== every type of field"
ZERO='"flag":false,"small":0,"big":"0","count":"0","fixed":0,"ratio":0,"exact":0,"text":"","data":"","level":"LEVEL_UNSPECIFIED"'
LISTS='"numbers":[],"points":[],"words":[]'
check '{}' echo
check "{\"all\":{$ZERO,$LISTS}}" echo --all {}
check "{\"all\":{\"flag\":true,\"small\":-7,\"big\":\"-9007199254740993\",\"count\":\"18446744073709551615\",\"fixed\":4294967295,\"ratio\":1.5,\"exact\":-0.25,\"text\":\"a \\\"b\\\"\",\"data\":\"00ff10\",\"level\":\"HIGH\",\"maybe\":0,\"point\":{\"x\":-1,\"y\":2},\"numbers\":[1,2,3],\"points\":[{\"x\":4,\"y\":0},{\"x\":0,\"y\":5}],\"words\":[\"one\",\"two\"]}}" \
  echo --all.flag --all.small -7 --all.big -9007199254740993 --all.count 18446744073709551615 --all.fixed 4294967295 --all.ratio 1.5 --all.exact -0.25 \
  --all.text 'a "b"' --all.data 00ff10 --all.level HIGH --all.maybe 0 --all.point.x -1 --all.point.y=2 --all.numbers 1 --all.numbers 2 --all.numbers 3 \
  --all.points.0.x 4 --all.points.1.y 5 --all.words one --all.words=two
check "{\"all\":{$(echo "$ZERO" | sed 's/LEVEL_UNSPECIFIED/LOW/'),\"number\":0,$LISTS}}" echo --all.number 0 --all.flag false --all.level 1

echo "== what does not fit"
refuse "same choice" echo --all.number 1 --all.point.x 1
refuse "at most 3 values" echo --all.numbers 1 --all.numbers 2 --all.numbers 3 --all.numbers 4
refuse "at most 16 bytes" echo --all.text 12345678901234567
refuse "at most 4 bytes" echo --all.data 0011223344
refuse "two for each byte" echo --all.data 0g
refuse "true or false" echo --all.flag 1
refuse "LOW, HIGH" echo --all.level MEDIUM
refuse "whole number" echo --all.count -1
refuse "too large" echo --all.small 2147483648
refuse "no place 1" echo --all.points.1.x 1
refuse "write its place" echo --all.points.x 1
refuse "is a message" echo --all.point 5
refuse "there is no field nothing" echo --all.nothing 5
refuse "needs a value" echo --all.small

echo "== a stream of answers"
check "$(printf '{"number":1}\n{"number":2}\n{"number":3}')" count-up --last 3
[ "$("$CTL" "$B" count-up --last 100 | wc -l)" -eq 100 ] || fail "100 items did not come"
"$CTL" --stay 1 "$B" count-up > "$DIR/out" || fail "a stream that was stopped is no failure"
[ "$(wc -l < "$DIR/out")" -gt 10 ] || fail "few items in a second: $(wc -l < "$DIR/out")"
sleep 0.5; grep -q "the caller has enough" "$DIR/dev.err" || fail "the device was not told"
if "$CTL" --timeout 1 "$B" count-up > "$DIR/out" 2>"$DIR/err"; then fail "no end after the timeout"; fi
grep -q DEADLINE_EXCEEDED "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"

echo "== a stream of requests"
check '{"sum":5,"items":1}' add-up --number 5 --note "one item"
[ "$(printf -- '--number 5\n--number -2 --note "a b"\n\n--number 4' | "$CTL" "$B" add-up)" = '{"sum":7,"items":4}' ] || fail "add-up from standard input"
[ "$("$CTL" "$B" add-up </dev/null)" = '{"sum":0,"items":0}' ] || fail "add-up of nothing"
[ "$(i=0; while [ $i -lt 200 ]; do echo "--number $i"; i=$((i + 1)); done | "$CTL" "$B" add-up)" = '{"sum":19900,"items":200}' ] || fail "add-up of 200 items"
if echo "--number x" | "$CTL" "$B" add-up 2>"$DIR/err"; then fail "a wrong line was taken"; fi
grep -q "line 1: number takes a whole number" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"

echo "== both"
[ "$(printf -- '--number 1\n--number 21\n' | "$CTL" "$B" double)" = "$(printf '{"number":2}\n{"number":42}')" ] || fail "double"
{ echo "--number 3"; sleep 1; echo "--number 4"; } | "$CTL" "$B" double > "$DIR/out" &
sleep 0.7; grep -q '"number":6' "$DIR/out" || fail "an answer waited for the next line"
wait $!; grep -q '"number":8' "$DIR/out" || fail "the second answer is missing"
echo "PASS"
