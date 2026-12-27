//! Tests of the YAML reader: what it accepts, and each thing it refuses.

use crate::yaml::{self, Node, Value};

/// Reads text as the file f.yaml and returns the error text, which must exist.
fn fails(text: &str) -> String {
    yaml::parse("f.yaml", text)
        .expect_err("the reader accepted text it must refuse")
        .to_string()
}

/// Reads one of the real files of the firmware repository.
fn real(name: &str) -> Node {
    let path = format!(
        "{}/../examples/{name}/firmware.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    yaml::parse(name, &text).unwrap_or_else(|e| panic!("{e}"))
}

/// Returns the entries of a map node.
fn entries(n: &Node) -> &[yaml::Entry] {
    match &n.value {
        Value::Map(m) => m,
        other => panic!("not a map: {other:?}"),
    }
}

#[test]
fn reads_the_blink_file() {
    let root = real("blink");
    let keys: Vec<&str> = entries(&root).iter().map(|e| e.key.as_str()).collect();
    assert_eq!(keys[..3], ["firmware", "name", "proto"]);
    let wiring = entries(&entries(&root)[keys.len() - 1].node)[0].clone();
    assert_eq!(wiring.key, "led");
    assert!(entries(&wiring.node).iter().any(|e| e.key == "pin"));
}

#[test]
fn reads_the_parking_file() {
    let root = real("parking");
    let keys: Vec<&str> = entries(&root).iter().map(|e| e.key.as_str()).collect();
    assert!(keys.contains(&"settings") && keys.contains(&"link") && keys.contains(&"pins"));
    let build = entries(&root)
        .iter()
        .find(|e| e.key == "build")
        .expect("build");
    let transports = entries(&build.node)
        .iter()
        .find(|e| e.key == "transports")
        .expect("transports");
    assert!(matches!(&transports.node.value, Value::List(l) if l.len() == 1));
}

#[test]
fn reads_scalars_quotes_lists_and_comments() {
    let text = "# comment\na: 1  # note\nb:\n  c: \"x # y\"\n  d: 'it''s'\n  e: [p, \"q r\", 3]\nf: don't\ng:\n";
    let root = yaml::parse("f.yaml", text).expect("reads");
    let m = entries(&root);
    let b = entries(&m[1].node);
    assert_eq!((m[0].key.as_str(), m[0].pos.line), ("a", 2));
    let text_of = |n: &Node| match &n.value {
        Value::Scalar(s) => s.text.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(text_of(&m[0].node), "1");
    assert_eq!(text_of(&b[0].node), "x # y");
    assert_eq!(text_of(&b[1].node), "it's");
    assert!(matches!(&b[2].node.value, Value::List(l) if l.len() == 3));
    assert_eq!(text_of(&m[2].node), "don't");
    assert_eq!(text_of(&m[3].node), "");
}

#[test]
fn refuses_a_tab() {
    assert!(fails("a:\n\tb: 1\n").starts_with("f.yaml:2:1: a tab character"));
}

#[test]
fn refuses_an_anchor_an_alias_and_a_tag() {
    assert!(fails("a: &x 1\n").starts_with("f.yaml:1:4: an anchor"));
    assert!(fails("a: *x\n").starts_with("f.yaml:1:4: an alias"));
    assert!(fails("a: !!str 1\n").starts_with("f.yaml:1:4: a tag"));
}

#[test]
fn refuses_a_block_scalar() {
    assert!(fails("a: |\n  x\n").starts_with("f.yaml:1:4: a block scalar"));
}

#[test]
fn refuses_a_block_list_and_a_flow_map() {
    assert!(fails("a:\n  - b\n").starts_with("f.yaml:2:3: a block list"));
    assert!(fails("a: {b: 1}\n").starts_with("f.yaml:1:4: a map in braces"));
}

#[test]
fn refuses_several_documents_and_directives() {
    assert!(fails("a: 1\n---\nb: 2\n").starts_with("f.yaml:2:1: a document marker"));
    assert!(fails("%YAML 1.2\na: 1\n").starts_with("f.yaml:1:1: a directive"));
}

#[test]
fn refuses_a_key_written_twice() {
    assert!(fails("a: 1\nb: 2\na: 3\n").starts_with("f.yaml:3:1: the key `a` is written twice"));
}

#[test]
fn refuses_bad_indentation() {
    assert!(fails("a: 1\n  b: 2\n").starts_with("f.yaml:2:3: indented deeper"));
    assert!(fails("  a: 1\n").starts_with("f.yaml:1:3: the first key must start in column 1"));
}

#[test]
fn refuses_broken_lists_and_strings() {
    assert!(fails("a: [b, c\n").starts_with("f.yaml:1:4: a list with no"));
    assert!(fails("a: [b, [c]]\n").starts_with("f.yaml:1:8: a list or a map inside a list"));
    assert!(fails("a: [b,, c]\n").starts_with("f.yaml:1:7: an empty or unsupported item"));
    assert!(fails("a: [b] c\n").starts_with("f.yaml:1:8: text after the closing"));
    assert!(fails("a: \"x\n").starts_with("f.yaml:1:4: a string with no closing quote"));
    assert!(fails("a: \"x\" y\n").starts_with("f.yaml:1:7: text after the closing quote"));
    assert!(fails("a: \"\\q\"\n").starts_with("f.yaml:1:5: an escape other than"));
}

#[test]
fn refuses_a_colon_in_a_value_and_a_line_with_no_key() {
    assert!(fails("a: b: c\n").starts_with("f.yaml:1:5: a `:` inside a value"));
    assert!(fails("a\n").starts_with("f.yaml:1:1: expected `key: value`"));
    assert!(fails("a b: 1\n").starts_with("f.yaml:1:2: a character that a key cannot hold"));
}

#[test]
fn refuses_an_empty_file_and_a_byte_order_mark() {
    assert_eq!(fails("# nothing\n"), "f.yaml:1:1: the file is empty.");
    assert!(fails("\u{feff}a: 1\n").starts_with("f.yaml:1:1: a byte order mark"));
}

#[test]
fn refuses_nesting_that_is_too_deep() {
    let mut text = String::new();
    for i in 0..20 {
        text.push_str(&format!("{}k{i}:\n", "  ".repeat(i)));
    }
    assert!(fails(&text).contains("nesting deeper than 16 levels"));
}

#[test]
fn never_panics_on_damaged_input() {
    let path = format!(
        "{}/../examples/parking/firmware.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).expect("reads the parking file");
    for (i, _) in text.char_indices() {
        let _ = crate::read::read("f.yaml", &text[..i]);
        let cut = format!(
            "{}{}",
            &text[..i],
            text[i..].chars().skip(1).collect::<String>()
        );
        let _ = crate::read::read("f.yaml", &cut);
        let _ = crate::read::read("f.yaml", &text[i..]);
    }
}
