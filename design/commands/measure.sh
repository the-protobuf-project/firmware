#!/bin/bash
# Compiles the sketches for Cortex-M33 and for this computer, prints every size, runs the host tests and the worst-case test.
# Run gen.sh first. Writes only under $OUT (default: under TMPDIR). Never touches a board.
# Needs: NANOPB, RUNTIME_CPP (runtime-cpp at ae96e81, for tpp/link.hpp), ZEPHYR_GCC (the prefix of the Zephyr SDK 1.0.1 GCC,
# e.g. .../gnu/arm-zephyr-eabi/bin/arm-zephyr-eabi), OUT.
set -eu
: "${NANOPB:?}" "${RUNTIME_CPP:?}" "${ZEPHYR_GCC:?}"
here=$(cd "$(dirname "$0")" && pwd); SK=$here/sketch; Z=$ZEPHYR_GCC
OUT=${OUT:-${TMPDIR:-/tmp}/commands-out}; RT=$RUNTIME_CPP
cxx="-std=c++20 -fno-exceptions -fno-rtti -Os -ffunction-sections -fdata-sections"
mkdir -p "$OUT"
cat > "$OUT/link.ld" <<EOF
MEMORY { ROM (rx) : ORIGIN = 0x10000000, LENGTH = 1M  RAM (rw) : ORIGIN = 0x20000000, LENGTH = 256K }
SECTIONS {
 .text : { *(.text .text.* .rodata .rodata.* .ARM.extab* .ARM.exidx*) } > ROM
 .data : { *(.data .data.*) } > RAM
 .bss : { *(.bss .bss.* COMMON) } > RAM
 /DISCARD/ : { *(.comment .note* .ARM.attributes) }
}
EOF
for f in a b c; do
  g=$here/gen/$f/nanopb; srcs="$(find $g -name '*.nb.c') $NANOPB/pb_common.c $NANOPB/pb_decode.c $NANOPB/pb_encode.c"
  inc="-I$SK -I$SK/$f -I$here/gen/$f/link -I$g -I$NANOPB -I$RT -I$RT/link/include"
  # Cortex-M33, GCC 14.3 of the Zephyr SDK, -Os, linked from the registration function only
  o=$OUT/arm/$f; rm -rf $o; mkdir -p $o
  for s in $srcs; do $Z-gcc -mcpu=cortex-m33 -mthumb -mfloat-abi=soft -Os -ffunction-sections -fdata-sections -I$g -I$NANOPB -c $s -o $o/$(basename $s).o; done
  $Z-g++ -mcpu=cortex-m33 -mthumb -mfloat-abi=soft $cxx -Wall -Wextra $inc -c $SK/$f/dispatch.cpp -o $o/dispatch.o
  sym=$($Z-nm $o/dispatch.o | grep "form_${f}_serve" | grep " T " | awk '{print $3}')
  (cd $o && $Z-ld -T $OUT/link.ld --gc-sections --unresolved-symbols=ignore-all -u $sym -e $sym *.o -o linked.elf -Map linked.map)
  echo "ARM_LINKED $f: $($Z-size $o/linked.elf | tail -1 | awk '{print $1}') (text incl. rodata, reachable from the registration)"
  echo "ARM_OBJ $f: nanopb tables $($Z-size $o/*.nb.c.o | awk 'NR>1{s+=$1+$2}END{print s}'), dispatch.o $($Z-size $o/dispatch.o | awk 'NR>1{print $1+$2}'), nanopb runtime objects $($Z-size $o/pb_*.o | awk 'NR>1{s+=$1+$2}END{print s}')"
  # this computer (Apple clang), -Os, dead-stripped
  m=$OUT/mac/$f; rm -rf $m; mkdir -p $m
  for s in $srcs; do clang -Os -I$g -I$NANOPB -c $s -o $m/$(basename $s).o; done
  clang++ $cxx -Wall -Wextra $inc -c $SK/$f/dispatch.cpp -o $m/dispatch.o
  (cd $m && clang++ -dynamiclib -Wl,-dead_strip -Wl,-exported_symbol,_$sym -Wl,-undefined,dynamic_lookup *.o -o linked)
  echo "MAC_LINKED $f: $(size -m $m/linked | awk '/Section __(text|const|cstring):/{s+=$3}END{print s}') (__text+__const+__cstring)"
