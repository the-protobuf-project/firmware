//! What the fake programs know of the flash: the fake cmake, which leaves an image
//! with a partition table, and the flash of a fake board with a table and an nvs.

use crate::fakes::Fx;
use std::fs;

/// A fake cmake: logs, then makes the files a configure and a build leave.
pub const CMAKE: &str = "#!/bin/sh
echo \"cmake $* | IDF_PATH=$IDF_PATH PIP_NO_INDEX=$PIP_NO_INDEX IDF_COMPONENT_MANAGER=$IDF_COMPONENT_MANAGER PLATFORMIO_OFFLINE=$PLATFORMIO_OFFLINE\" >> LOG
D=$(dirname \"$0\")
if [ \"$1\" = --build ]; then
  : > \"$2/blink.elf\"; [ \"$4\" = all ] || exit 0
  mkdir -p \"$2/bootloader\" \"$2/partition_table\"
  echo x > \"$2/bootloader/bootloader.bin\"; echo x > \"$2/blink.bin\"
  cp \"$D/table.bin\" \"$2/partition_table/partition-table.bin\"
  printf -- '--flash-mode dio --flash-freq 80m --flash-size 8MB\\n0x0 bootloader/bootloader.bin\\n0x8000 partition_table/partition-table.bin\\n0x10000 blink.bin\\n' > \"$2/flash_args\"
  exit 0
fi
while [ $# -gt 0 ]; do [ \"$1\" = -B ] && out=$2; shift; done
mkdir -p \"$out\"
printf 'CONFIG_IDF_TARGET=\"esp32s3\"\\nCONFIG_ESPTOOLPY_FLASHSIZE=\"%s\"\\n' \"$(cat $D/flashsize)\" > \"$out/sdkconfig\"
printf '{\\n  \"project_name\": \"blink\",\\n  \"target\": \"esp32s3\"\\n}\\n' > \"$out/project_description.json\"
";

/// A row of a partition table: type, subtype, place, size, name.
pub type Row = (u8, u8, u32, u32, &'static str);

/// The default table of ESP-IDF: nvs to 0xefff.
pub const IDF: &[Row] = &[
    (1, 2, 0x9000, 0x6000, "nvs"),
    (1, 1, 0xF000, 0x1000, "phy_init"),
    (0, 0, 0x1_0000, 0x10_0000, "factory"),
];

/// The default table of the Arduino core: nvs to 0xdfff, then otadata.
pub const ARDUINO: &[Row] = &[
    (1, 2, 0x9000, 0x5000, "nvs"),
    (1, 0, 0xE000, 0x2000, "otadata"),
    (0, 0x10, 0x1_0000, 0x14_0000, "app0"),
    (0, 0x11, 0x15_0000, 0x14_0000, "app1"),
];

/// The bytes of a table, with the checksum row that gen_esp32part writes (its value is made up).
pub fn table(rows: &[Row]) -> Vec<u8> {
    let mut b = Vec::new();
    for (kind, sub, at, size, name) in rows {
        b.extend([0xAA, 0x50, *kind, *sub]);
        b.extend(at.to_le_bytes());
        b.extend(size.to_le_bytes());
        let mut label = name.as_bytes().to_vec();
        label.resize(20, 0);
        b.extend(label);
    }
    b.extend([0xEB, 0xEB]);
    b.resize(b.len() + 14, 0xFF);
    b.resize(b.len() + 16, 7);
    b.resize(crate::partitions::LEN, 0xFF);
    b
}

/// The 8MB flash of a board with this table; the first nvs holds something when `owned`.
pub fn flash_of(rows: &[Row], owned: bool) -> Vec<u8> {
    let mut f = vec![0xFF; 8 << 20];
    f[0..4].fill(1);
    f[0x8000..0x8000 + crate::partitions::LEN].copy_from_slice(&table(rows));
    if let Some(n) = rows.iter().find(|r| (r.0, r.1) == (1, 2) && owned) {
        f[n.2 as usize] = 0xFE;
    }
    f
}

/// Gives the fake board this flash.
pub fn board(fx: &Fx, flash: &[u8]) {
    fs::write(fx.bin.join("flash.bin"), flash).expect("the flash of the board");
}
