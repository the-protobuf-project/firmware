//! The glue of the standard device service (device_service: true): the header
//! NAME.device.hpp with what the generator knows of the device, the lines that
//! NAME.app.hpp gets for it, and the whole NAME.app.hpp of a project that has
//! no service of its own. The service itself is the device library's
//! (firmware/device in runtime-cpp).

use crate::emit;
use crate::emit_model::Proj;
use crate::model::Wiring;
use crate::pin_table::PinTable;
use std::fmt::Write;

/// Returns NAME.device.hpp: the pin table of the board, the reach, and the description.
pub fn device_hpp(w: &Wiring, t: &PinTable, head: &str) -> String {
    let (name, b) = (&w.name, &w.build);
    let g = format!("{}_DEVICE_HPP_", name.to_uppercase());
    let by_radio = |t: &str| t == "udp" || t == "bluetooth";
    let listed = b.transports.iter().any(|t| by_radio(&t.value));
    let radio = listed || w.config.is_some(); // with config/ the ini files decide later: the safe answer
    let build = format!("{}-{}", b.board.value, b.framework.value);
    let mut o = format!(
        "{head}\n\n#ifndef {g}\n#define {g}\n\n#include <span>\n\n#include \"{name}.wiring.hpp\"\n#include \"tpp/firmware/device_service.hpp\"\n\n#ifndef TPP_FW_VERSION\n#define TPP_FW_VERSION \"dev\"  ///< The version of the firmware, at most 16 bytes; a build sets it.\n#endif\n\nnamespace {name} {{\n\n"
    );
    let (more, which) = if t.adc == 0 && t.pwm == 0 {
        (String::new(), "")
    } else {
        (
            format!(", .adc = 0x{:x}u, .pwm = 0x{:x}u", t.adc, t.pwm),
            " Then the pins with an ADC, and those that can carry a PWM.",
        )
    };
    let _ = write!(
        o,
        "/// The pin table of the board {} as sets, bit 0 for pin 0: the pins the chip has, and those that no command may reach.{which}\ninline constexpr tpp::fw::BoardPins kBoardPins{{.exist = 0x{:x}u, .refused = 0x{:x}u{more}}};\n",
        b.board.value, t.exist, t.refused
    );
    let _ = write!(
        o,
        "/// How a peer reaches the device when the caller of bind does not say: {}.\ninline constexpr tpp::fw::Reach kReach = tpp::fw::Reach::{};\n\n",
        if listed {
            "the transports of firmware.yaml have a radio, over which only reading is allowed"
        } else if w.config.is_some() {
            "a radio, over which only reading is allowed (the entry says what is open)"
        } else {
            "the transports of firmware.yaml have no radio"
        },
        if radio { "Radio" } else { "Cable" }
    );
    let _ = write!(
        o,
        "/// The device as describe tells it, with the parts to watch for faults.\ninline tpp::fw::DeviceInfo Info(std::span<const tpp::fw::PartProbe> parts) {{\n  return tpp::fw::DeviceInfo{{.board = {:?}, .chip = {:?}, .framework = {:?}, .build = {build:?}, .version = TPP_FW_VERSION, .pins = kBoardPins,\n                             .wiring = std::span<const tpp::fw::Wire>{{kWiring, kWiringCount}}, .parts = parts, .pins_open = {}, .open_radio = {}}};\n}}\n\n}}  // namespace {name}\n\n#endif  // {g}\n",
        b.board.value,
        t.chip,
        b.framework.value,
        w.switches.pins_open.value,
        w.switches.dev_open_radio.value
    );
    o
}

/// Returns the limits of a link that also carries the standard service: the numbers of the whole table.
pub fn limits(p: &Proj) -> String {
    let (name, m, n) = (&p.name, p.max_message, p.methods.len() + 1);
    format!(
        "/// The sizes of the link of the device, from the numbers Link generated for the whole table: the standard service Device is served too. The link is a serial line: a byte stream.\ninline constexpr tpp::link::Limits kLimits{{.max_packet = {m}, .mtu = {m}, .channels = {name}_table::kChannelsNeeded, .max_message = {name}_table::kMaxMessage,\n                                           .rx_slots = 1, .tx_slots = 1, .max_calls = {n}, .handlers = {name}_table::kHandlersNeeded, .stream = true,\n                                           .stream_window = 0, .parked = {n}}};\nstatic_assert({name}_table::Fits(kLimits), \"the limits must fit the table\");\n\n"
    )
}

/// Returns the members of the application base that hold the service.
pub fn members(p: &Proj) -> String {
    let name = &p.name;
    if p.parts.is_empty() {
        return format!(
            "  tpp::fw::DeviceService device{{::{name}::Info({{}})}};  ///< The standard service of the device; device.log is the log.\n"
        );
    }
    let probes: Vec<_> = p
        .parts
        .iter()
        .map(|x| format!("tpp::fw::Probe(\"{0}\", parts.{0})", x.name))
        .collect();
    format!(
        "  tpp::fw::PartProbe probes[{}]{{{}}};  ///< The parts, for the faults that the service reports.\n  tpp::fw::DeviceService device{{::{name}::Info(probes)}};  ///< The standard service of the device; device.log is the log.\n",
        probes.len(),
        probes.join(", ")
    )
}

/// The third parameter of bind.
pub fn reach_param(p: &Proj) -> String {
    format!(", tpp::fw::Reach reach = ::{}::kReach", p.name)
}

/// Makes an entry say that its link is a cable, when it opens a serial line. Over Bluetooth it says nothing: bind then takes kReach, the radio.
pub fn entry(text: &str) -> String {
    // An entry of a project with config/ says it by itself (emit_switch.rs).
    if text.contains("bluetooth::Connect(") {
        return text.to_owned();
    }
    text.replace(
        "app.bind(conn.value(), runner)",
        "app.bind(conn.value(), runner, tpp::fw::Reach::Cable)",
    )
}

/// Returns NAME.app.hpp of a project with no service of its own: the parts and the standard service.
pub fn bare_app(p: &Proj, head: &str) -> String {
    let (name, cap) = (&p.name, emit::base(p));
    let g = format!("{}_APP_HPP_", name.to_uppercase());
    let mut o = format!(
        "{head}\n\n#ifndef {g}\n#define {g}\n\n#include <span>\n\n#include \"{name}.device.hpp\"\n#include \"{name}.wiring.hpp\"\n#include \"tpp/firmware.hpp\"\n\nnamespace {name} {{\n\n{}{}",
        limits(p),
        emit::shared(p)
    );
    let _ = write!(
        o,
        "}};\n\n/// The base of the owner's App. The project has no service of its own: the device answers the standard one.\ntemplate <class App>\nclass {cap} : public tpp::fw::AppBase<App> {{\n public:\n  Parts parts;  ///< The parts, for the owner's methods.\n{}\n",
        members(p)
    );
    o.push_str(&emit::wire(p));
    let _ = write!(
        o,
        "\n  /// Serves the standard service over conn. reach says how the peer comes: over a radio it may only read. Ok, or why not.\n  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner{}) {{\n    tpp::link::Status st = device.bind(conn, runner, reach);\n{}    return st ? this->bind_runner(conn, runner) : st;\n  }}\n}};\n\n}}  // namespace {name}\n\n#endif  // {g}\n",
        reach_param(p),
        if p.parts.iter().any(|x| x.button) {
            format!(
                "    App* app = static_cast<App*>(this);\n{}",
                crate::emit_parts::watches(p)
            )
        } else {
            String::new()
        }
    );
    o
}
