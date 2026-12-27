//! Tests of the application files, from a graph built by hand.

use crate::emit::app;
use crate::emit_model::project;
use kiln_abi::irv1;

/// A file with one service, one method and a singleton resource.
pub(crate) fn file() -> irv1::File {
    let mut f = irv1::File {
        package: "x.v1".into(),
        ..Default::default()
    };
    f.node.name = "x/v1/x.proto".into();
    let mut s = irv1::Service::default();
    s.node.name = "x.v1.Svc".into();
    let mut m = irv1::Method {
        input: "x.v1.Req".into(),
        output: "x.v1.Res".into(),
        ..Default::default()
    };
    m.node.name = "x.v1.Svc.Get".into();
    s.methods.push(m);
    f.services.push(s);
    for n in ["Req", "Res"] {
        let mut m = irv1::Message::default();
        m.node.name = format!("x.v1.{n}");
        let mut field = irv1::Field::default();
        field.node.name = format!("x.v1.{n}.name");
        m.fields.push(field);
        if n == "Res" {
            m.resource = Some(irv1::Resource {
                patterns: vec!["thing".into()],
                ..Default::default()
            });
        }
        f.messages.push(m);
    }
    f
}

/// Builds the app text for the part kind.
fn text(kind: &str) -> String {
    let y = format!(
        "firmware: v1\nname: x\nproto: x.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    kind: {kind}\n    pin: 4\n    safe: \"off\"\n"
    );
    let w = crate::read::read("t.yaml", &y).expect("reads");
    app(
        &project(&file(), "{\"max_message\": 244}", &w).expect("project"),
        "//",
    )
}

#[test]
fn gpio_gives_led_and_ws2812_gives_rgb_led() {
    assert!(text("gpio").contains("tpp::fw::Led led{::x::kWiring[0]};"));
    assert!(text("ws2812").contains("tpp::fw::RgbLed led{::x::kWiring[0]};"));
}

#[test]
fn a_singleton_is_named_and_checked_for_any_project() {
    let t = text("gpio");
    assert!(t.contains("std::memcpy(l.name, \"thing\", 6);"));
    assert!(t.contains("IsRes(q.name) ? app->Get(q, l)"));
    assert!(t.contains("class XApp : public tpp::fw::AppBase<App>"));
    assert!(t.contains("tpp::link::Status wire(tpp::fw::Runner& runner)"));
}

#[test]
fn ws2812_has_no_active_level() {
    let y = "firmware: v1\nname: x\nproto: x.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    kind: ws2812\n    pin: 4\n    active: low\n    safe: \"off\"\n";
    let w = crate::read::read("t.yaml", y).expect("reads");
    let e: Vec<String> = crate::check::check(&w, &crate::check::Rules::default())
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(
        e[0].contains("wiring.led.active must be high for kind ws2812"),
        "{e:?}"
    );
}

#[test]
fn removed_ids_of_the_lock_get_their_handler_entries() {
    let w = crate::read::read(
        "t.yaml",
        &format!(
            "{}  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n",
            crate::parts_tests::HEAD
        ),
    )
    .expect("reads");
    let limits = |removed: bool| {
        let c = format!("{{\"max_message\": 244, \"entries\": [{{\"removed\": {removed}}}]}}");
        let p = crate::emit_model::project(&crate::parts_tests::graph(), &c, &w).expect("project");
        crate::emit::app(&p, "//")
    };
    assert!(limits(false).contains(".handlers = link::Svc::kHandlersNeeded, .stream"));
    let t = limits(true);
    let sum = ".handlers = link::Svc::kHandlersNeeded + x_table::kRetired.size(), .stream";
    assert!(t.contains(sum), "{t}");
    let p = crate::emit_model::Proj {
        service: "Svc".into(),
        ..Default::default()
    };
    let t = crate::claim::add(t, &p, "led").expect("claim");
    let sum = "kHandlersNeeded + tpp::fw::kClaimHandlers + x_table::kRetired.size(), .stream";
    assert!(t.contains(sum), "{t}");
}