done
# sizeof of the payload structs on Cortex-M33: an array char sz[sizeof(T)], read with nm -S.
sizes() { # FORM TYPE...
  local f=$1; shift; local c=$OUT/arm/$f/sz.cpp; local o=$OUT/arm/$f/sz.o
  { echo "#include \"commands/$f/v1/device.nb.h\""; [ $f = c ] && echo '#include "commands/c/v1/commands.nb.h"'
    for t in "$@"; do echo "extern const char sz_$t[sizeof(commands_${f}_v1_$t)]; const char sz_$t[sizeof(commands_${f}_v1_$t)] = {0};"; done; } > $c
  $Z-g++ -mcpu=cortex-m33 -mthumb -mfloat-abi=soft -std=c++20 -I$here/gen/$f/nanopb -I$NANOPB -c $c -o $o
  echo "SIZEOF_ARM $f: $($Z-nm -S $o | while read -r a s t n; do printf '%s=%d ' "${n#sz_}" "0x$s"; done)"
}
sizes a ExecuteCommandRequest ExecuteCommandResponse
sizes b ExecuteCommandRequest ExecuteCommandResponse
sizes c GetInfoRequest ReadPinRequest WritePinRequest RestartRequest GetCapabilitiesRequest ExecuteBatchRequest Info ReadPinResponse Capabilities ExecuteBatchResponse
# Host test of the dispatch (same requests in every form) and the worst-case test. Neither uses the Link core.
# sizeof of the largest request and reply struct on Cortex-M33: an array char sz[sizeof(T)] read with nm -S.
for n in 1 2 3; do
  f=$(echo abc | cut -c$n); g=$here/gen/$f/nanopb; t=$OUT/test$n; rm -rf $t; mkdir -p $t
  for s in $(find $g -name '*.nb.c') $NANOPB/pb_common.c $NANOPB/pb_decode.c $NANOPB/pb_encode.c; do clang -Os -I$g -I$NANOPB -c $s -o $t/$(basename $s).o; done
  inc="-I$SK -I$SK/$f -I$here/gen/$f/link -I$g -I$NANOPB -I$RT -I$RT/link/include"
  clang++ -std=c++20 -fno-exceptions -fno-rtti -Os -Wall -Wextra -DFORM=$n $inc $here/test/main.cpp $t/*.o -o $t/main
  echo "== host test form $f"; $t/main
  max=$(sed -n 's/.*kMaxMessage = \([0-9]*\);.*/\1/p' $here/gen/$f/link/link.table.hpp)
  clang++ -std=c++20 -fno-exceptions -fno-rtti -O1 -Wall -Wextra -DFORM=$n -DLINK_BOUND=$max -I$g -I$NANOPB $here/test/worst.cpp $t/*.o -o $t/worst
  echo "== worst case form $f"; $t/worst $t/worst.bin
done
# B as it was before the fix (run "gen.sh before" first): the same test, to show the 381.
g=$OUT/before-b/nanopb
if [ -d "$g" ]; then
  t=$OUT/test-before; rm -rf $t; mkdir -p $t
  for s in $(find $g -name '*.nb.c') $NANOPB/pb_common.c $NANOPB/pb_decode.c $NANOPB/pb_encode.c; do clang -Os -I$g -I$NANOPB -c $s -o $t/$(basename $s).o; done
  max=$(sed -n 's/.*kMaxMessage = \([0-9]*\);.*/\1/p' $OUT/before-b/link/link.table.hpp)
  clang++ -std=c++20 -fno-exceptions -fno-rtti -O1 -Wall -Wextra -DFORM=2 -DBEFORE=1 -DLINK_BOUND=$max -I$g -I$NANOPB $here/test/worst.cpp $t/*.o -o $t/worst
  echo "== worst case form b, before the fix"; $t/worst
fi
