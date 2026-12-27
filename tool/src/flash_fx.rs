//! Helpers of the tests of `fw flash`: one run of the flow with the fakes.
//! No board is opened: the fake programs log every call.

use crate::call::Say;
use crate::fakes::Fx;
use crate::flash::{Hooks, flow};
use crate::fsx::R;

/// 2001-09-09 01:46:40 UTC, so the backup's name is known.
pub const NOW: u64 = 1_000_000_000;

/// Runs `fw flash` with these options, a gate that is current and this answer to "Write?".
pub fn flash(fx: &Fx, more: &[&str], answer: Option<bool>) -> (R<i32>, Say) {
    let (now, confirm, gate) = (|| NOW, move |_: &str| answer, |_: &crate::args::Args| Ok(0));
    let h = Hooks {
        dev: fx.dev.clone(),
        now: &now,
        confirm: &confirm,
        gate: &gate,
    };
    let mut say = Say::new(false);
    let r = flow(&fx.args("flash", more), None, &fx.env(), &h, &mut say);
    (r, say)
}

/// A world with one board that answers, and its port.
pub fn one_board(name: &str) -> (Fx, String) {
    let fx = Fx::new(name);
    let p = fx.port("cu.usbmodem1", true);
    (fx, p)
}

/// True when the log shows no call that reads the board's flash or writes it.
pub fn nothing_after_the_check(fx: &Fx) -> bool {
    !fx.calls()
        .iter()
        .any(|c| c.contains("read_flash") || c.contains("read-flash") || c.starts_with("python"))
}
