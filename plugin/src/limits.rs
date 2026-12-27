//! How many parts, buttons and dimmers one device can hold. The numbers are those of the device library (runtime-cpp, firmware/): the runner holds
//! kMaxParts parts and kMaxWatches watched buttons, and the PWM block has four timers. A wiring with more is refused here, because a device
//! with more would never start. limits_tests.rs compares the numbers with the runtime's own files when TPP_RUNTIME_CPP is set.

use crate::error::Error;
use crate::model::{Role, Wiring};

/// Runner::kMaxParts of tpp/firmware/runner.hpp.
pub const MAX_PARTS: usize = 8;
/// Runner::kMaxWatches of tpp/firmware/runner.hpp: every button is watched, the button of the claim included (it is one of them).
pub const MAX_BUTTONS: usize = 4;
/// The PWM pins of the chip: kPwmChannels of hw/sim/include/tpp/hw_sim_analog.hpp and kSlots of hw/esp-idf/pwm.c.
pub const MAX_DIMMERS: usize = 4;

/// Adds the error of every part, button or dimmer beyond the limit.
fn over(
    w: &Wiring,
    out: &mut Vec<Error>,
    what: &'static str,
    limit: usize,
    why: &'static str,
    counts: impl Fn(&crate::model::Part) -> bool,
) {
    for (i, p) in w.parts.iter().filter(|p| counts(p)).enumerate().skip(limit) {
        out.push(Error::Limit {
            at: p.at.clone(),
            path: format!("wiring.{}", p.name),
            what,
            limit,
            n: i + 1,
            why,
        });
    }
}

/// Checks the counts of the parts of the wiring.
pub(crate) fn check(w: &Wiring, out: &mut Vec<Error>) {
    over(
        w,
        out,
        "part",
        MAX_PARTS,
        "kMaxParts of tpp/firmware/runner.hpp; take a part out",
        |p| p.part_type != "distance",
    );
    over(
        w,
        out,
        "button",
        MAX_BUTTONS,
        "kMaxWatches of tpp/firmware/runner.hpp, and the claim's button is one of them; take a button out",
        |p| p.role == Role::Input,
    );
    over(
        w,
        out,
        "dimmer",
        MAX_DIMMERS,
        "the four PWM timers of the chip; take a dimmer out",
        |p| p.part_type == "dimmer",
    );
}
