//! Tests of the settings: the rows from the message Settings with the defaults of
//! firmware.yaml.

use crate::emit_settings::settings_hpp;
use crate::settings::{Kind, Row, rows};
use kiln_abi::irv1::{Enum, EnumValue, Field, File, Message, Node, Opt};

/// A node with this name.
fn node(name: &str) -> Node {
    Node {
        name: name.into(),
        ..Node::default()
    }
}

/// A field with this option value of buf.validate, as kiln gives it.
pub(crate) fn field(name: &str, number: i32, type_: &str, rules: &[u8]) -> Field {
    let mut node = node(&format!("x.v1.Settings.{name}"));
    if !rules.is_empty() {
        node.options.push(Opt {
            name: "buf.validate.field".into(),
            number: 1159,
            value: rules.to_vec(),
            span: None,
        });
    }
    Field {
        node,
        number,
        type_: type_.into(),
        type_name: if type_ == "enum" {
            "x.v1.Mode".into()
        } else {
            String::new()
        },
        cardinality: "singular".into(),
        ..Field::default()
    }
}

/// A proto file with these settings and an enum Mode of 0, 1 and 2.
pub(crate) fn file(fields: Vec<Field>) -> File {
    let values = [0, 1, 2].map(|number| EnumValue {
        number,
        ..EnumValue::default()
    });
    File {
        messages: vec![Message {
            node: node("x.v1.Settings"),
            fields,
            ..Message::default()
        }],
        enums: vec![Enum {
            node: node("x.v1.Mode"),
            values: values.into(),
            ..Enum::default()
        }],
        ..File::default()
    }
}

/// The rows of these fields with these lines in settings:.
pub(crate) fn read(fields: Vec<Field>, defaults: &str) -> Result<Vec<Row>, String> {
    let block = if defaults.is_empty() {
        String::new()
    } else {
        format!("settings:\n{defaults}")
    };
    let yaml = format!(
        "firmware: v1\nname: x\nproto: x.proto\ndevice_service: true\nbuild:\n  board: b\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n{block}"
    );
    let w = crate::read::read("f.yaml", &yaml).map_err(|e| e.to_string())?;
    rows(&w, &file(fields))
}

/// int32 = {gte: 1, lte: 3600}, as kiln gives it.
const TO_3600: &[u8] = &[0x1a, 5, 0x18, 0x90, 0x1c, 0x28, 1];

#[test]
fn each_type_has_its_member_its_range_and_its_default() {
    let mut code = field("code", 9, "bytes", &[0x7a, 4, 0x10, 4, 0x18, 16]);
    code.behavior.push("input_only".into());
    let got = read(
        vec![
            code,
            field("every", 1, "int32", TO_3600),
            field("on", 2, "bool", &[]),
            field("any", 3, "int32", &[]),
            field("big", 4, "int64", &[0x22, 2, 0x20, 0]), // gt: 0
            field("mode", 5, "enum", &[0x82, 1, 5, 0x10, 1, 0x22, 1, 0]), // defined_only, not_in: [0]
        ],
        "  every: 30\n  on: true\n  any: -7\n  big: 1\n  mode: 2\n",
    )
    .expect("rows");
    let short: Vec<_> = got
        .iter()
        .map(|r| (r.number, r.kind, r.secret, r.min, r.max, r.default))
        .collect();
    assert_eq!(
        short,
        [
            (1, Kind::Signed, false, 1, 3600, 30),
            (2, Kind::Flag, false, 0, 1, 1),
            (3, Kind::Signed, false, i32::MIN.into(), i32::MAX.into(), -7),
            (4, Kind::Unsigned, false, 1, 4_294_967_295, 1),
            (5, Kind::Signed, false, 1, 2, 2),
            (9, Kind::Bytes, true, 4, 16, 0),
        ]
    );
    let text = settings_hpp("x", &got, "// head");
    assert!(
        text.contains(
            "{setting::any, tpp::fw::SettingKind::Signed, false, INT32_MIN, 2147483647, -7},"
        ),
        "{text}"
    );
    assert!(
        text.contains("code = 9;  ///< 4 to 16 bytes, secret."),
        "{text}"
    );
}

/// Checks that these settings are refused with a message that has this text.
pub(crate) fn refused(f: Field, defaults: &str, want: &str) {
    let e = read(vec![f], defaults).expect_err("refused");
    assert!(e.contains(want), "{e}");
}

#[test]
fn a_default_must_be_there_and_in_the_range() {
    let every = || field("every", 1, "int32", TO_3600);
    refused(
        every(),
        "",
        "settings.every is missing: write its default, 1 to 3600",
    );
    refused(
        every(),
        "  every: 0\n",
        "f.yaml:15: settings.every is 0, outside the range of the proto, 1 to 3600.",
    );
    refused(every(), "  every: true\n", "must be a whole number");
    refused(
        every(),
        "  every: 5\n  evry: 6\n",
        "f.yaml:16: settings.evry is no field",
    );
    refused(
        field("on", 1, "bool", &[]),
        "  on: 1\n",
        "must be true or false",
    );
    let b = field("label", 1, "bytes", &[0x7a, 2, 0x18, 8]);
    refused(b, "  label: 1\n", "has type bytes");
}
