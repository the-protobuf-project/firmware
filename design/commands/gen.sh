#!/bin/bash
# Regenerates gen/ (Link output with the nanopb options, and nanopb C code) for the forms a, b and c.
# "gen.sh before" builds the B protos from before the fix (before-fix/) into $OUT/before-b instead; gen/ is not touched then.
# Needs: LINK_PLUGIN (protoc-gen-link at link 60d1346), NANOPB (the nanopb 0.4.9.3 folder), NANOPB_PY (a python with protobuf),
# PROTO_PATHS (-I options for buf/validate, google/api and google/protobuf). OUT is a scratch folder (default: under TMPDIR).
set -eu
: "${LINK_PLUGIN:?}" "${NANOPB:?}" "${NANOPB_PY:?}" "${PROTO_PATHS:?}"
here=$(cd "$(dirname "$0")" && pwd)
OUT=${OUT:-${TMPDIR:-/tmp}/commands-out}
mkdir -p "$OUT/bin"
cat > "$OUT/bin/protoc-gen-nanopb" <<EOF
#!/bin/sh
export PYTHONDONTWRITEBYTECODE=1
exec "$NANOPB_PY" "$NANOPB/generator/protoc-gen-nanopb" "\$@"
EOF
chmod +x "$OUT/bin/protoc-gen-nanopb"

# gen ROOT FORM OUTDIR: ROOT holds commands/FORM/v1/*.proto
gen() {
  local root=$1 f=$2 out=$3 files lock
  lock="$OUT/link.$f.lock"
  files=$(cd "$root" && ls commands/$f/v1/*.proto)
  [ -f "$out/link/link.lock" ] && cp "$out/link/link.lock" "$lock" || rm -f "$lock"
  rm -rf "$out/link" "$out/nanopb"; mkdir -p "$out/link" "$out/nanopb"
  # Link: api=service, role=device, targets c, cpp and nanopb (the .options files). The lock is made by a first run without lock=.
  local opt=target=c+cpp+nanopb,api=service,role=device
  if [ ! -f "$lock" ]; then
    protoc --plugin=protoc-gen-link="$LINK_PLUGIN" -I "$root" $PROTO_PATHS --link_out="$out/link" --link_opt=$opt $files
    cp "$out/link/link.lock" "$lock"
  fi
  protoc --plugin=protoc-gen-link="$LINK_PLUGIN" -I "$root" $PROTO_PATHS --link_out="$out/link" --link_opt=$opt,lock="$lock" $files
  diff -q "$lock" "$out/link/link.lock"
  # nanopb: the options files that the plugin wrote (-I out/link), anonymous oneofs, C++ descriptors, .nb extension.
  # Form A also has options of its own for the messages inside body, which Link does not carry (sketch/a).
  protoc --plugin=protoc-gen-nanopb="$OUT/bin/protoc-gen-nanopb" -I "$root" $PROTO_PATHS \
    --nanopb_opt=-I"$out/link" --nanopb_opt=-I"$here/sketch/$f" --nanopb_opt=-sanonymous_oneof:true --nanopb_opt=-e.nb \
    --nanopb_opt=--cpp-descriptors --nanopb_opt=-q \
    --nanopb_opt=-xbuf/validate/validate.proto --nanopb_opt=-xgoogle/api/field_behavior.proto \
    --nanopb_opt=-xgoogle/api/annotations.proto --nanopb_opt=-xgoogle/api/client.proto --nanopb_opt=-xgoogle/api/resource.proto \
    --nanopb_out="$out/nanopb" $files google/protobuf/duration.proto 2>&1 | grep -v "circular" || true
}

if [ "${1:-}" = before ]; then
  gen "$here/before-fix" b "$OUT/before-b"
else
  for f in a b c; do gen "$here/.." $f "$here/gen/$f"; done
fi
