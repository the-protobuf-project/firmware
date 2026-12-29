//! Tests of the message Remembered: what may be in it, and when the shape changes.

use crate::remembered::{Type, Value, values};
use crate::settings_tests::field;
use kiln_abi::irv1::{Enum, EnumValue, Field, File, Message, Method, Service};

/// (buf.validate.field).string.max_bytes = 8, as kiln gives it.
const MAX_8: &[u8] = &[0x72, 2, 0x28, 8];

/// A message with this name.
fn message(name: &str, fields: Vec<Field>) -> Message {
    let mut m = Message {
        fields,
        ..Message::default()
    };
    m.node.name = format!("x.v1.{name}");
    m
}

/// A field of this type of the file.
fn of(name: &str, number: i32, type_: &str, type_name: &str) -> Field {
    Field {
        type_name: format!("x.v1.{type_name}"),
        ..field(name, number, type_, &[])
    }
}

/// A proto with these fields in Remembered, a message Req that a method carries, a message Loose that none does, and an enum Mode.
fn file(fields: Vec<Field>) -> File {
    let mut mode = Enum::default();
    mode.node.name = "x.v1.Mode".into();
    mode.values = [0, 1]
        .map(|number| EnumValue {
            number,
            ..EnumValue::default()
        })
        .into();
    let method = Method {
        input: "x.v1.Req".into(),
        output: "x.v1.Req".into(),
        ..Method::default()
    };
    let mut f = File {
        package: "x.v1".into(),
        messages: vec![
            message("Remembered", fields),
            message("Req", vec![field("text", 1, "string", MAX_8)]),
            message("Loose", vec![field("text", 1, "string", MAX_8)]),
            message("Plain", vec![field("n", 1, "int32", &[])]),
            message("Self", vec![of("inner", 1, "message", "Self")]),
        ],
        enums: vec![mode],
        services: vec![Service {
            methods: vec![method],
            ..Service::default()
        }],
        ..File::default()
    };
    f.node.name = "x.proto".into();
    f
}

/// The only value of a proto with this field.
fn one(f: Field) -> Value {
    values(&file(vec![f])).expect("values").remove(0)
}

/// Checks that these fields are refused with a message that has this text.
fn refused(fields: Vec<Field>, want: &str) {
    let e = values(&file(fields)).expect_err("refused");
    assert!(
        e.starts_with("x.proto: Remembered") && e.contains(want),
        "{e}"
    );
}

#[test]
fn each_kind_has_its_type_and_the_order_is_that_of_the_numbers() {
    let got = values(&file(vec![
        of("mode", 9, "enum", "Mode"),
        field("label", 3, "string", MAX_8),
        of("req", 2, "message", "Req"),
        field("speed", 1, "sint32", &[]),
    ]))
    .expect("values");
    let got: Vec<_> = got.into_iter().map(|v| (v.number, v.ty)).collect();
    let named = |n: &str| Type::Named(n.into());
    assert_eq!(
        got,
        [
            (1, Type::Scalar("int32_t")),
            (2, named("x_v1_Req")),
            (3, Type::Text(9)),
            (9, named("x_v1_Mode")),
        ]
    );
}

#[test]
fn a_proto_without_the_message_remembers_nothing() {
    let mut f = file(vec![field("a", 1, "int32", &[])]);
    f.messages[0].node.name = "x.v1.Reminder".into();
    assert_eq!(values(&f), Ok(Vec::new()));
}

#[test]
fn the_shape_changes_with_the_type_and_its_rules_and_not_with_a_name() {
    let base = one(field("a", 1, "int32", &[])).shape;
    assert_eq!(one(field("b", 2, "int32", &[])).shape, base);
    assert_ne!(one(field("a", 1, "bool", &[])).shape, base);
    assert_ne!(one(field("a", 1, "int32", &[0x1a, 2, 0x28, 1])).shape, base);
    let mut f = file(vec![of("p", 1, "message", "Plain")]);
    let before = values(&f).expect("values")[0].shape;
    f.messages[3].fields[0].node.name = "x.v1.Plain.renamed".into();
    assert_eq!(values(&f).expect("values")[0].shape, before);
    f.messages[3].fields[0].number = 2;
    assert_ne!(values(&f).expect("values")[0].shape, before);
    let mut f = file(vec![of("m", 1, "enum", "Mode")]);
    let before = values(&f).expect("values")[0].shape;
    f.enums[0].values.pop();
    assert_ne!(values(&f).expect("values")[0].shape, before);
}

#[test]
fn what_has_no_fixed_size_is_refused() {
    refused(
        vec![field("s", 1, "string", &[])],
        "max_bytes, from 1 to 229",
    );
    refused(
        vec![field("s", 1, "string", &[0x72, 3, 0x28, 0xe6, 1])],
        "from 1 to 229",
    );
    refused(vec![field("b", 1, "bytes", &[])], "its type is bytes");
    refused(vec![of("l", 1, "message", "Loose")], "no method carries");
    refused(vec![of("l", 1, "message", "Self")], "contains itself");
    refused(vec![of("l", 1, "message", "Else")], "in the same file");
    refused(vec![of("l", 1, "enum", "Else")], "in the same file");
    let mut list = field("l", 1, "int32", &[]);
    list.cardinality = "repeated".into();
    refused(vec![list], "is one value");
    let mut choice = field("l", 1, "int32", &[]);
    choice.oneof = "kind".into();
    refused(vec![choice], "is one value");
}

#[test]
fn the_name_the_number_and_the_count_have_limits() {
    refused(vec![field("store", 1, "bool", &[])], "cannot be used");
    refused(vec![field("Upper", 1, "bool", &[])], "lower case");
    refused(vec![field("a", 1000, "bool", &[])], "above 999");
    let five = (1..=5).map(|n| field(&format!("a{n}"), n, "bool", &[]));
    refused(five.collect(), "at most 4 values");
}

#[test]
fn with_a_claim_the_values_follow_it_and_without_one_they_are_only_loaded() {
    let base = "#include \"tpp/firmware.hpp\"\n  tpp::fw::Store store;  ///< Values that survive a restart.\n    return st ? this->bind_runner(conn, runner) : st;\n";
    let all = [one(field("speed", 1, "int32", &[]))];
    let p = crate::emit_model::Proj::default();
    let add = |claim| crate::emit_remembered::add(base.into(), &p, &all, claim).expect("added");
    let with = add(true);
    let hook = with.find("claim.on_remembered(").expect("the hook");
    let load = with
        .find("remembered.speed.load(runner, claim.kept());")
        .expect("the load");
    assert!(
        hook < load && with.contains("remembered.speed.follow(counts);"),
        "{with}"
    );
    let without = add(false);
    assert!(
        without.contains("    remembered.speed.load(runner);\n") && !without.contains("claim"),
        "{without}"
    );
}
