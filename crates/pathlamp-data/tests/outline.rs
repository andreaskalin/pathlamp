//! The outline of a data text (code 6, format-outline): the keys of
//! JSON and the elements of XML, by depth, with the offset of each.

use pathlamp_data::{Entry, Kind, outline};
use proptest::prelude::*;

fn names(entries: &[Entry]) -> Vec<(u8, &str)> {
    entries.iter().map(|e| (e.level, e.name.as_str())).collect()
}

#[test]
fn keys_are_listed_by_depth_with_their_offsets() {
    let text = r#"{"a":{"b":1,"c":{"d":2}},"e":[1,2]}"#;
    let entries = outline(text, Kind::Json, 3);
    assert_eq!(
        names(&entries),
        [(1, "a"), (2, "b"), (2, "c"), (3, "d"), (1, "e")]
    );
    for entry in &entries {
        assert_eq!(
            &text[entry.offset..entry.offset + entry.name.len() + 2],
            format!("\"{}\"", entry.name)
        );
    }
}

#[test]
fn the_depth_limits_the_keys() {
    let text = r#"{"a":{"b":{"c":{"d":1}}}}"#;
    assert_eq!(names(&outline(text, Kind::Json, 1)), [(1, "a")]);
    assert_eq!(names(&outline(text, Kind::Json, 2)), [(1, "a"), (2, "b")]);
    assert_eq!(outline(text, Kind::Json, 4).len(), 4);
}

#[test]
fn objects_and_arrays_in_an_array_are_listed_by_position() {
    let text = r#"[{"id":1},5,{"id":2},[7,{"x":0}]]"#;
    assert_eq!(
        names(&outline(text, Kind::Json, 3)),
        [
            (1, "[0]"),
            (2, "id"),
            (1, "[2]"),
            (2, "id"),
            (1, "[3]"),
            (2, "[1]"),
            (3, "x")
        ]
    );
    assert_eq!(outline(text, Kind::Json, 3)[0].offset, 1);
}

