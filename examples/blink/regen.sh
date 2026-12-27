#!/bin/sh
# regen.sh: every step that makes gen/ (and, once, link.lock) of this project. TEMPORARY: the command "fw" will replace this script (docs/design/folders-build-flash.md, C).
# Steps: 1 unpack the standard protos into gen/protos; 2 Link's plugin for the device (target cpp+nanopb+contract, api=service, role=device) into gen/link;
# 3 Link's plugin for the host, for tests (target cpp, role=host) into gen/test; 4 nanopb's generator for blink.proto into gen/nanopb. Run it from anywhere.
# Everything in gen/ except gen/firmware is deleted and written again. link.lock is only read, and checked (lock_mode=check), unless REGEN_LOCK=update (see below).
# Nothing is downloaded or installed. The plugin and nanopb's Python are found by the variables below; a missing one stops the script with its name.
#
# Environment (no path is written in this file):
#   TPP_PROTOC_GEN_LINK  a built protoc-gen-link (build: cargo build --release --offline in link/plugin, with CARGO_TARGET_DIR set outside the sources)
#   TPP_NANOPB_DIR       a nanopb checkout (0.4.9.3): its generator/ folder holds nanopb_generator.py
#   TPP_PYTHON           a Python that already has the protobuf module (nanopb's generator is Python)
#   TPP_INC_GOOGLE       a folder that holds google/api/ and google/rpc/
#   TPP_INC_BUF          a folder that holds buf/validate/validate.proto
#   TPP_FW_PROTO         the standard protos: the proto/ folder of the firmware repository (default: ../../proto from this file)
#   TPP_SCRATCH          a folder for the nanopb wrapper and its messages (default: tpp-regen-blink in TMPDIR, or /tmp)
#   REGEN_LOCK           "check" (default): link.lock must be right as it is. "update": the first run, or after a new method; the lock starts
#                        from link.lock, or from the standard lock (TPP_FW_PROTO/link.lock) when there is none, and link.lock is rewritten.
# Needs: protoc, sh, cmp, cp, find, sed, grep, mkdir, rm.
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
SCRATCH=${TPP_SCRATCH:-${TMPDIR:-/tmp}/tpp-regen-blink}
MODE=${REGEN_LOCK:-check}
FWPROTO=${TPP_FW_PROTO:-$HERE/../../proto}

# need NAME WHAT: stops with a clear message when the variable NAME is not set.
need() {
  eval "val=\${$1:-}"
  [ -n "$val" ] || { echo "regen.sh: set $1 ($2)" >&2; exit 2; }
}
need TPP_PROTOC_GEN_LINK "a built protoc-gen-link"
need TPP_NANOPB_DIR "a nanopb checkout"
need TPP_PYTHON "a Python with the protobuf module"
need TPP_INC_GOOGLE "a folder with google/api and google/rpc"
need TPP_INC_BUF "a folder with buf/validate"
[ -x "$TPP_PROTOC_GEN_LINK" ] || { echo "regen.sh: TPP_PROTOC_GEN_LINK is not an executable file" >&2; exit 2; }
[ -f "$TPP_NANOPB_DIR/generator/nanopb_generator.py" ] || { echo "regen.sh: TPP_NANOPB_DIR has no generator/nanopb_generator.py" >&2; exit 2; }
[ -x "$TPP_PYTHON" ] || { echo "regen.sh: TPP_PYTHON is not an executable file" >&2; exit 2; }
[ -f "$TPP_INC_GOOGLE/google/api/annotations.proto" ] || { echo "regen.sh: TPP_INC_GOOGLE has no google/api/annotations.proto" >&2; exit 2; }
[ -f "$TPP_INC_GOOGLE/google/rpc/code.proto" ] || { echo "regen.sh: TPP_INC_GOOGLE has no google/rpc/code.proto" >&2; exit 2; }
[ -f "$TPP_INC_BUF/buf/validate/validate.proto" ] || { echo "regen.sh: TPP_INC_BUF has no buf/validate/validate.proto" >&2; exit 2; }
[ -f "$FWPROTO/tpp/firmware/v1/device.proto" ] || { echo "regen.sh: TPP_FW_PROTO has no tpp/firmware/v1/device.proto" >&2; exit 2; }
command -v protoc >/dev/null 2>&1 || { echo "regen.sh: protoc is not on PATH" >&2; exit 2; }
case "$MODE" in check|update) ;; *) echo "regen.sh: REGEN_LOCK must be check or update, not $MODE" >&2; exit 2;; esac

cd "$HERE"
mkdir -p "$SCRATCH"
grep -q 'tpp.firmware.v1.Device.PublishEvent' link.yaml || { echo "regen.sh: link.yaml lacks the rule of the standard service (see proto/link.yaml of the firmware repository)" >&2; exit 2; }

