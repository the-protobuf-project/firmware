//! power: average current of a battery device, from a parameter file.
//! Usage: power CASE.params [name=value ...]   (a name=value replaces the file's value)
//! Every number comes from the file. One wake = boot, radio start, measure, beacon. A link
//! session (connectable advertising, connect, handshake, publish, call, close) is inside a wake.
use std::{collections::BTreeMap, env, fs, process::exit};

pub type Params = BTreeMap<String, f64>;
#[derive(Debug)]
pub struct Out {
    pub rows: Vec<(&'static str, f64)>, // average microamps at the battery, per consumer
    pub total_ua: f64,
    pub days: f64,
    pub wake_mas: f64,                   // mA*s of one wake, at the load
    pub steps: Vec<(&'static str, f64)>, // mA*s of each link session step, at the load
    pub breakeven_s: Option<f64>,        // rest time above which deep sleep beats light sleep
}

/// Reads lines "name = value  # unit, source". Empty lines and lines starting with # are skipped.
pub fn parse(text: &str) -> Result<Params, String> {
    let mut p = Params::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (k, v) = line.split_once('=').ok_or(format!("line {}: no '='", n + 1))?;
        let v: f64 = v.trim().parse().map_err(|_| format!("line {}: '{}' is not a number", n + 1, v.trim()))?;
        if p.insert(k.trim().to_string(), v).is_some() {
            return Err(format!("line {}: {} is set twice", n + 1, k.trim()));
        }
    }
    Ok(p)
}

pub fn model(p: &Params) -> Result<Out, String> {
    let g = |k: &str| p.get(k).copied().ok_or(format!("missing parameter {k}"));
    let opt = |k: &str| p.get(k).copied().unwrap_or(0.0);
    let mas = |ms: f64, ma: f64| ms * ma / 1000.0; // one burst, mA*s
    let (eff, eff_rest) = (g("reg_eff")?, g("reg_eff_rest")?);
    let wakes = 86400.0 / g("measure_interval_s")?; // per day
    let sessions = g("changes_per_day")? + 86400.0 / g("heartbeat_s")?; // per day
    let wait = g("wait_ma")?; // current while the runner waits inside a wake
    // A radio burst (advertising or connection), then waiting until the next one.
    let avg = |gap: f64, ev_ms: f64, ev_ma: f64| (ev_ms * ev_ma + (gap - ev_ms) * wait) / gap;
    let (bi, be) = (g("beacon_interval_ms")?, g("beacon_burst_ms")?);
    let (ci, ce) = (g("conn_interval_ms")?, g("conn_burst_ms")?);
    let adv_ma = avg(bi, be, g("beacon_burst_ma")?);
    let conn_ma = avg(ci, ce, g("conn_burst_ma")?);
    let (adv_ms, conn_steps) = (g("link_adv_ms")?, ["connect", "handshake", "publish", "call", "close"]);
    let mut steps = vec![("advertise until connected", mas(adv_ms, adv_ma))];
    let mut conn_ms = 0.0;
    for s in conn_steps {
        let ms = g(&format!("link_{s}_ms"))?;
        conn_ms += ms;
        steps.push((s, mas(ms, conn_ma)));
    }
    let session: f64 = steps.iter().map(|s| s.1).sum();
    let beacon_n = g("beacon_bursts")?;
    let beacon = beacon_n * mas(bi, adv_ma);
    let boot = mas(g("wake_ms")?, g("wake_ma")?);
    let radio = mas(g("radio_init_ms")?, g("radio_init_ma")?);
    let measure = mas(g("measure_ms")?, g("cpu_ma")? + g("sensor_ma")?);
    let radio_n = if beacon_n > 0.0 { wakes } else { sessions };
    // The bounded wait: the runner wakes every bound_ms while it waits for the radio.
    let (bound, ls) = (opt("bound_ms"), mas(g("lswake_ms")?, g("lswake_ma")?));
    let idle_wake = beacon_n * (bi - be);
    let idle_session = adv_ms * (1.0 - be / bi) + conn_ms * (1.0 - ce / ci);
    let mut bounded = if bound > 0.0 { (wakes * idle_wake + sessions * idle_session) / bound * ls } else { 0.0 };
    if bound > 0.0 && opt("bound_rests") > 0.0 {
        bounded += 86.4e6 / bound * ls; // the bound read as a due time: the rest is cut into bound_ms pieces
    }
    // A standing connection (the rejected alternative): one connection burst every interval.
    let st = opt("standing_interval_ms");
    let standing = if st > 0.0 { 86.4e6 / st * (mas(ce, g("conn_burst_ma")?) + ls) } else { 0.0 };
    let ua = |mas_per_day: f64| mas_per_day / 86400.0 * 1000.0 / eff; // mA*s per day to uA at the battery
    let cap = g("battery_mah")?;
    let rows = vec![
        ("sleep: chip and module", (g("rest_ua")? + g("module_extra_ua")?) / eff_rest),
        ("sensor standby", g("sensor_rest_ua")? / eff_rest),
        ("wake: boot", ua(wakes * boot)),
        ("radio start", ua(radio_n * radio)),
        ("measure", ua(wakes * measure)),
        ("beacon", ua(wakes * beacon)),
        ("link sessions", ua(sessions * session)),
        ("bounded wait wake-ups", ua(bounded)),
        ("standing connection", ua(standing)),
        ("regulator quiescent", g("reg_iq_ua")?),
        ("battery self-discharge", cap * 1000.0 * g("selfdischarge_pct_year")? / 100.0 / 8766.0),
    ];
    let total_ua: f64 = rows.iter().map(|r| r.1).sum();
    let days = cap * g("battery_usable")? / (total_ua / 1000.0) / 24.0;
    let breakeven_s = p.get("light_rest_ua").map(|l| (boot + radio) / ((l - g("rest_ua").unwrap_or(0.0)) / 1000.0));
    Ok(Out { rows, total_ua, days, wake_mas: boot + measure + beacon + if beacon_n > 0.0 { radio } else { 0.0 }, steps, breakeven_s })
}

pub fn report(o: &Out) -> String {
    let mut s = String::new();
    for (name, ua) in &o.rows {
        s += &format!("{name:<26}{ua:>10.1} uA {:>5.1} %\n", ua / o.total_ua * 100.0);
    }
    s += &format!("{:<26}{:>10.1} uA\n", "TOTAL", o.total_ua);
    s += &format!("battery life: {:.0} days = {:.2} years -> one year: {}\n", o.days, o.days / 365.0, if o.days >= 365.0 { "yes" } else { "no" });
    s += &format!("one wake (boot, measure, beacon, and radio when there is a beacon): {:.2} mA*s at the load\n", o.wake_mas);
    let steps: Vec<String> = o.steps.iter().map(|(n, v)| format!("{n} {v:.2}")).collect();
    s += &format!("one link session: {:.2} mA*s = {}\n", o.steps.iter().map(|x| x.1).sum::<f64>(), steps.join(", "));
    if let Some(b) = o.breakeven_s.filter(|b| b.is_finite() && *b > 0.0) {
        s += &format!("deep sleep beats light sleep when the rest is longer than {b:.0} s\n");
    }
    s
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let run = || -> Result<String, String> {
        let file = args.get(1).ok_or("usage: power CASE.params [name=value ...]")?;
        let mut p = parse(&fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?)?;
        for a in &args[2..] {
            let (k, v) = a.split_once('=').ok_or(format!("{a}: want name=value"))?;
            p.insert(k.into(), v.parse().map_err(|_| format!("{a}: not a number"))?);
        }
        Ok(report(&model(&p)?))
    };
    match run() {
        Ok(s) => print!("{s}"),
        Err(e) => {
            eprintln!("power: {e}");
            exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = "battery_mah=1000\nbattery_usable=0.5\nselfdischarge_pct_year=0\nreg_eff=0.5\nreg_eff_rest=1\nreg_iq_ua=0
rest_ua=10\nmodule_extra_ua=0\nsensor_rest_ua=0\nmeasure_interval_s=10\nchanges_per_day=0\nheartbeat_s=86400\nwait_ma=0
wake_ms=100\nwake_ma=40\nradio_init_ms=0\nradio_init_ma=0\nmeasure_ms=0\ncpu_ma=0\nsensor_ma=0
beacon_bursts=0\nbeacon_interval_ms=20\nbeacon_burst_ms=2\nbeacon_burst_ma=100\nconn_interval_ms=30\nconn_burst_ms=2\nconn_burst_ma=100
link_adv_ms=0\nlink_connect_ms=0\nlink_handshake_ms=0\nlink_publish_ms=0\nlink_call_ms=0\nlink_close_ms=0\nlswake_ms=1\nlswake_ma=10";
    fn run(extra: &str) -> Out {
        let mut p = parse(BASE).unwrap();
        p.extend(parse(extra).unwrap()); // extra replaces the base values
        model(&p).unwrap()
    }
    #[test]
    fn parse_skips_comments_and_reports_errors() {
        let p = parse("# top\n\na = 1.5  # mA, [estimate]\nb=2\n").unwrap();
        assert_eq!((p["a"], p["b"]), (1.5, 2.0));
        assert!(parse("a = x").unwrap_err().contains("not a number"));
        assert!(parse("a = 1\na = 2").unwrap_err().contains("twice"));
        assert!(parse("just words").unwrap_err().contains("no '='"));
    }
    #[test]
    fn missing_parameter_is_named() {
        let p = parse("battery_mah = 1").unwrap();
        assert!(model(&p).unwrap_err().contains("reg_eff"));
    }
    #[test]
    fn boot_only_is_wake_energy_over_interval() {
        // 4 mA*s every 10 s = 0.4 mA at the load; the regulator at 50 % doubles it; plus 10 uA sleep.
        let o = run("");
        assert!((o.total_ua - 810.0).abs() < 1e-6, "{}", o.total_ua);
        // 1000 mAh * 0.5 usable / 0.81 mA = 617.28 h
        assert!((o.days * 24.0 - 500.0 / 0.81).abs() < 1e-6);
    }
    #[test]
    fn beacon_burst_costs_average_of_burst_and_wait() {
        // One 20 ms gap: 2 ms at 100 mA and 18 ms at 10 mA = 0.38 mA*s. Three gaps = 1.14 mA*s a wake.
        // 8640 wakes a day: 1.14 mA*s / 10 s = 0.114 mA at the load, 228 uA at the battery (eff 0.5).
        let o = run("beacon_bursts=3\nwait_ma=10");
        let beacon = o.rows.iter().find(|r| r.0 == "beacon").unwrap().1;
        assert!((beacon - 228.0).abs() < 1e-6, "{beacon}");
    }
    #[test]
    fn bound_costs_only_when_set() {
        assert_eq!(run("beacon_bursts=3").rows.iter().find(|r| r.0 == "bounded wait wake-ups").unwrap().1, 0.0);
        let b = run("beacon_bursts=3\nbound_ms=50");
        assert!(b.rows.iter().find(|r| r.0 == "bounded wait wake-ups").unwrap().1 > 0.0);
    }
    #[test]
    fn bound_read_as_a_due_time_cuts_the_rest() {
        // 20 wake-ups a second, each 1 ms * 10 mA = 0.01 mA*s: 0.2 mA at the load, 400 uA at eff 0.5.
        let b = run("bound_ms=50\nbound_rests=1");
        assert!((b.rows.iter().find(|r| r.0 == "bounded wait wake-ups").unwrap().1 - 400.0).abs() < 1e-6);
    }
    #[test]
    fn standing_connection_and_breakeven() {
        let o = run("standing_interval_ms=1000\nlight_rest_ua=250");
        let st = o.rows.iter().find(|r| r.0 == "standing connection").unwrap().1;
        assert!(st > 0.0);
        assert!((o.breakeven_s.unwrap() - 4.0 / 0.24).abs() < 1e-9); // 4 mA*s boot / 0.24 mA
    }
}
