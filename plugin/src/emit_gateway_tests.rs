//! Tests of the gateway's two files and of the key `gateway:`.

use crate::emit_gateway::{handlers, snake, table};
use crate::emit_tests::file;
use crate::read::read;

/// A contract with one method, spelled as Link's plugin does.
const CONTRACT: &str = r#"{
  "channels_needed": 3,
  "digests": ["00000000", "9515cb6a"],
  "max_message": 244,
  "schema_digest": {"hex": "8e9ad976", "u32": 1993972366},
  "services": [{"items": [
    {"channel": 1, "deadline_ms": 9, "full_name": "x.v1.Svc.GetAll", "id": 40, "input": {"full_name": "x", "max_size": 1}},
    {"channel": 2, "deadline_ms": 5000, "direction": "host_to_device", "full_name": "x.v1.Svc.Get", "id": 34, "input": {"full_name": "x.v1.Req", "max_size": 10}, "output": {"max_size": 55}}
  ]}]
}"#;

/// firmware.yaml with these transports and lines.
fn yaml(transports: &str, more: &str) -> String {
    format!(
        "firmware: v1\nname: x\nproto: proto/x.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [{transports}]\nwiring:\n  led:\n    part: led\n    kind: gpio\n    pin: 4\n    safe: \"off\"\n{more}"
    )
}

#[test]
fn the_table_has_the_numbers_of_the_contract() {
    let text = table(&file().services[0], CONTRACT, "// head").expect("a table");
    assert!(text.starts_with("// head\n"), "{text}");
    assert!(
        text.contains("digests: &[0x00000000, 0x6acb1595]"),
        "{text}"
    );
    assert!(text.contains("schema: 0x76d99a8e"), "{text}");
    let row = "pub static GET: Method = Method {\n    name: \"x.v1.Svc.Get\",\n    kind: Kind::Unary,\n    id: 34,\n    channel: 2,\n    deadline_ms: 5000,\n    max_request: 10,\n};";
    assert!(text.contains(row), "{text}");
}

#[test]
fn each_method_has_a_handler() {
    let text = handlers(&file().services[0], "// head");
    let want =
        "all.svc = all\n        .svc\n        .get(bridge.unary(&table::GET, \"x.v1.Req\"));";
    assert!(text.contains(want), "{text}");
    assert_eq!(snake("SwitchLed"), "switch_led");
}

#[test]
fn a_stream_has_its_kind_and_a_topic_is_refused() {
    let mut f = file();
    let e = table(&f.services[0], "{}", "").expect_err("no contract");
    assert!(e.contains("no digests"), "{e}");
    let topic = CONTRACT.replace("host_to_device", "device_to_host");
    let e = table(&f.services[0], &topic, "").expect_err("a topic");
    assert!(e.contains("x.v1.Svc.Get is a topic"), "{e}");
    for (requests, answers, kind, function) in [
        (false, true, "ReplyStream", "reply_stream"),
        (true, false, "RequestStream", "request_stream"),
        (true, true, "BothStreams", "both_streams"),
    ] {
        let m = &mut f.services[0].methods[0];
        (m.client_streaming, m.server_streaming) = (requests, answers);
        let text = table(&f.services[0], CONTRACT, "").expect("a table");
        assert!(text.contains(&format!("kind: Kind::{kind},")), "{text}");
        let text = handlers(&f.services[0], "");
        assert!(text.contains(&format!(".get(bridge.{function}(")), "{text}");
    }
}

#[test]
fn the_switch_is_off_until_firmware_yaml_says_it() {
    let ask = |transports: &str, more: &str| read("t.yaml", &yaml(transports, more));
    assert!(!ask("serial", "").expect("read").gateway.value);
    assert!(
        ask("serial", "gateway: true\n")
            .expect("read")
            .gateway
            .value
    );
    assert!(ask("bluetooth", "gateway: false\n").is_ok());
    let e = ask("bluetooth", "gateway: true\n").expect_err("no cable");
    assert!(
        e.to_string().contains("over a cable") && e.to_string().contains("t.yaml:14"),
        "{e}"
    );
    assert!(ask("serial", "gateway: yes\n").is_err());
}
