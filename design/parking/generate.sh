#!/bin/sh
# generate.sh: repeats every step that makes gen/: protoc-gen-link (role device, then role host), then nanopb with the options files that Link wrote.
# Run it from anywhere. Needs: protoc, a Python that already has the protobuf module (nanopb), and a built protoc-gen-link or cargo (offline). Installs nothing.
# Usage: generate.sh [SCRATCH]   SCRATCH holds the nanopb wrapper and, if TPP_PLUGIN is not set, the plugin build (default: tpp-fw-parking in TMPDIR, or in the current folder).
# Everything in gen/ is overwritten. link.lock and link.yaml are copies of the product's files; they are compared and never changed. The lock is only read (lock_mode=check).
# Environment: TPP_PLUGIN (a built protoc-gen-link), TPP_LINK_SRC (the link repository, to build the plugin), TPP_EMBEDDED (embedded/: .toolchains), TPP_PYTHON.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
SCRATCH=${1:-${TMPDIR:-.}/tpp-fw-parking}
EMBEDDED=${TPP_EMBEDDED:-$HERE/../../..}
FWPROTO=${TPP_FW_PROTO:-$HERE/../../proto}                       # the standard service, tpp.firmware.v1 (never changed)
PRODUCT=${TPP_PRODUCT_PROTO:-$HERE/../../examples/parking/proto}  # the product, parking.v1 (never changed)
INC1=${TPP_INC_GOOGLE:-$HERE/../../../../http-on-kiln/.tools/include}       # google/api, google/rpc
INC2=${TPP_INC_BUF:-$HERE/../../../../adopt/internal/thirdparty/proto}      # buf/validate
NANOPB=${TPP_NANOPB_DIR:-$EMBEDDED/.toolchains/nanopb}
PY=${TPP_PYTHON:-$EMBEDDED/.toolchains/nanopb-venv/bin/python}
mkdir -p "$SCRATCH"

# 1. The plugin: the built one, or built here from the sources, offline.
PLUGIN=${TPP_PLUGIN:-}
if [ -z "$PLUGIN" ]; then
  LINK=${TPP_LINK_SRC:-$HERE/../../../link}
  CARGO_TARGET_DIR="$SCRATCH/target" cargo build --release --offline --locked --manifest-path "$LINK/plugin/Cargo.toml"
  PLUGIN="$SCRATCH/target/release/protoc-gen-link"
fi

# 2. The inputs we copied must still be the product's.
cmp "$HERE/link.lock" "$PRODUCT/link.lock"
cmp "$HERE/link.yaml" "$PRODUCT/link.yaml"

# 3. Link's output, target cpp and nanopb, api=service: once for the device, once for the host (own namespaces, see link.host.yaml). The lock is checked, not written.
# c_include: the header that names the nanopb types in the proto namespaces (would-generate/types.hpp), in place of foo/bar.pb.h.
cd "$HERE"
rm -rf gen
FILES="$FWPROTO/tpp/firmware/v1/*.proto $PRODUCT/parking/v1/parking.proto"
for role in device host; do
  cfg=link.yaml; [ $role = host ] && cfg=link.host.yaml
  mkdir -p gen/$role
  # shellcheck disable=SC2086
  protoc --plugin=protoc-gen-link="$PLUGIN" -I "$FWPROTO" -I "$PRODUCT" -I "$INC1" -I "$INC2" --link_out=gen/$role \
    --link_opt=target=cpp+nanopb,config=$cfg,lock=link.lock,lock_mode=check,api=service,role=$role,c_include=tpp/firmware/v1/device.proto=types.hpp,c_include=parking/v1/parking.proto=types.hpp \
    $FILES
done

# 4. nanopb: the C structs. Link wrote the .options files (gen/device/**.options), so there is no options file by hand. The imports that only carry options are excluded
# (-x; all its parameters are in --nanopb_out: with --nanopb_opt the -x was lost and the headers still included buf/validate/validate.pb.h);
# google/protobuf/duration.proto and google/rpc/code.proto are generated because the messages use them.
printf '#!/bin/sh\nexec "%s" -B -c '"'"'import sys; sys.path.insert(0,"%s/generator"); from nanopb_generator import main_plugin; main_plugin()'"'"'\n' "$PY" "$NANOPB" > "$SCRATCH/protoc-gen-nanopb"
chmod +x "$SCRATCH/protoc-gen-nanopb"
mkdir -p gen/nanopb
# shellcheck disable=SC2086
PYTHONDONTWRITEBYTECODE=1 protoc --plugin=protoc-gen-nanopb="$SCRATCH/protoc-gen-nanopb" -I "$FWPROTO" -I "$PRODUCT" -I "$INC1" -I "$INC2" \
  "--nanopb_out=-I$HERE/gen/device -x buf/validate/validate.proto -x google/api/annotations.proto -x google/api/client.proto -x google/api/field_behavior.proto -x google/api/resource.proto:gen/nanopb" \
  $FILES google/protobuf/duration.proto google/rpc/code.proto 2> "$SCRATCH/nanopb.err"   # a failure stops the script here
grep -v 'Breaking circular dependency' "$SCRATCH/nanopb.err" >&2 || true  # nanopb talks about buf/validate's own messages, which are excluded
find gen -type f | sort
