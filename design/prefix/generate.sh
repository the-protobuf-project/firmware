#!/bin/sh
# generate.sh: repeats every step that makes locks/ and gen/: protoc-gen-link (the locks first, then five worlds), then nanopb. Run it from anywhere.
# Needs: cargo, protoc, a Python that already has the protobuf module. Nothing is downloaded or installed (cargo runs offline).
# Usage: generate.sh [SCRATCH]   SCRATCH holds the plugin build and a nanopb wrapper (default: /tmp/tpp-fw-prefix).
# Environment: TPP_LINK_SRC (the link repository: its plugin/ folder), TPP_EMBEDDED (embedded/: .toolchains lives there), TPP_PYTHON.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
SCRATCH=${1:-/tmp/tpp-fw-prefix}
LINK=${TPP_LINK_SRC:-$HERE/../../../link}
EMBEDDED=${TPP_EMBEDDED:-$HERE/../../..}
NANOPB=${TPP_NANOPB_DIR:-$EMBEDDED/.toolchains/nanopb}
PY=${TPP_PYTHON:-$EMBEDDED/.toolchains/nanopb-venv/bin/python}
mkdir -p "$SCRATCH"

CARGO_TARGET_DIR="$SCRATCH/target" cargo build --release --offline --locked --manifest-path "$LINK/plugin/Cargo.toml"
PLUGIN="$SCRATCH/target/release/protoc-gen-link"
cd "$HERE"
GENERAL=proto/tpp/general/v1/general.proto; NEWER=proto/newer/tpp/general/v1/general.proto
PARKING=proto/acme/parking/v1/parking.proto; OTHER=proto/acme/other/v1/other.proto

# plug OUTDIR ROLE CONFIG LOCK MODE ROOT FILES...: one run of the plugin. LOCK may be "-" (no lock). Prints the plugin's text; its exit code is the result.
plug() {
  out=$1; role=$2; cfg=$3; lock=$4; mode=$5; root=$6; shift 6
  rm -rf "$out"; mkdir -p "$out"
  gc=general.codec.hpp; [ "$root" = proto/newer ] && gc=general_newer.codec.hpp
  opt="target=cpp,config=$cfg,lock_mode=$mode,api=service,role=$role,c_include=tpp/general/v1/general.proto=$gc"
  opt="$opt,c_include=acme/parking/v1/parking.proto=parking.codec.hpp,c_include=acme/other/v1/other.proto=other.codec.hpp"
  [ "$lock" = - ] || opt="$opt,lock=$lock"
  protoc --plugin=protoc-gen-link="$PLUGIN" -I "$root" --link_out="$out" --link_opt="$opt" "$@"
}

# 1. The locks. general.link.lock holds only the general rows; the product and the other lock start from it and append.
mkdir -p locks
plug "$SCRATCH/l_general" device link/locks.yaml - update proto $GENERAL;                               cp "$SCRATCH/l_general/link.lock" locks/general.link.lock
plug "$SCRATCH/l_fresh" device link/locks.yaml - update proto $GENERAL $PARKING;                         cp "$SCRATCH/l_fresh/link.lock" locks/fresh-both.link.lock
plug "$SCRATCH/l_product" device link/locks.yaml locks/general.link.lock update proto $GENERAL $PARKING; cp "$SCRATCH/l_product/link.lock" locks/product.link.lock
plug "$SCRATCH/l_other" device link/locks.yaml locks/general.link.lock update proto $GENERAL $OTHER;     cp "$SCRATCH/l_other/link.lock" locks/other.link.lock
# The newer general proto changes no row: the general lock passes the check unchanged.
plug "$SCRATCH/l_newer" device link/locks.yaml locks/general.link.lock check proto/newer $NEWER
echo "the newer general proto passed the check against the general lock: no row changed"
# A product run in CHECK mode against the general lock must fail (the lock is stale: the product rows are new). The text goes to locks/check-refused.txt.
if plug "$SCRATCH/l_refused" device link/locks.yaml locks/general.link.lock check proto $GENERAL $PARKING 2> locks/check-refused.txt; then
  echo "FAIL: check mode accepted a stale lock"; exit 1
fi
cat locks/check-refused.txt

# 2. The code of the five worlds, each in check mode against its own lock.
rm -rf gen; mkdir -p gen
plug gen/dev device link/dev.yaml locks/product.link.lock check proto $GENERAL $PARKING
plug gen/hp  host   link/hp.yaml  locks/product.link.lock check proto $GENERAL $PARKING
plug gen/tg  host   link/tg.yaml  locks/general.link.lock check proto $GENERAL
plug gen/tn  host   link/tn.yaml  locks/general.link.lock check proto/newer $NEWER
plug gen/to  host   link/to.yaml  locks/other.link.lock   check proto $GENERAL $OTHER
for w in dev hp tg tn to; do rm -f gen/$w/link.lock; done

# 3. nanopb: the older general, the product and the other service; the newer general with its own C prefix (nanopb only; the wire is the same).
printf '#!/bin/sh\nexec "%s" -B -c '"'"'import sys; sys.path.insert(0,"%s/generator"); from nanopb_generator import main_plugin; main_plugin()'"'"'\n' "$PY" "$NANOPB" > "$SCRATCH/protoc-gen-nanopb"
chmod +x "$SCRATCH/protoc-gen-nanopb"
mkdir -p gen/nanopb gen/nanopb_newer
PYTHONDONTWRITEBYTECODE=1 protoc --plugin=protoc-gen-nanopb="$SCRATCH/protoc-gen-nanopb" -I proto "--nanopb_out=gen/nanopb" $GENERAL $PARKING $OTHER
PYTHONDONTWRITEBYTECODE=1 protoc --plugin=protoc-gen-nanopb="$SCRATCH/protoc-gen-nanopb" -I proto/newer "--nanopb_out=-s package=\"tpp_general_newv1\":gen/nanopb_newer" $NEWER
ls gen/dev gen/hp gen/tg gen/tn gen/to gen/nanopb gen/nanopb_newer