#[test]
fn a_key_is_as_written_and_a_bracket_in_a_string_is_no_structure() {
    let text = r#"{"a\"b":"{\"no\":1}","é":[]}"#;
    assert_eq!(
        names(&outline(text, Kind::Json, 3)),
        [(1, r#"a\"b"#), (1, "é")]
    );
}

#[test]
fn a_byte_order_mark_and_white_space_are_skipped() {
    let text = "\u{feff}{\n  \"a\": 1,\n  \"b\": 2\n}\n";
    let entries = outline(text, Kind::Json, 3);
    assert_eq!(names(&entries), [(1, "a"), (1, "b")]);
    assert_eq!(&text[entries[1].offset..entries[1].offset + 3], "\"b\"");
}

#[test]
fn more_than_the_cap_ends_with_how_many_are_left() {
    let items: Vec<String> = (0..2_500).map(|n| format!("\"k{n}\":{n}")).collect();
    let text = format!("{{{}}}", items.join(","));
    let entries = outline(&text, Kind::Json, 3);
    assert_eq!(entries.len(), 2_001);
    let last = entries.last().unwrap();
    assert_eq!(last.name, "… 500 more");
    assert_eq!(last.level, 1);
    assert_eq!(&text[last.offset..last.offset + 7], "\"k2000\"");
    assert_eq!(entries[1_999].name, "k1999");
}

#[test]
fn exactly_the_cap_has_no_more_entry() {
    let items: Vec<String> = (0..2_000).map(|n| format!("\"k{n}\":0")).collect();
    let text = format!("{{{}}}", items.join(","));
    let entries = outline(&text, Kind::Json, 3);
    assert_eq!(entries.len(), 2_000);
    assert_eq!(entries.last().unwrap().name, "k1999");
}

#[test]
fn invalid_json_json_lines_and_other_text_have_none() {
    assert!(outline(r#"{"a":1,"#, Kind::Json, 3).is_empty());
    assert!(outline("{\"a\":1}\n{\"b\":2}\n", Kind::JsonLines, 3).is_empty());
    assert!(outline("<a><b></a>", Kind::Xml, 3).is_empty());
}

#[test]
fn xml_elements_are_listed_by_name_and_depth() {
    let text = "<?xml version=\"1.0\"?>\n<!-- <no/> -->\n<root a=\"1>2\">\n  <item><name>x</name><![CDATA[<no>]]></item>\n  <empty/>\n</root>\n";
    let entries = outline(text, Kind::Xml, 3);
    assert_eq!(
        names(&entries),
        [(1, "root"), (2, "item"), (3, "name"), (2, "empty")]
    );
    for entry in &entries {
        assert_eq!(
            &text[entry.offset..entry.offset + 1 + entry.name.len()],
            format!("<{}", entry.name)
        );
    }
    assert_eq!(names(&outline(text, Kind::Xml, 2)).len(), 3);
}

#[test]
fn xml_is_capped_too() {
    let items = "<i/>".repeat(2_100);
    let text = format!("<r>{items}</r>");
    let entries = outline(&text, Kind::Xml, 3);
    assert_eq!(entries.len(), 2_001);
    assert_eq!(entries.last().unwrap().name, "… 101 more");
}

fn value(depth: u32) -> BoxedStrategy<String> {
    let leaf = prop_oneof![
        Just("1".to_owned()),
        Just("\"s\"".to_owned()),
        Just("null".to_owned())
    ];
    if depth == 0 {
        return leaf.boxed();
    }
    prop_oneof![
        leaf,
        prop::collection::vec(value(depth - 1), 0..4).prop_map(|v| format!("[{}]", v.join(","))),
        prop::collection::vec(("[a-z]{1,4}", value(depth - 1)), 0..4).prop_map(|v| {
            let members: Vec<String> = v.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
            format!("{{{}}}", members.join(","))
        }),
    ]
    .boxed()
}

proptest! {
    /// The outline of a valid text is the same whether it is on one line
    /// or indented, up to the offsets, and its offsets are in order.
    #[test]
    fn indenting_changes_no_name_and_offsets_ascend(v in value(4)) {
        let spaced = v.replace(',', ",\n    ").replace(':', ": ");
        let one = outline(&v, Kind::Json, 3);
        let two = outline(&spaced, Kind::Json, 3);
        prop_assert_eq!(names(&one), names(&two));
        prop_assert!(one.windows(2).all(|w| w[0].offset < w[1].offset));
    }

    /// No text makes it panic.
    #[test]
    fn no_text_panics(text in "\\PC{0,60}", depth in 1u8..=16) {
        for kind in [Kind::Json, Kind::JsonLines, Kind::Xml] {
            let _ = outline(&text, kind, depth);
        }
    }
}

#[test]
fn a_string_element_counts_in_the_index_of_the_containers_after_it() {
    let text = r#"["a","b",{"x":1},[2],3,{"y":2}]"#;
    assert_eq!(
        names(&outline(text, Kind::Json, 2)),
        [(1, "[2]"), (2, "x"), (1, "[3]"), (1, "[5]"), (2, "y")]
    );
}

#[test]
fn a_number_or_literal_element_counts_once_in_the_index() {
    let text = r#"[10,-1.5e+3,true,null,false,{"a":1}]"#;
    assert_eq!(names(&outline(text, Kind::Json, 2)), [(1, "[5]"), (2, "a")]);
    let text = r#"[1,2,{"a":1}]"#;
    assert_eq!(names(&outline(text, Kind::Json, 2)), [(1, "[2]"), (2, "a")]);
}

#[test]
fn xml_elements_after_adjacent_comments_are_listed() {
    let text = "<a><!-- x --><!-- <no/> --><b/></a>";
    assert_eq!(names(&outline(text, Kind::Xml, 3)), [(1, "a"), (2, "b")]);
}

#[test]
fn xml_elements_after_adjacent_cdata_sections_are_listed() {
    let text = "<a><![CDATA[x]]><![CDATA[<no/>]]><b/></a>";
    assert_eq!(names(&outline(text, Kind::Xml, 3)), [(1, "a"), (2, "b")]);
}

#[test]
fn xml_elements_after_short_processing_instructions_are_listed() {
    let text = "<root><?p?><b/><?q?><c/></root>";
    assert_eq!(
        names(&outline(text, Kind::Xml, 3)),
        [(1, "root"), (2, "b"), (2, "c")]
    );
}

#[test]
fn xml_elements_after_a_doctype_that_follows_the_declaration_are_listed() {
    let text = "<?xml version=\"1.0\"?><!DOCTYPE a [<!ENTITY e \"x\">]><a><b/></a>";
    assert_eq!(names(&outline(text, Kind::Xml, 3)), [(1, "a"), (2, "b")]);
}
