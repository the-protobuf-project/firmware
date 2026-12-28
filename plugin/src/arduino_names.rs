//! The names that Arduino takes, all in this one place: a sketch is compiled with
//! Arduino.h in front of everything, so a project, a package or a part of such a
//! name does not compile.

/// The macros without arguments of Arduino.h and of what it includes, which a part could be called, and its object Serial (a macro of the core of Espressif). The compiler replaces them everywhere.
const MACROS: &[&str] = &[
    "ANALOG",
    "BIN",
    "BOOT_PIN",
    "BUILTIN_LED",
    "CHANGE",
    "DEC",
    "DEFAULT",
    "DISABLED",
    "DISPLAY",
    "EULER",
    "EXTERNAL",
    "FALLING",
    "FSPI",
    "F_CPU",
    "HALF_PI",
    "HEX",
    "HIGH",
    "HSPI",
    "INPUT",
    "INPUT_PULLDOWN",
    "INPUT_PULLUP",
    "LED_BUILTIN",
    "LOW",
    "LSBFIRST",
    "MSBFIRST",
    "OCT",
    "ONHIGH",
    "ONLOW",
    "OPEN_DRAIN",
    "OUTPUT",
    "OUTPUT_OPEN_DRAIN",
    "PI",
    "PIN_RGB_LED",
    "PULLDOWN",
    "PULLUP",
    "RGB_BRIGHTNESS",
    "RGB_BUILTIN",
    "RISING",
    "SERIAL",
    "Serial",
    "TWO_PI",
    "basename",
    "client_h",
    "errno",
    "fds_bits",
    "math_errhandling",
    "pb_packed",
    "physadr",
    "quad",
    "server_h",
    "signgam",
    "st_atime",
    "st_ctime",
    "st_mtime",
    "stderr",
    "stdin",
    "stdout",
    "strtodf",
    "tzname",
    "udp_h",
];

/// The functions, types and variables beside which a C++ namespace of that name does not compile.
/// Measured, not chosen: each word in small letters of the preprocessed sketch of examples/blink-arduino
/// was compiled as `namespace WORD {}` after its includes, with arduino-esp32 4.0.0 for the ESP32-S3; these failed.
const GLOBALS: &str = include_str!("arduino_names.txt");

/// Names that compile and are refused all the same: macros with arguments of Arduino.h, a word kept for the core, and the folders of the sketchbook that fw lays out.
const ALSO: &[&str] = &[
    "bit",
    "constrain",
    "digital",
    "cache",
    "downloads",
    "hardware",
    "libraries",
    "out",
];

/// True for a name that cannot be a namespace of the sketch: that of the project, or the first word of a package.
pub(crate) fn namespace(name: &str) -> bool {
    MACROS.contains(&name) || ALSO.contains(&name) || GLOBALS.split_whitespace().any(|g| g == name)
}

/// True for a name that a macro replaces wherever it stands.
pub(crate) fn replaced(name: &str) -> bool {
    MACROS.contains(&name)
}

/// The word of a proto package that Arduino takes: the first as a namespace, any other only as a macro.
pub(crate) fn in_package(package: &str) -> Option<&str> {
    package
        .split('.')
        .enumerate()
        .find(|(i, w)| replaced(w) || (*i == 0 && namespace(w)))
        .map(|(_, w)| w)
}
