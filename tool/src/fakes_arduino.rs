//! The fake world of the Arduino tests: a project for Arduino, a small
//! runtime-cpp with a manifest, an unpacked core and an arduino-cli that logs
//! its call and leaves the files of a build. No real tool runs.

use crate::args::Args;
use crate::build::{Built, make};
use crate::call::Say;
use crate::fakes::{Fx, script};
use crate::fakes_flash::{ARDUINO, table};
use crate::fsx::R;
use crate::testutil::{exe, put};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// The manifest of the fake runtime-cpp.
pub const MANIFEST: &str = "# a small one
library tpp_link
copy link/link.h tpp/link.h
copy link/src/*.c tpp/   # every source
library tpp_firmware
copy fw/tpp_firmware.h tpp_firmware.h
library tpp_device
copy fw/device.cpp device.cpp
library nanopb
root nanopb
copy pb.h pb.h
flag -DA=1
flag -DB=\\\"x.h\\\"
board USBMode=hwcdc
board CDCOnBoot=cdc
stack 9000
";

/// A fake arduino-cli: logs the call and the variables, then leaves what the core leaves.
const CLI: &str = "#!/bin/sh
echo \"arduino-cli $*\" >> LOG
echo \"env proxy=$HTTPS_PROXY user=$ARDUINO_DIRECTORIES_USER data=$ARDUINO_DIRECTORIES_DATA cache=$ARDUINO_BUILD_CACHE_PATH\" >> LOG
D=$(dirname \"$0\")
[ -f \"$D/clifail\" ] && { echo 'blink.ino:1: error: no' >&2; exit 1; }
for last in \"$@\"; do :; done
while [ $# -gt 0 ]; do [ \"$1\" = --build-path ] && out=$2; shift; done
n=$(basename \"$last\")
mkdir -p \"$out\"; cp \"$last/build_opt.h\" \"$out/build_opt.h\"
for f in $n.ino.bootloader.bin $n.ino.partitions.bin boot_app0.bin $n.ino.bin; do echo x > \"$out/$f\"; done
cp \"$D/table.bin\" \"$out/$n.ino.partitions.bin\"
echo 'CONFIG_IDF_TARGET=\"esp32s3\"' > \"$out/sdkconfig\"
printf -- '--flash-mode dio --flash-freq 80m --flash-size 8MB\\n0x0 %s.ino.bootloader.bin\\n0x8000 %s.ino.partitions.bin\\n0xe000 boot_app0.bin\\n0x10000 %s.ino.bin\\n' $n $n $n > \"$out/flash_args\"
echo 'Sketch uses 1000 bytes (1%) of program storage space.'
echo 'Global variables use 200 bytes (1%) of dynamic memory.'
echo 'Used library Version Path'
";

/// One test's world.
pub struct Ax {
    /// The world of the other tests: the project, the board, the log.
    pub fx: Fx,
    /// Variables of this test, in front of those of the world.
    pub vars: BTreeMap<&'static str, String>,
}

impl Ax {
    /// Makes the world, with an unpacked core.
    pub fn new(name: &str) -> Ax {
        let fx = Fx::new(name);
        let r = fx.root.0.clone();
        fs::write(fx.bin.join("table.bin"), table(ARDUINO)).expect("the table of the build");
        let y = fs::read_to_string(fx.project.join("firmware.yaml")).expect("read");
        put(
            &fx.project.join("firmware.yaml"),
            &y.replace("framework: esp-idf", "framework: arduino"),
        );
        put(&fx.project.join("gen/firmware/blink.ino"), "// the entry\n");
        for (f, text) in [
            ("rt/firmware/boards/esp32s3/arduino/libraries.txt", MANIFEST),
            ("rt/link/platforms/boards/esp32s3/board.c", ""),
            ("rt/link/link.h", "link"),
            ("rt/link/src/a.c", "a"),
            ("rt/link/src/b.c", "b"),
            ("rt/link/src/notes.txt", "no"),
            ("rt/fw/tpp_firmware.h", "// ours\n"),
            ("rt/fw/device.cpp", "device"),
            ("nanopb/pb.h", "pb"),
            ("core/platform.txt", "name=x\nversion=4.0.0\n"),
            ("core/boards.txt", ""),
            ("core/libraries/Preferences/src/Preferences.h", ""),
            ("libs/sdkconfig", ""),
            ("libs/flags/cpp_flags", ""),
            ("data/library_index.json", "{}"),
        ] {
            put(&r.join(f), text);
        }
        exe(&r.join("gcc/bin/xtensa-esp32s3-elf-g++"));
        script(&fx.bin.join("arduino-cli"), CLI, &fx.log);
        let mut ax = Ax {
            fx,
            vars: BTreeMap::new(),
        };
        for (k, f) in [
            ("TPP_RUNTIME", "rt"),
            ("TPP_ARDUINO_CLI", "bin/arduino-cli"),
            ("TPP_ARDUINO_DATA", "data"),
            ("TPP_ARDUINO_CORE", "core"),
            ("TPP_ARDUINO_CORE_LIBS", "libs"),
            ("TPP_ARDUINO_COMPILER", "gcc"),
            ("TPP_ARDUINO_ESPTOOL", "bin"),
        ] {
            ax.vars.insert(k, r.join(f).display().to_string());
        }
        ax
    }

    /// A path below the test's folder.
    pub fn at(&self, rel: &str) -> PathBuf {
        self.fx.root.0.join(rel)
    }

    /// A path below the build folder.
    pub fn out(&self, rel: &str) -> PathBuf {
        self.fx.project.join("build/esp32s3-arduino").join(rel)
    }

    /// The variables, as the person's shell would set them.
    pub fn env(&self) -> impl Fn(&str) -> Option<String> + use<> {
        let (mine, world) = (self.vars.clone(), self.fx.env());
        move |n: &str| mine.get(n).cloned().or_else(|| world(n))
    }

    /// Changes the text of firmware.yaml.
    pub fn yaml(&self, from: &str, to: &str) {
        let p = self.fx.project.join("firmware.yaml");
        let y = fs::read_to_string(&p).expect("read");
        assert!(y.contains(from), "{from}");
        put(&p, &y.replacen(from, to, 1));
    }

    /// Runs `fw build` with these flags, with a gate that is content.
    pub fn build(&self, more: &[&str]) -> (R<Built>, Say) {
        let mut say = Say::new(false);
        let a: Args = self.fx.args("build", more);
        let r = make(&a, None, &self.env(), &|_| Ok(0), false, &mut say);
        (r, say)
    }

    /// Builds; it must work. Returns what was said.
    pub fn built(&self) -> String {
        let (r, say) = self.build(&[]);
        match r.expect("built") {
            Built::Done(_) => say.text(),
            Built::Stop(c) => panic!("stopped with {c}: {}", say.text()),
        }
    }

    /// Builds; it must fail before arduino-cli runs. Returns the error.
    pub fn refused(&self, more: &[&str]) -> String {
        let before = self.fx.calls().len();
        let (r, say) = self.build(more);
        let said = match r {
            Err(e) => e,
            Ok(Built::Stop(_)) => say.text(),
            Ok(Built::Done(_)) => panic!("built: {}", say.text()),
        };
        assert_eq!(self.fx.calls().len(), before, "arduino-cli ran");
        said
    }
}
