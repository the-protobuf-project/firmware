//! What the ini files of config/ and firmware.yaml say against each other. Each
//! fact has one place, so a second place is refused, with its file and line.

use crate::config::Config;
use crate::error::{Error, Loc};
use crate::framework::ESP_IDF;
use crate::model::Wiring;

/// Refuses what the files say against each other.
pub(crate) fn agree(c: &Config) -> Result<(), Error> {
    let (port, console) = (c.at("usb", "port"), c.at("device", "console"));
    if c.get("bluetooth", "enabled") != "yes" && port.value == console.value {
        return Err(Error::BadValue {
            at: console.at.clone(),
            path: "[device] console".into(),
            want: format!(
                "another place than Link's, or none: {} says port = {}, and the text of the console would be mixed with Link's bytes",
                port.at, port.value
            ),
            got: console.value.clone(),
        });
    }
    Ok(())
}

/// Why build.transports is refused in a project with config/.
pub(crate) const NOT_HERE: &str =
    "left out: config/usb.ini and config/bluetooth.ini say how Link reaches the device";

/// Refuses what firmware.yaml says and a project with config/ cannot have. find is the place of a find: block.
pub(crate) fn fits(w: &Wiring, find: Option<Loc>) -> Result<(), Error> {
    if w.config.is_none() {
        return Ok(());
    }
    let bad = |at: &Loc, path: &str, want: &str, got: &str| {
        Err(Error::BadValue {
            at: at.clone(),
            path: path.into(),
            want: want.into(),
            got: got.into(),
        })
    };
    let (board, framework) = (&w.build.board, &w.build.framework);
    if framework.value != ESP_IDF {
        let want = "esp-idf in a project with the folder config/: its build files are for PlatformIO with ESP-IDF";
        return bad(&framework.at, "build.framework", want, &framework.value);
    }
    if board.value != "esp32s3" {
        let want = "esp32s3 in a project with the folder config/ (it is the one board so far)";
        return bad(&board.at, "build.board", want, &board.value);
    }
    if let Some(at) = find {
        let want = "left out: config/device.ini has the name that phones see";
        return bad(&at, "find", want, "a block of keys");
    }
    Ok(())
}
