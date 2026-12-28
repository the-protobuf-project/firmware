//! `transports: [bluetooth]`: Link over the Bluetooth radio of the ESP32-S3, as
//! the peripheral that a phone connects to. Link's own port of NimBLE starts the
//! stack and advertises; the generator chooses the name and writes the entry.
//!
//! What Link advertises is what find.rs plans, without Fast Pair: the flags and
//! the service id, and the name in the scan response. So `find.fast_pair` is
//! refused here: its bytes would be in a file and never on the air.

use crate::emit_model::Proj;
use crate::error::Error;
use crate::model::{At, Build, Wiring};

/// The transport over Bluetooth.
pub(crate) const BLUETOOTH: &str = "bluetooth";

/// The most bytes of a name in a scan response.
const MAX_NAME: usize = 29;

/// How the entry names the device to phones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Name {
    /// The name of the find: block, which NAME.find.h has as TPP_FW_FIND_NAME.
    Find,
    /// The project name: there is no find: block.
    Project,
}

/// True when Link runs over Bluetooth.
pub(crate) fn on(b: &Build) -> bool {
    b.transports.iter().any(|t| t.value == BLUETOOTH)
}

/// The name that the entry gives to Link; None when Link does not run over Bluetooth.
pub(crate) fn name(w: &Wiring) -> Option<Name> {
    on(&w.build).then_some(match w.find {
        Some(_) => Name::Find,
        None => Name::Project,
    })
}

/// Refuses what cannot go with Bluetooth: a Fast Pair model, and a project name that does not fit when it is the one that phones see.
pub(crate) fn check(w: Wiring, name_at: &At<String>) -> Result<Wiring, Error> {
    if !on(&w.build) {
        return Ok(w);
    }
    let (at, path, want) = match &w.find {
        Some(f) => match &f.fast_pair {
            Some(p) => (
                p,
                "find.fast_pair",
                "left out with transports: [bluetooth]: Link fills the advertisement by itself and has no way to add the Fast Pair bytes",
            ),
            None => return Ok(w),
        },
        None if name_at.value.len() > MAX_NAME => (
            name_at,
            "name",
            "at most 29 bytes with transports: [bluetooth], or write another name for phones in a find: block (find.name)",
        ),
        None => return Ok(w),
    };
    Err(Error::BadValue {
        at: at.at.clone(),
        path: path.into(),
        want: want.into(),
        got: at.value.clone(),
    })
}

/// What changes in app_main.cpp when Link runs over Bluetooth. @NAME@ is the name phones see, as C++; @PROJECT@ the project.
const ENTRY: [(&str, &str); 6] = [
    (
        "// Link's serial line is UART0, opened as \"uart0\" (GPIO 43 and 44); the console of ESP-IDF is on USB Serial/JTAG.\n",
        "// Link runs over Bluetooth: Link starts the stack (NimBLE), advertises its service id and the name, and advertises again when a phone has gone. The console may be on USB.\n// The connection is not encrypted and nobody is asked who they are: any phone in range can use the service.\n",
    ),
    (
        "#include \"app.hpp\"\n#include \"link/drivers/serial/serial.hpp\"\n",
        "#include <cstdio>\n\n#include \"app.hpp\"\n@FIND@#include \"link/drivers/bluetooth/bluetooth.hpp\"\n",
    ),
    (
        "#include \"link/platforms/os/os.h\"\n",
        "#include \"link/platforms/os/os.h\"\n#include \"sdkconfig.h\"\n#include \"tpp/hw_radio.h\"\n\n#if !CONFIG_BT_NIMBLE_ENABLED\n#error \"Link runs over Bluetooth (transports: [bluetooth]) with NimBLE: set CONFIG_BT_ENABLED=y and CONFIG_BT_NIMBLE_ENABLED=y in the sdkconfig defaults of esp-idf/\"\n#endif\n",
    ),
    (
        "  static @NS@::Store store;",
        "  static tpp::link::bluetooth::Memory<> memory;  // the queue of the radio: before the store, which ends first\n  static @NS@::Store store;",
    ),
    (
        "  auto conn = tpp::link::serial::Connect(store, \"uart0\", @NS@::LinkConfig());\n",
        "  tpp_hw_radio_starts();  // the outputs are safe; from here on the radio feeds the random numbers, and the ADC, which fed them since boot(), must be off\n  int stack_error = 0;\n  auto conn = tpp::link::bluetooth::Connect(store, memory, @NAME@, @NS@::LinkConfig(), {.os_error = &stack_error});\n",
    ),
    (
        "  if (!conn) return;\n",
        "  if (!conn) {\n    std::printf(\"@PROJECT@: Bluetooth did not start: code %d of Link, %d of the stack; the outputs stay safe\\n\", static_cast<int>(conn.status().value()), stack_error);\n    return;\n  }\n",
    ),
];

/// Turns the entry for a serial line into the one for Bluetooth.
pub(crate) fn entry(body: String, p: &Proj, name: &Name) -> String {
    let (find, shown) = match name {
        Name::Find => (
            format!("#include \"{}.find.h\"\n", p.name),
            "TPP_FW_FIND_NAME".to_owned(),
        ),
        Name::Project => (String::new(), format!("\"{}\"", p.name)),
    };
    ENTRY
        .iter()
        .fold(body, |b, (from, to)| b.replace(from, to))
        .replace("@FIND@", &find)
        .replace("@NAME@", &shown)
        .replace("@PROJECT@", &p.name)
}
