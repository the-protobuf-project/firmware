#!/bin/sh
# End-to-end test of encryption on this computer: the device program of gen-bluetooth-encrypted/ and the generated buildlight_ctl on two pseudo-terminals.
# Usage: secure_e2e.sh ENCRYPTED_DEVICE PLAIN_DEVICE BUILDLIGHT_CTL PTY_WIRE KEY_FILE   (KEY_FILE: the throwaway key that the build made for the first device)
set -u
SECURE=$1; PLAIN=$2; CTL=$3; WIRE=$4; KEY=$5
DIR=$(mktemp -d "${TMPDIR:-/tmp}/buildlight-secure.XXXXXX")
PIDS=""
trap 'kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*" >&2; exit 1; }

# Starts a wire and this device on its one end; sets B to the other end.
start() {
  : > "$DIR/wire.out"
  "$WIRE" > "$DIR/wire.out" &
  PIDS="$PIDS $!"
  i=0
  while [ ! -s "$DIR/wire.out" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
  read A B < "$DIR/wire.out" || fail "pty_wire gave no ports"
  "$1" "$A" 2>"$DIR/dev.err" &
  PIDS="$PIDS $!"
}

# Runs report-build on B with these options: it must fail with this exit code and a sentence that has this text.
refused() {
  code=$1; text=$2; shift 2
  out=$("$CTL" "$@" "$B" report-build --phase PASSED 2>"$DIR/err"); got=$?
  [ $got -eq "$code" ] || fail "buildlight_ctl $* ended with $got, not $code: $out $(cat "$DIR/err")"
  [ -z "$out" ] || fail "buildlight_ctl $* got an answer: $out"
  grep -q "$text" "$DIR/err" || fail "buildlight_ctl $* said: $(cat "$DIR/err")"
  echo "ok: refused, $(cat "$DIR/err")"
}

echo "== the right key"
start "$SECURE"
out=$("$CTL" --key-file "$KEY" --key-id 1 "$B" report-build --phase PASSED 2>"$DIR/err") || fail "the right key: $(cat "$DIR/err")"
[ "$out" = '{"name":"light","phase":"PASSED","build":""}' ] || fail "the right key: $out"
echo "ok: $out"

echo "== no key, another key, another number"
start "$SECURE"
refused 1 "needs --key-file"
start "$SECURE"
tr '0123456789abcdef' '123456789abcdef0' < "$KEY" > "$DIR/other"
refused 1 "same key" --key-file "$DIR/other"
start "$SECURE"
refused 1 "same key" --key-file "$KEY" --key-id 2

echo "== a key, and a device without encryption: never a plain session"
start "$PLAIN"
refused 1 "no encryption" --key-file "$KEY"

echo "== files that are no key"
refused 2 "cannot read" --key-file "$DIR/none"
head -c 60 "$KEY" > "$DIR/short"
refused 2 "64 hex digits" --key-file "$DIR/short"
printf 'x%s' "$(head -c 63 "$KEY")" > "$DIR/letters"
refused 2 "64 hex digits" --key-file "$DIR/letters"
refused 2 "0 to 255" --key-file "$KEY" --key-id 256
refused 2 "key-file, which is missing" --key-id 1
"$CTL" --key-file 2>"$DIR/err"; [ $? -eq 2 ] || fail "--key-file without a path"
grep -q "needs the path" "$DIR/err" || fail "no clear sentence: $(cat "$DIR/err")"
for f in "$DIR/err" "$DIR/dev.err"; do
  if grep -qiF "$(cat "$KEY")" "$f"; then fail "the key was printed"; fi
done
echo "PASS"
