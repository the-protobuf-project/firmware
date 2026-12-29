#!/bin/sh
# End to end on this computer: the real commands ota_release and ota_send against the fake board (ota_board) on a pair of pseudo-terminals that pty_wire joins.
# Usage: e2e.sh OTA_RELEASE OTA_SEND OTA_BOARD PTY_WIRE. It takes about 80 seconds, because the broken version 3 is left on trial until the board gives up.
set -u
RELEASE=$1; SEND=$2; BOARD=$3; WIRE=$4
DIR=$(mktemp -d "${TMPDIR:-/tmp}/ota-e2e.XXXXXX")
PIDS=""
trap 'kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*"; exit 1; }
# want CODE TEXT COMMAND...: the command must end with CODE and say TEXT.
want() {
  code=$1 text=$2; shift 2
  "$@" > "$DIR/out" 2>&1; got=$?
  [ $got = "$code" ] || fail "$* ended with $got, wanted $code: $(cat "$DIR/out")"
  grep -q -- "$text" "$DIR/out" || fail "$* did not say '$text': $(cat "$DIR/out")"
  echo "ok: $text"
}

# The keys. The device's is the TEST key of RFC 6979 A.2.5, which the fake board trusts; the one of the envelope is new.
(umask 077; echo c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721 > "$DIR/device.key")
want 0 "keep it" "$RELEASE" key "$DIR/release.key" "$DIR/release.pub"
[ "$(ls -l "$DIR/release.key" | cut -c1-10)" = "-rw-------" ] || fail "others can read the private key"
grep -q "$(cat "$DIR/release.key")" "$DIR/out" "$DIR/release.pub" && fail "the private key was printed"
want 1 "File exists\|there already" "$RELEASE" key "$DIR/release.key" "$DIR/other.pub"
for n in 0 2 3; do "$BOARD" --image $n "$DIR/v$n.bin" || fail "no image"; done
sign() { # sign IMAGE OUT [OPTIONS]
  image=$1 out=$2; shift 2
  "$RELEASE" sign --image "$image" --out "$out" --device-key "$DIR/device.key" --release-key "$DIR/release.key" --vendor cfbff0d193755685968c48ce8b15ae17 --product otalight-esp32s3 \
    --sequence 1 --security-version 0 --hw-mask 1 --expires never --key-id 4294967280 "$@"
}
for n in 0 2 3; do sign "$DIR/v$n.bin" "$DIR/v$n.release" || fail "not signed"; done
sign "$DIR/v2.bin" "$DIR/old.release" --expires 2001-02-03 || fail "not signed"
sign "$DIR/v2.bin" "$DIR/other.release" --product another-product- || fail "not signed"
want 0 "version 2.0.0.0 for product otalight-esp32s3" "$RELEASE" show "$DIR/v2.release" "$DIR/release.pub"
chmod 644 "$DIR/device.key"; want 1 "others can read" sign "$DIR/v2.bin" "$DIR/x.release"; chmod 600 "$DIR/device.key"

"$WIRE" > "$DIR/wire" & PIDS="$PIDS $!"
i=0; while [ ! -s "$DIR/wire" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
read -r A B < "$DIR/wire" || fail "no wire"
"$BOARD" "$A" & PIDS="$PIDS $!"
send() { n=$1; shift; "$SEND" "$B" send "$DIR/$n.bin" "$DIR/${r:-$n}.release" --trust "$DIR/release.pub" "$@"; }

want 0 "running 1.0.0 (kept)" "$SEND" "$B" status
r=old; want 1 "expired" send v2
r=other; want 25 "for another product" send v2
r=v3; want 1 "not the one of this release" send v2
r=; want 30 "stopped on purpose" send v2 --stop-at 40
want 29 "going on with update" send v2
want 0 "running 2.0.0 (on trial)" "$SEND" "$B" status
want 0 "kept" "$SEND" "$B" keep
want 25 "older than the running one" send v0
want 25 "runs this image already" send v2
want 20 "nobody kept the program in time" send v3 --keep
want 0 "running 2.0.0 (kept)" "$SEND" "$B" status
want 0 "2.0.0 to 3.0.0, rolled back" "$SEND" "$B" history
want 24 "cannot open the port" "$SEND" "$DIR/none" status --wait-s 1
echo PASS
