//! What the folder config/ can say: one file for each topic, one section with
//! the same name in it, and what each key accepts. This table is the one place:
//! the reader, the -D variables, platformio.ini and the checks of the CMake
//! build are made from it. A new topic is a new row.

/// What a key accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One of these words.
    Word(&'static [&'static str]),
    /// A whole number from the first to the second.
    Number(u32, u32),
    /// Letters, digits, spaces, _, - and ., at most this many.
    Text(usize),
}

/// One key.
pub struct Key {
    /// The name, as the file has it.
    pub name: &'static str,
    /// What it accepts.
    pub kind: Kind,
}

/// One file of config/.
pub struct Topic {
    /// The name of the section, and of the file without `.ini`.
    pub name: &'static str,
    /// The keys. Each must be in the file, so that no default is hidden anywhere.
    pub keys: &'static [Key],
    /// The value of each key when the whole file is not there, for a topic that is younger than the first projects; empty when the file must be there.
    pub absent: &'static [&'static str],
}

/// The most bytes of the name in the air: a scan response has room for 29.
const NAME: usize = 29;
/// The most bytes of the version that the standard service reports.
const VERSION: usize = 16;

/// Every topic.
pub const TOPICS: &[Topic] = &[
    Topic {
        name: "usb",
        keys: &[Key {
            name: "port",
            kind: Kind::Word(&["usb", "uart0"]),
        }],
        absent: &[],
    },
    Topic {
        name: "bluetooth",
        keys: &[
            Key {
                name: "enabled",
                kind: Kind::Word(&["no", "yes", "switchable"]),
            },
            Key {
                name: "start_with",
                kind: Kind::Word(&["usb", "bluetooth"]),
            },
        ],
        absent: &[],
    },
    Topic {
        name: "encryption",
        keys: &[
            Key {
                name: "enabled",
                kind: Kind::Word(&["no", "yes"]),
            },
            Key {
                name: "key_id",
                kind: Kind::Number(0, 255),
            },
        ],
        absent: &["no", "1"],
    },
    Topic {
        name: "device",
        keys: &[
            Key {
                name: "name",
                kind: Kind::Text(NAME),
            },
            Key {
                name: "version",
                kind: Kind::Text(VERSION),
            },
            Key {
                name: "console",
                kind: Kind::Word(&["uart0", "usb", "none"]),
            },
            Key {
                name: "main_stack",
                kind: Kind::Number(4096, 65536),
            },
            Key {
                name: "optimize",
                kind: Kind::Word(&["size", "speed", "debug"]),
            },
            Key {
                name: "flash",
                kind: Kind::Word(&["4MB", "8MB", "16MB"]),
            },
        ],
        absent: &[],
    },
];

/// The name of the CMake variable of a key, such as TPP_CFG_USB_PORT.
pub fn variable(topic: &str, key: &str) -> String {
    format!("TPP_CFG_{topic}_{key}").to_uppercase()
}

impl Kind {
    /// True when the value is one that the key accepts.
    pub fn accepts(self, v: &str) -> bool {
        match self {
            Kind::Word(words) => words.contains(&v),
            Kind::Number(min, max) => {
                v.bytes().all(|b| b.is_ascii_digit())
                    && (v == "0" || !v.starts_with('0'))
                    && v.parse::<u32>().is_ok_and(|n| (min..=max).contains(&n))
            }
            Kind::Text(max) => {
                !v.is_empty()
                    && v.len() <= max
                    && v.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b" _-.".contains(&b))
            }
        }
    }
    /// What it accepts, in words.
    pub fn want(self) -> String {
        match self {
            Kind::Word(words) => format!("one of {}", words.join(", ")),
            Kind::Number(min, max) => format!("a whole number from {min} to {max}"),
            Kind::Text(max) => format!("1 to {max} letters, digits, spaces, _, - or ."),
        }
    }
}
