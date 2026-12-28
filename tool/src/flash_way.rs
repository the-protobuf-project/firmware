//! The two ways to build an image that `fw flash` knows: ESP-IDF, with its own
//! CMake, and Arduino, with arduino-cli. The stages around them (find, compare,
//! save, ask) are the same, and so is the write, with esptool.

use crate::arduino_call::{ARDUINO_NEEDS, Arduino};
use crate::arduino_image::Image;
use crate::args::Args;
use crate::build_idf::{ENTRY, entry};
use crate::call::Call;
use crate::esptool::Esptool;
use crate::find::{Where, find};
use crate::fsx::R;
use crate::idf_env::{ENTRY_NEEDS, IDF_NEEDS, Idf, IdfVerb, defines};
use crate::variant::Variant;
use protoc_gen_firmware::framework::ARDUINO;
use std::path::{Path, PathBuf};

/// How the image of the project is built and written.
pub enum Way {
    /// ESP-IDF, and the -D variables for the project's entry.
    Idf(Idf, Vec<String>),
    /// Arduino.
    Arduino(Box<Arduino>),
}

/// True when the firmware file of the command names the framework arduino. A file that cannot be read is reported later, by the stage that needs it.
pub fn is_arduino(a: &Args, project: &Path) -> bool {
    let name = Variant::of(a).map_or(String::new(), |v| v.file());
    std::fs::read_to_string(project.join(&name)).is_ok_and(|text| {
        protoc_gen_firmware::read::read(&name, &text)
            .is_ok_and(|w| w.build.framework.value == ARDUINO)
    })
}

impl Way {
    /// Finds the tools of the project's framework, and esptool.
    pub fn find(a: &Args, w: &Where, project: &Path) -> R<(Way, Esptool)> {
        if is_arduino(a, project) {
            let tools = find(&[ARDUINO_NEEDS, &["esptool"]].concat(), &a.flags, w)?;
            let arduino = Arduino::from(&tools, "esp32s3")?;
            let own = tools.get("arduino-esptool").map(|d| d.join("esptool"));
            let data = tools
                .need("arduino-data")?
                .join("packages/esp32/tools/esptool_py");
            let program = tools
                .get("esptool")
                .map(Path::to_path_buf)
                .or(own)
                .or_else(|| crate::arduino_core::installed(&data).map(|d| d.join("esptool")))
                .ok_or("fw: esptool is missing: the vendor program that reads and writes the board. Set TPP_ESPTOOL or pass --esptool PATH.")?;
            return Ok((
                Way::Arduino(Box::new(arduino)),
                Esptool::program(program, project),
            ));
        }
        let ids: Vec<&str> = [IDF_NEEDS, ENTRY_NEEDS].concat();
        let tools = find(&ids, &a.flags, w)?;
        let idf = Idf::from(&tools)?;
        let et = Esptool::locate(&tools, &idf, project)?;
        let mut defines = defines(&tools);
        Variant::of(a)?.define(&mut defines);
        Ok((Way::Idf(idf, defines), et))
    }

    /// The calls of stage 1, the build with the image.
    pub fn build_calls(&self, project: &Path, name: &str, out: &Path, a: &Args) -> R<Vec<Call>> {
        Ok(match self {
            Way::Idf(idf, defines) => {
                let e = esp_entry(project);
                let defaults = Variant::of(a)?.defaults(&e, a.release);
                vec![
                    idf.configure(&e, out, &defaults, defines),
                    idf.build(&e, out, "all"),
                ]
            }
            Way::Arduino(a) => vec![a.call(name, out, false)],
        })
    }

    /// The image that the build of the project `name` left in `out`: its files with their places, checked.
    pub fn parts(&self, name: &str, out: &Path) -> R<Image> {
        match self {
            Way::Idf(..) => crate::idf_image::read(out),
            Way::Arduino(_) => Image::read(&out.join("out"), name),
        }
    }

    /// The call of idf.py that shows the console; None for Arduino, which has no such call in fw.
    pub fn monitor(&self, project: &Path, out: &Path, port: &str) -> Option<Call> {
        match self {
            Way::Idf(idf, _) => Some(idf.idf_py(IdfVerb::Monitor, &esp_entry(project), out, port)),
            Way::Arduino(_) => None,
        }
    }
}

/// The folder of the project's ESP-IDF entry, there or not.
fn esp_entry(project: &Path) -> PathBuf {
    entry(project).unwrap_or_else(|_| project.join(ENTRY))
}

/// Why `fw watch` does not run for an Arduino build, and what a person does instead.
pub const NO_WATCH: &str = "fw: fw watch does not show the console of an Arduino build yet. The console (Serial) is on the USB port of the chip itself: open that port in the Serial Monitor of the Arduino IDE. The other port, UART0, carries Link and shows no text.";