# The lock the plugin reads. In check mode it is link.lock itself. In update mode it is a copy, and the new lock is copied back at the end.
if [ "$MODE" = update ]; then
  LOCKIN="$SCRATCH/link.lock.in"
  if [ -f link.lock ]; then cp link.lock "$LOCKIN"; else cp "$FWPROTO/link.lock" "$LOCKIN"; fi
else
  [ -f link.lock ] || { echo "regen.sh: no link.lock; run with REGEN_LOCK=update once" >&2; exit 2; }
  LOCKIN=link.lock
fi

# 1. The standard protos, unpacked: one include path for protoc, kiln and an editor. They are the firmware repository's files, byte for byte.
# Everything in gen/ goes except gen/firmware, which protoc-gen-firmware will write and which is written by hand until then (fw generate makes it too).
mkdir -p gen
find gen -mindepth 1 -maxdepth 1 ! -name firmware -exec rm -rf {} +
mkdir -p gen/protos/tpp/firmware/v1
cp "$FWPROTO"/tpp/firmware/v1/*.proto gen/protos/tpp/firmware/v1/
STD=$(cd gen/protos && find tpp -name '*.proto' | sort)
INC="-I proto -I gen/protos -I $TPP_INC_GOOGLE -I $TPP_INC_BUF"

# 2. Link's plugin, role=device: the table unit, the services (Blink and the standard Device), the contract and the nanopb options. Both services are
# in ONE run, so the standard rows come first (32, 33) and Blink's rows follow (34, 35). The lock is checked (or updated, see above).
mkdir -p gen/link
# shellcheck disable=SC2086
protoc --plugin=protoc-gen-link="$TPP_PROTOC_GEN_LINK" $INC --link_out=gen/link \
  --link_opt="target=cpp+nanopb+contract,config=link.yaml,lock=$LOCKIN,lock_mode=$MODE,api=service,role=device" \
  blink/v1/blink.proto $STD
# The plugin writes its own copy of the lock when it updates it (and may in check mode). It is the project's link.lock (updated) or must equal it
# (checked); it is not kept in gen/.
if [ "$MODE" = update ]; then
  [ -f gen/link/link.lock ] || { echo "regen.sh: the plugin wrote no link.lock" >&2; exit 1; }
  cp gen/link/link.lock link.lock
fi
if [ -f gen/link/link.lock ]; then cmp gen/link/link.lock link.lock; rm gen/link/link.lock; fi

# 3. Link's plugin, role=host, for the tests that talk to the device on a computer. The same table with other names, so that device and host can be
# in one program (generator.md 12.13). The file is made from link.yaml: everything before "table:", then the host's names. Always checked.
mkdir -p gen/test
{
  sed '/^table:/,$d' link.yaml
  cat <<'EOF'
# GENERATED by regen.sh from link.yaml: the same rules, other names, so that device and host fit in one program.
services:
  - match: "blink.v1.Blink"
    cpp_namespace: blink::v1::host_link
    file_stem: blink/v1/BlinkHost
  - match: "tpp.firmware.v1.Device"
    cpp_namespace: tpp::firmware::v1::host_link
    file_stem: tpp/firmware/v1/DeviceHost
table:
  name: blink_host
EOF
} > gen/test/link.host.yaml
# shellcheck disable=SC2086
protoc --plugin=protoc-gen-link="$TPP_PROTOC_GEN_LINK" $INC --link_out=gen/test \
  --link_opt="target=cpp,config=gen/test/link.host.yaml,lock=link.lock,lock_mode=check,api=service,role=host" \
  blink/v1/blink.proto $STD
if [ -f gen/test/link.lock ]; then cmp gen/test/link.lock link.lock; rm gen/test/link.lock; fi

# 4. nanopb: the C structs of blink.proto only. The standard messages are NOT generated here: they are the same in every project and live in the
# device library. Link wrote the .options files (gen/link/**/*.options), so there is none by hand. The imports that only carry options are excluded (-x).
printf '#!/bin/sh\nexec "%s" -B -c '"'"'import sys; sys.path.insert(0,"%s/generator"); from nanopb_generator import main_plugin; main_plugin()'"'"'\n' \
  "$TPP_PYTHON" "$TPP_NANOPB_DIR" > "$SCRATCH/protoc-gen-nanopb"
chmod +x "$SCRATCH/protoc-gen-nanopb"
mkdir -p gen/nanopb
# shellcheck disable=SC2086
PYTHONDONTWRITEBYTECODE=1 protoc --plugin=protoc-gen-nanopb="$SCRATCH/protoc-gen-nanopb" $INC \
  "--nanopb_out=-I$HERE/gen/link -x buf/validate/validate.proto -x google/api/annotations.proto -x google/api/client.proto -x google/api/field_behavior.proto -x google/api/resource.proto:gen/nanopb" \
  blink/v1/blink.proto 2> "$SCRATCH/nanopb.err"   # a failure stops the script here
grep -v 'Breaking circular dependency' "$SCRATCH/nanopb.err" >&2 || true   # nanopb talks about buf/validate's own messages, which are excluded
find gen -type f | sort
