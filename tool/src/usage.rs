//! What `fw help` prints.

/// The usage text.
pub const USAGE: &str = "\
usage: fw new NAME [--board esp32s3] [--language cpp|c] [--framework esp-idf|arduino] [--gateway] [--project DIR] [TOOL FLAGS]
       fw generate [--project DIR] [--check] [--update-lock] [--release] [TOOL FLAGS]
       fw check    [--project DIR] [--release] [--runtime DIR]
       fw build    [--project DIR] [--build NAME] [--release] [--image] [TOOL FLAGS]
       fw build    --gateway [--project DIR] [--release] [TOOL FLAGS]
       fw test     [--project DIR] [TOOL FLAGS]
       fw flash    [--project DIR] [--build NAME] [--port P] [--dry-run] [--yes] [--release] [TOOL FLAGS]
       fw watch    [--project DIR] [--build NAME] [--port P] [--dry-run] [TOOL FLAGS]
       fw key new  [--project DIR]
       fw help | fw version

--wiring firmware.NAME.yaml, for every command but new, test, key, help and version: a second firmware file
          of the same project. Its files go into gen-NAME/ and build/BOARD-FRAMEWORK-NAME/,
          and esp-idf/sdkconfig.NAME is added to the settings of ESP-IDF
new       writes a project that builds at once, for PlatformIO and fw build; config/*.ini configure it
          --gateway      with `gateway: true` in firmware.yaml: a program that a backend calls with gRPC
generate  makes gen/ (Link for the device and the host, nanopb, the wiring table)
          --check        write nothing; exit 1 when gen/ or link.lock is not current
          --update-lock  append the rows of new methods to link.lock (first run)
check     reads firmware.yaml and prints every finding; exit 1 when there is one
build     checks gen/ is current, then runs the framework's own build into build/BOARD-FRAMEWORK/
          --image        also make the flashable image (needs esptool 5.x for ESP-IDF 6.1)
          --gateway      build gen/gateway with cargo instead: build/gateway/debug/NAME_gateway LISTEN_PORT SERIAL_PORT
test      builds the project for this computer and runs its tests (a project with config/)
flash     build, find the board, read the chip, compare, save the flash, write, restart
          --dry-run      print every command in order, with the reason; run none that touches a board
          --yes          answer the question \"Write?\"; never the comparison of chip and flash size
          --lose-owner-and-settings  write although what the board has stored is lost, and empty nvs then
watch     prints the command that shows the board's console, then runs it (--dry-run: only prints)
key new   makes the key of a device with encryption: 32 random bytes in link-key.local, which
          only you can read and git leaves alone. It never prints a key and never replaces one

Tool flags (each also has a variable; see README.md): --protoc, --protoc-gen-link,
--protoc-gen-firmware, --nanopb-dir, --python, --inc-google, --inc-buf, --fw-proto,
--runtime, --idf-path, --xtensa-bin, --idf-python, --cmake, --ninja, --esptool,
--esptool-dir, --esp-rom-elfs; for Arduino --arduino-cli, --arduino-data, --arduino-core,
--arduino-core-libs, --arduino-compiler, --arduino-esptool, --arduino-options,
--arduino-libraries; for the gateway --kiln, --protoc-gen-service, --cargo. Exit codes: 0 fine, 1 findings, stale files or a stop of
flash for safety, 2 a wrong call or a failure.";
