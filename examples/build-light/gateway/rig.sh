# rig.sh: what the two end-to-end tests of the gateway share; sourced with the arguments GATEWAY DEVICE PTY_WIRE GRPCURL. The "board" is the real device program on
# a pseudo-terminal, and its port is the symbolic link $DIR/board: it goes when the board is unplugged and comes back under the same name, as a USB serial port does.
set -u
GATEWAY=$1; DEVICE=$2; WIRE=$3; CURL=$4
DIR=$(mktemp -d "${TMPDIR:-/tmp}/buildlight-gateway.XXXXXX")
PIDS=""
trap 'kill -CONT $PIDS 2>/dev/null; kill $PIDS 2>/dev/null; rm -rf "$DIR"' EXIT INT TERM
fail() { echo "FAIL: $*" >&2; cat "$DIR"/*.err >&2; exit 1; }

# Waits until a file has a line.
wait_line() { i=0; while [ ! -s "$1" ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i + 1)); done; [ -s "$1" ] || fail "$2"; }

# Plugs a new board in: a new pair of pseudo-terminals and a new device program. Its port appears in one step, also in place of an old one.
plug() {
  : > "$DIR/wire.out"
  "$WIRE" > "$DIR/wire.out" &
  WPID=$!
  wait_line "$DIR/wire.out" "pty_wire gave no ports"
  read A B < "$DIR/wire.out"
  "$DEVICE" "$A" 2> "$DIR/dev.err" &
  DPID=$!
  PIDS="$PIDS $WPID $DPID"
  ln -s "$B" "$DIR/new" && mv -f "$DIR/new" "$DIR/board"
}
# Pulls the board out: the port, its other end and the program go.
unplug() { rm -f "$DIR/board"; kill $DPID $WPID; wait $DPID $WPID 2>/dev/null; }

# Starts the gateway on a free port; sets ADDR and GPID.
start_gateway() {
  : > "$DIR/gw.out"
  "$GATEWAY" 0 "$DIR/board" > "$DIR/gw.out" 2> "$DIR/gw.err" &
  GPID=$!; PIDS="$PIDS $GPID"
  wait_line "$DIR/gw.out" "the gateway did not start"
  ADDR=$(sed -n 's/^listening on //p' "$DIR/gw.out")
}

# Makes one gRPC call: method, request. The answer or the error is in OUT.
call() { OUT=$("$CURL" -plaintext -emit-defaults -d "$2" "$ADDR" "buildlight.v1.BuildLight/$1" 2>&1); }
# Checks that the light shows a phase, and a build when one is given.
shows() {
  call GetLight '{"name":"light"}' || fail "GetLight: $OUT"
  echo "$OUT" | grep -q "\"phase\": \"$1\"" || fail "GetLight said $OUT, wanted $1"
  [ $# -lt 2 ] || echo "$OUT" | grep -qF "\"build\": \"$2\"" || fail "GetLight said $OUT, wanted the build $2"
  echo "ok: the light shows $1 ${2:-}"
}
# Waits until the board answers, at most the given seconds.
wait_board() {
  end=$(($(date +%s) + $1))
  until call GetLight '{"name":"light"}'; do [ "$(date +%s)" -lt $end ] || fail "the light did not come back in $1 s: $OUT"; done
}
