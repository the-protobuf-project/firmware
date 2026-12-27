#!/bin/sh
# generate.sh: repeats every step that makes gen/: protoc-gen-link (device and host), then nanopb. Run it from anywhere. Needs: cargo, protoc, a Python with the protobuf module.
# Usage: generate.sh [SCRATCH]   SCRATCH holds the plugin build and a nanopb wrapper (default: /tmp/tpp-fw-blink). Everything in gen/ is overwritten; link.lock is only read.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
SCRATCH=${1:-/tmp/tpp-fw-blink}
LINK=${TPP_LINK_SRC:-$HERE/../../../link}                         # the link repository (its plugin folder)
EMBEDDED=${TPP_EMBEDDED:-$HERE/../../..}                          # embedded/: .toolchains lives here
PROTO=${TPP_PROTO:-$HERE/../../examples/blink/proto}              # the proto folder of the example (never changed)
INC1=${TPP_INC_GOOGLE:-$HERE/../../../../http-on-kiln/.tools/include}  # google/api
INC2=${TPP_INC_BUF:-$HERE/../../../../adopt/internal/thirdparty/proto}  # buf/validate
NANOPB=${TPP_NANOPB_DIR:-$EMBEDDED/.toolchains/nanopb}
PY=${TPP_PYTHON:-$EMBEDDED/.toolchains/nanopb-venv/bin/python}   # a Python that already has the protobuf module; nothing is installed
mkdir -p "$SCRATCH"

# 1. The plugin, from the sources, offline.
CARGO_TARGET_DIR="$SCRATCH/target" cargo build --release --offline --locked --manifest-path "$LINK/plugin/Cargo.toml"
PLUGIN="$SCRATCH/target/release/protoc-gen-link"

# 2. Link's output for api=service, target=cpp: once for the device, once for the host (its own namespace, so that both fit in one program). The lock is read, and checked.
cd "$HERE"
rm -rf gen
for role in device host; do
  cfg=link.yaml; [ $role = host ] && cfg=link.host.yaml
  mkdir -p gen/$role
  protoc --plugin=protoc-gen-link="$PLUGIN" -I "$PROTO" -I "$INC1" -I "$INC2" --link_out=gen/$role \
    --link_opt=target=cpp,config=$cfg,lock=link.lock,lock_mode=check,api=service,role=$role,c_include=blink/v1/blink.proto=blink.codec.hpp \
    "$PROTO/blink/v1/blink.proto"
done

# 3. nanopb's output for the payload code. blink.options is by hand (nanopb does not read buf.validate); the imports that only carry options are excluded.
printf '#!/bin/sh\nexec "%s" -B -c '"'"'import sys; sys.path.insert(0,"%s/generator"); from nanopb_generator import main_plugin; main_plugin()'"'"'\n' "$PY" "$NANOPB" > "$SCRATCH/protoc-gen-nanopb"
chmod +x "$SCRATCH/protoc-gen-nanopb"
mkdir -p gen/nanopb
PYTHONDONTWRITEBYTECODE=1 protoc --plugin=protoc-gen-nanopb="$SCRATCH/protoc-gen-nanopb" -I "$PROTO" -I "$INC1" -I "$INC2" \
  "--nanopb_out=-f $HERE/blink.options -x buf/validate/validate.proto -x google/api/annotations.proto -x google/api/client.proto -x google/api/field_behavior.proto -x google/api/resource.proto:gen/nanopb" \
  "$PROTO/blink/v1/blink.proto" 2> "$SCRATCH/nanopb.err"   # a failure stops the script here
grep -v 'Breaking circular dependency' "$SCRATCH/nanopb.err" >&2 || true  # nanopb talks about buf/validate's own messages, which are excluded
ls gen/device gen/host gen/nanopb/blink/v1
