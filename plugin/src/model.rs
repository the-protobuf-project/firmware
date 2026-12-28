//! The wiring model: firmware.yaml as typed structs. read.rs fills them and
//! checks the shape (keys, kinds of value); check.rs holds the rules about the
//! wiring.

use crate::config::Config;
use crate::error::Loc;

/// A value and the place it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At<T> {
    /// The value.
    pub value: T,
    /// Where the file says it.
    pub at: Loc,
}

/// What a part is for: how the pin is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The pin is driven by the device (part: output).
    Output,
    /// The pin is read (part: input).
    Input,
    /// A sensor that gives measures (part: distance).
    Sensor,
}

/// A pin level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Low.
    Low,
    /// High.
    High,
}

/// A pin as the file writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pin {
    /// The pin is not known yet (the word "unknown").
    Unknown,
    /// A GPIO number.
    Number(u32),
}

/// One wired part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// The name, the key under wiring:.
    pub name: String,
    /// The line of the name.
    pub at: Loc,
    /// The part type as written: output, input or distance.
    pub part_type: String,
    /// What the part does with its pin.
    pub role: Role,
    /// The kind of chip, for a part that has one (may be "unknown").
    pub kind: Option<At<String>>,
    /// The pin, if the file has the key.
    pub pin: Option<At<Pin>>,
    /// The level that switches the load on (default high).
    pub active: Level,
    /// The safe value, true for on, if the file has the key.
    pub safe: Option<At<bool>>,
    /// The pull resistor on the board, if the file says: up or down.
    pub external_pull: Option<At<Level>>,
    /// True when the output needs the link to stay on.
    pub needs_link: At<bool>,
    /// The longest hold time of a write, in ms.
    pub max_hold_ms: Option<At<u32>>,
    /// The pull resistor inside the chip for a button: up, down or none.
    pub pull: Option<At<String>>,
    /// The settling time of a button, in ms.
    pub debounce_ms: Option<At<u32>>,
    /// The PWM frequency of a dimmer, in Hz.
    pub pwm_hz: Option<At<u32>>,
}

/// The build: block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    /// The board, the name of the board folder.
    pub board: At<String>,
    /// The framework, such as esp-idf.
    pub framework: At<String>,
    /// The transports: serial, usb, bluetooth, memory, udp. Empty in a project with config/.
    pub transports: Vec<At<String>>,
}

/// The default of one setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    /// The setting's name.
    pub name: String,
    /// The default value; true is 1 and false 0.
    pub default: At<i64>,
    /// It is written as true or false.
    pub flag: bool,
}

/// The development switches. They are off in a release build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switches {
    /// dev_open_radio: anyone in range may write settings.
    pub dev_open_radio: At<bool>,
    /// dev_identity: the chip's own id, no keys.
    pub dev_identity: At<bool>,
    /// pins: open, true when any pin the board allows can be reached.
    pub pins_open: At<bool>,
}

/// The find: block: how phones find the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Find {
    /// The name phones see.
    pub name: At<String>,
    /// True (the default) when the files for the iPhone app are written.
    pub apple: bool,
    /// True (the default) when the file for the Android app is written.
    pub android: bool,
    /// The file with the Fast Pair model id, relative to firmware.yaml.
    pub fast_pair: Option<At<String>>,
}

/// The language of the owner's code (language:).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    /// C++, the default (cpp).
    #[default]
    Cpp,
    /// C11 (c).
    C,
}

/// firmware.yaml, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wiring {
    /// The file, as named by the parameter.
    pub file: String,
    /// The project name; the namespace of the generated files.
    pub name: String,
    /// The proto file of the project; empty for a project that has only the standard device service.
    pub proto: String,
    /// The language of the owner's code.
    pub language: Language,
    /// The build block.
    pub build: Build,
    /// The wired parts, in the order of the file.
    pub parts: Vec<Part>,
    /// The button that gives up the claim, when the claim is on (claim:).
    pub claim: Option<At<String>>,
    /// The number of the pre-shared key, when Link protects the link (encryption:); None is a plain link.
    pub encryption: Option<At<u8>>,
    /// The defaults of the settings, in the order of the file.
    pub settings: Vec<Setting>,
    /// The development switches.
    pub switches: Switches,
    /// The find: block, when the file has one.
    pub find: Option<Find>,
    /// device_service: true when the device answers the standard service (tpp.firmware.v1.Device).
    pub device_service: bool,
    /// The Arduino libraries of the project (libraries:); a project that lists one builds only for Arduino.
    pub libraries: Vec<At<String>>,
    /// gateway: true when a program for a backend is generated: gRPC on one side, the serial port of the device on the other.
    pub gateway: At<bool>,
    /// The ini files of config/, when the project has that folder: they say how Link reaches the device, and not firmware.yaml.
    pub config: Option<Config>,
}
