#!/bin/sh
# Makes release/gen/ again: nanopb's C for the release file. The manifest after RFC 9124 is not copied into this repository: TPP_RFC9124 is a checkout of protobuf-rfc
# that holds protobuf/rfc9124/manifest/v1 (gen/ was made from its commit ce5c683). Nothing is downloaded.
#   release/generate.sh            writes gen/
#   release/generate.sh --check    changes nothing; fails when gen/ is not what the protos give
set -eu
cd "$(dirname "$0")"
for v in TPP_RFC9124 TPP_NANOPB_DIR TPP_PYTHON TPP_INC_GOOGLE TPP_INC_BUF; do
  eval "test -n \"\${$v:-}\"" || { echo "generate: set $v (see README.md)" >&2; exit 2; }
done
stage=$(mktemp -d "${TPP_SCRATCH:-${TMPDIR:-/tmp}}/ota-release-gen.XXXXXX")
trap 'rm -rf "$stage"' EXIT
export PYTHONDONTWRITEBYTECODE=1
mkdir "$stage/gen"
cat > "$stage/protoc-gen-nanopb" <<END
#!/bin/sh
exec "$TPP_PYTHON" -B -c 'import sys; sys.path.insert(0,"$TPP_NANOPB_DIR/generator"); from nanopb_generator import main_plugin; main_plugin()'
END
chmod +x "$stage/protoc-gen-nanopb"
skip="-x buf/validate/validate.proto -x google/api/field_behavior.proto"
at=protobuf/rfc9124/manifest/v1
protoc -I proto -I "$TPP_RFC9124" -I "$TPP_INC_GOOGLE" -I "$TPP_INC_BUF" "--plugin=protoc-gen-nanopb=$stage/protoc-gen-nanopb" "--nanopb_out=-Iproto $skip:$stage/gen" \
  otalocal/v1/release.proto $at/envelope.proto $at/manifest.proto $at/component.proto $at/directives.proto $at/processing.proto $at/types.proto \
  google/type/localized_text.proto google/protobuf/timestamp.proto
if [ "${1:-}" = --check ]; then
  diff -r "$stage/gen" gen && echo "release/gen/ is up to date"
else
  rm -rf gen && cp -R "$stage/gen" gen
fi
