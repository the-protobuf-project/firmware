//! The image that a build of ESP-IDF leaves: `flash_args` in the build folder, held
//! against the partition table, the chip and the flash size of the same build.

use crate::arduino_image::{Image, Names, bad};
use crate::buildinfo::{BuildInfo, json_field, size_text};
use crate::fsx::{R, io};
use crate::partitions::{FACTORY, OTA_0};
use std::fs;
use std::path::Path;

/// The one chip whose image fw writes.
pub const CHIP: &str = "esp32s3";

/// Reads and checks the image in the build folder. The application has the name of the CMake project, which need not be that of firmware.yaml.
pub fn read(out: &Path) -> R<Image> {
    let info = BuildInfo::read(out)?;
    if info.chip != CHIP {
        let why = format!("the build is for the chip `{}`, not {CHIP}", info.chip);
        return Err(bad(out, &why));
    }
    let image = Image::open(out)?;
    if image.flash() != Some(info.flash_size) {
        let why = format!(
            "its flash size is {}, and the build is for {}",
            image.size,
            size_text(info.flash_size)
        );
        return Err(bad(out, &why));
    }
    let desc = out.join("project_description.json");
    let text = io("read", &desc, fs::read_to_string(&desc))?;
    let app = json_field(&text, "project_name")
        .ok_or_else(|| format!("fw: `{}` has no project_name.", desc.display()))?;
    image.exact(
        out,
        Names {
            boot: "bootloader/bootloader.bin".into(),
            table: "partition_table/partition-table.bin".into(),
            note: "ota_data_initial.bin".into(),
            always: false,
            app: format!("{app}.bin"),
            slots: [FACTORY, OTA_0],
        },
    )
}
