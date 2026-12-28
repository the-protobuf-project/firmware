//! Fake vendor programs for the tests of build, flash and watch: small shell
//! scripts written into a temporary folder. Each call is logged in one file, in
//! order, so a test can assert what ran. No real tool and no board is involved.

use crate::args::{Args, parse};
use crate::fsx::{Scratch, copy_tree};
use crate::testutil::{put, strings, temp};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A fake cmake: logs, then makes the files a configure and a build leave.
const CMAKE: &str = "#!/bin/sh
echo \"cmake $* | IDF_PATH=$IDF_PATH PIP_NO_INDEX=$PIP_NO_INDEX IDF_COMPONENT_MANAGER=$IDF_COMPONENT_MANAGER PLATFORMIO_OFFLINE=$PLATFORMIO_OFFLINE\" >> LOG
D=$(dirname \"$0\")
if [ \"$1\" = --build ]; then
  : > \"$2/blink.elf\"; [ \"$4\" = all ] && : > \"$2/blink.bin\"; exit 0
fi
while [ $# -gt 0 ]; do [ \"$1\" = -B ] && out=$2; shift; done
mkdir -p \"$out\"
printf 'CONFIG_IDF_TARGET=\"esp32s3\"\\nCONFIG_ESPTOOLPY_FLASHSIZE=\"%s\"\\n' \"$(cat $D/flashsize)\" > \"$out/sdkconfig\"
printf '{\\n  \"project_name\": \"blink\",\\n  \"target\": \"esp32s3\"\\n}\\n' > \"$out/project_description.json\"
";

/// A fake esptool: spelled by the version in version.txt, answers from files beside it.
const ESPTOOL: &str = "#!/bin/sh
D=$(dirname \"$0\")
echo \"esptool $*\" >> LOG
port=\"\"; args=\"\"
while [ $# -gt 0 ]; do
  case \"$1\" in --port) port=$2; shift 2;; -b|--chip) shift 2;; *) args=\"$args $1\"; shift;; esac
done
set -- $args
verb=$1; [ $# -gt 0 ] && shift
case \"$(tail -n 1 $D/version.txt)\" in
  4.*) bad=\"flash-id get-security-info read-flash read-mac write-flash\";;
  *) bad=\"flash_id get_security_info read_flash read_mac write_flash\";;
esac
for b in $bad; do [ \"$verb\" = \"$b\" ] && { echo \"invalid choice: $verb\" >&2; exit 2; }; done
case \"$verb\" in
  version) cat \"$D/version.txt\";;
  flash_id|flash-id|get_security_info|get-security-info|read_mac|read-mac)
    grep -qx -- \"$port\" \"$D/boards\" || { echo \"A fatal error occurred: Failed to connect to Espressif device\" >&2; exit 2; }
    case \"$verb\" in flash*) cat \"$D/flash_id.txt\";; get*) cat \"$D/security.txt\";; *) grep MAC \"$D/flash_id.txt\";; esac;;
  read_flash|read-flash)
    [ -f \"$D/readfail\" ] && { echo \"read failed\" >&2; exit 2; }
    n=$2; [ -f \"$D/readsize\" ] && n=$(cat \"$D/readsize\")
    head -c \"$n\" /dev/zero > \"$3\";;
  write_flash|write-flash) [ -f \"$D/writeok\" ];;
  *) echo \"unknown $verb\" >&2; exit 2;;
esac
";

/// A fake Python: logs its arguments (idf.py flash and monitor) and fails when asked.
const PYTHON: &str = "#!/bin/sh
echo \"python $*\" >> LOG
D=$(dirname \"$0\")
[ -f \"$D/writefail\" ] && { echo \"write failed\" >&2; exit 2; }
exit 0
";

/// A fake size tool.
const SIZE: &str = "#!/bin/sh
echo \"size $*\" >> LOG
printf '   text\\t   data\\t    bss\\n 1000\\t 200\\t 30\\tblink.elf\\n'
";

/// One test's world: fake tools, a project, a device folder and the log.
pub struct Fx {
    /// The temporary folder (removed on drop).
    pub root: Scratch,
    /// The project: a copy of blink with pin 2 and an ESP-IDF entry.
    pub project: PathBuf,
    /// The folder of the fake tools and their answer files.
    pub bin: PathBuf,
    /// The folder that stands for /dev.
    pub dev: PathBuf,
    /// The log of every call.
    pub log: PathBuf,
}

/// Writes a fake program (a script) with the log path filled in.
pub fn script(path: &Path, text: &str, log: &Path) {
    put(path, &text.replace("LOG", &log.display().to_string()));
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("make it runnable");
}

impl Fx {
    /// Makes the world: the tools answer as an ESP32-S3 board with 8MB would.
    pub fn new(name: &str) -> Fx {
        let root = temp(name);
        let r = root.0.clone();
        let (bin, log) = (r.join("bin"), r.join("log"));
        put(&log, "");
        let blink = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/blink");
        let project = r.join("blink");
        copy_tree(&blink, &project).expect("copy blink");
        let y = fs::read_to_string(project.join("firmware.yaml")).expect("read");
        put(
            &project.join("firmware.yaml"),
            &y.replace("pin: unknown", "pin: 2"),
        );
        put(&project.join("esp-idf/CMakeLists.txt"), "# fake\n");
        put(&project.join("esp-idf/sdkconfig.defaults"), "# fake\n");
        put(&r.join("idf/tools/cmake/project.cmake"), "");
        put(&r.join("idf/tools/idf.py"), "");
        put(&r.join("nanopb/generator/nanopb_generator.py"), "");
        for (n, t) in [("cmake", CMAKE), ("esptool", ESPTOOL), ("python", PYTHON)] {
            script(&bin.join(n), t, &log);
        }
        script(&bin.join("xtensa-esp32s3-elf-size"), SIZE, &log);
        script(&bin.join("xtensa-esp32s3-elf-gcc"), "#!/bin/sh\n", &log);
        script(&bin.join("ninja"), "#!/bin/sh\n", &log);
        let fx = Fx {
            root,
            project,
            bin,
            dev: r.join("dev"),
            log,
        };
        fs::create_dir_all(&fx.dev).expect("dev");
        fx.say("flashsize", "8MB");
        fx.say("version.txt", "esptool.py v4.11.0\n4.11.0\n");
        fx.say("boards", "");
        fx.say(
            "flash_id.txt",
            &flash_id("ESP32-S3 (QFN56) (revision v0.1)", "8MB"),
        );
        fx.say("security.txt", &security(false, false));
        fx
    }

    /// Writes an answer file of the fake tools.
    pub fn say(&self, file: &str, text: &str) {
        put(&self.bin.join(file), text);
    }

    /// Makes a candidate port (a plain file named like a port) and lets the fake board answer on it.
    pub fn port(&self, name: &str, answers: bool) -> String {
        put(&self.dev.join(name), "");
        let p = self.dev.join(name).display().to_string();
        if answers {
            let mut b = fs::read_to_string(self.bin.join("boards")).expect("read");
            b.push_str(&format!("{p}\n"));
            self.say("boards", &b);
        }
        p
    }

    /// The tool variables, as the user's shell would set them.
    pub fn env(&self) -> impl Fn(&str) -> Option<String> + use<> {
        let b = &self.bin;
        let s = |p: PathBuf| p.display().to_string();
        let map: BTreeMap<&str, String> = BTreeMap::from([
            ("TPP_IDF_PATH", s(self.root.0.join("idf"))),
            ("TPP_XTENSA_BIN", s(b.clone())),
            ("TPP_IDF_PYTHON", s(b.join("python"))),
            ("TPP_CMAKE", s(b.join("cmake"))),
            ("TPP_NINJA", s(b.join("ninja"))),
            ("TPP_NANOPB_DIR", s(self.root.0.join("nanopb"))),
            ("TPP_ESPTOOL", s(b.join("esptool"))),
            ("PATH", String::new()),
        ]);
        move |n: &str| map.get(n).cloned()
    }

    /// The command line for this project.
    pub fn args(&self, cmd: &str, more: &[&str]) -> Args {
        let mut v = strings(&[cmd, "--project", self.project.to_str().expect("utf8")]);
        v.extend(strings(more));
        parse(&v).expect("parses")
    }

    /// The lines of the log, each call as it was spelled.
    pub fn calls(&self) -> Vec<String> {
        let t = fs::read_to_string(&self.log).expect("read the log");
        t.lines().map(str::to_owned).collect()
    }
}

/// What `flash_id` prints for a board of this chip and flash size (esptool 4.x).
pub fn flash_id(chip: &str, size: &str) -> String {
    format!(
        "esptool.py v4.11.0\nConnecting....\nChip is {chip}\nFeatures: WiFi, BLE\nCrystal is 40MHz\nMAC: 7c:df:a1:00:11:22\nManufacturer: c8\nDevice: 4017\nDetected flash size: {size}\n"
    )
}

/// What `get_security_info` prints.
pub fn security(boot: bool, enc: bool) -> String {
    let w = |b: bool| if b { "Enabled" } else { "Disabled" };
    format!(
        "Security Information:\n=====================\nFlags: 0x00000000 (0b0)\nChip ID: 9\nSecure Boot: {}\nFlash Encryption: {}\n",
        w(boot),
        w(enc)
    )
}
