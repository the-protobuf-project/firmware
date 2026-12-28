//! The files of the owner that `fw new` writes, from tool/template/project/.

use crate::template::fill;
use protoc_gen_firmware::framework::ARDUINO;

/// The rules of the standard service, which every link.yaml has: the file of the repository, without its first comment.
const RULES: &str = include_str!("../../proto/link.yaml");

/// What the command line asked for.
pub struct Wish<'a> {
    /// The name of the project.
    pub name: &'a str,
    /// c or cpp.
    pub language: &'a str,
    /// esp-idf or arduino.
    pub framework: &'a str,
    /// True when the project has a gateway from the start.
    pub gateway: bool,
}

/// my_lamp gives MyLamp: the name of the service.
fn camel(name: &str) -> String {
    name.split('_').map(capital).collect()
}

/// The word with a capital first letter.
fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The files of the owner: the path in the project, and the text.
pub fn files(w: &Wish) -> Vec<(String, String)> {
    let (n, c, arduino) = (w.name, w.language == "c", w.framework == ARDUINO);
    let title: String = capital(&n.replace('_', " ")).chars().take(29).collect();
    let app = if c { "app/app.c" } else { "app/app.hpp" };
    let switch = if c {
        "`tpp_fw_use_bluetooth(true)`"
    } else {
        "`use_bluetooth(true)`"
    };
    let words = [
        ("NAME", n.to_owned()),
        ("CAMEL", camel(n)),
        ("BASE", capital(n)),
        ("HOST", n.replace('_', "-")),
        ("TITLE", title.trim_end().to_owned()),
        ("LANGUAGE", w.language.to_owned()),
        ("BOARD", "esp32s3".to_owned()),
        ("FRAMEWORK", w.framework.to_owned()),
        (
            "GATEWAY",
            if w.gateway {
                "gateway: true"
            } else {
                "# gateway: true"
            }
            .to_owned(),
        ),
        ("APPFILE", app.to_owned()),
        ("SWITCHCALL", switch.to_owned()),
    ];
    let rules = RULES.find("version:").map_or(RULES, |i| &RULES[i..]);
    let link = format!(
        "# Link rules of {n}. You own this file; its keys are Link's (link/docs/generator.md 2.4). A link has one link.yaml, so the rules of the standard service are here.\n{}\n# Keep \"table:\" the last block: fw generate cuts the file there for the host's copy.\ntable:\n  name: {n}\n",
        rules.trim_end()
    );
    let yaml = include_str!("../template/project/firmware.yaml");
    let mut out = vec![
        (
            format!("proto/{n}/v1/{n}.proto"),
            include_str!("../template/project/project.proto").to_owned(),
        ),
        (
            app.into(),
            if c {
                include_str!("../template/project/app.c")
            } else {
                include_str!("../template/project/app.hpp")
            }
            .to_owned(),
        ),
        ("link.yaml".into(), link),
        (
            ".gitignore".into(),
            include_str!("../template/project/gitignore").to_owned(),
        ),
    ];
    if arduino {
        let line = "  framework: @FRAMEWORK@\n";
        let more = format!("{line}  transports: [serial]   # Link on UART0 (GPIO 43 and 44)\n");
        let yaml = yaml.replace(line, &more).replace("# How Link reaches the device, its name and its build options are in config/, not here.\n", "");
        out.push(("firmware.yaml".into(), yaml));
        out.push((
            "README.md".into(),
            include_str!("../template/project/README.arduino.md").to_owned(),
        ));
    } else {
        out.push(("firmware.yaml".into(), yaml.to_owned()));
        for (path, text) in [
            ("README.md", include_str!("../template/project/README.md")),
            (
                "config/usb.ini",
                include_str!("../template/project/config/usb.ini"),
            ),
            (
                "config/encryption.ini",
                include_str!("../template/project/config/encryption.ini"),
            ),
            (
                "config/bluetooth.ini",
                include_str!("../template/project/config/bluetooth.ini"),
            ),
            (
                "config/device.ini",
                include_str!("../template/project/config/device.ini"),
            ),
        ] {
            out.push((path.into(), text.to_owned()));
        }
        out.push((
            format!("test/{n}_test.cpp"),
            include_str!("../template/project/test.cpp").to_owned(),
        ));
    }
    out.into_iter()
        .map(|(path, text)| (path, fill(&text, &words)))
        .collect()
}
