//! `shown`: the rows of a plan as text, cut to a range of the source.

mod common;

use common::{all_rows, row_text};
use pathlamp_data::{Kind, plan, shown};
use proptest::prelude::*;
use serde_json::Value;

fn of(text: &str, kind: Kind, start: usize, end: usize) -> String {
    shown(text, &plan(text, kind).unwrap(), start..end)
}

fn whole(text: &str, kind: Kind) -> String {
    of(text, kind, 0, text.len())
}

#[test]
fn a_whole_value_is_its_rows_indented_with_a_space_after_each_colon() {
    let text = r#"{"a":[1,2],"b":{"c":null},"d":[]}"#;
    assert_eq!(
        whole(text, Kind::Json),
        "{\n  \"a\": [\n    1,\n    2\n  ],\n  \"b\": {\n    \"c\": null\n  },\n  \"d\": []\n}"
    );
}

#[test]
fn white_space_of_the_source_is_not_shown() {
    let text = "  {\n\"a\" :\t1 ,\r\n \"b\":2}\n";
    assert_eq!(whole(text, Kind::Json), "{\n  \"a\": 1,\n  \"b\": 2\n}");
}

#[test]
fn a_selection_that_starts_inside_a_row_has_no_indent_on_its_first_row() {
    let text = r#"{"alpha":[10,20,30]}"#;
    let start = text.find("20").unwrap() + 1;
    assert_eq!(
        of(text, Kind::Json, start, text.len()),
        "0,\n    30\n  ]\n}"
    );
}

#[test]
fn a_row_that_starts_in_the_range_has_its_indent_and_one_cut_by_the_end_has_the_rest_of_it() {
    let text = r#"{"alpha":[10,20,30]}"#;
    let start = text.find("10").unwrap();
    let end = text.find("30").unwrap() + 1;
    assert_eq!(of(text, Kind::Json, start, end), "    10,\n    20,\n    3");
}

#[test]
fn a_range_inside_one_string_is_those_characters_only() {
    let text = r#"{"alpha":"beta gamma"}"#;
    let start = text.find("beta").unwrap();
    assert_eq!(of(text, Kind::Json, start, start + 9), "beta gamm");
}

#[test]
fn the_space_after_a_colon_is_there_when_both_sides_are_in_the_range() {
    let text = r#"{"alpha":1}"#;
    assert_eq!(of(text, Kind::Json, 2, text.len() - 1), "alpha\": 1");
}

#[test]
fn an_empty_range_is_empty() {
    let text = r#"{"a":1}"#;
    assert_eq!(of(text, Kind::Json, 3, 3), "");
}

#[test]
fn json_lines_rows_follow_each_other_with_no_marker_and_no_blank_line_above() {
    let text = "{\"a\":1}\nnot data { \n{\"b\":[2]}\n";
    assert_eq!(
        whole(text, Kind::JsonLines),
        "{\n  \"a\": 1\n}\nnot data {\u{20}\n{\n  \"b\": [\n    2\n  ]\n}"
    );
}

#[test]
fn an_empty_line_is_an_empty_row() {
    let text = "{\"a\":1}\n\n{\"b\":2}\n";
    assert_eq!(
        whole(text, Kind::JsonLines),
        "{\n  \"a\": 1\n}\n\n{\n  \"b\": 2\n}"
    );
}

fn text_strategy() -> impl Strategy<Value = String> {
    "[ -~é\u{1f600}\n\t\"\\\\]{0,8}"
}

fn value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (-999i64..1000).prop_map(Value::from),
        (-1000i32..1000).prop_map(|n| Value::from(f64::from(n) / 8.0)),
        text_strategy().prop_map(Value::String),
    ];
    leaf.prop_recursive(4, 40, 5, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
            prop::collection::vec((text_strategy(), inner), 0..5)
                .prop_map(|kv| Value::Object(kv.into_iter().collect())),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Pasting what a selection of a whole value copies gives the same
    /// value, from the compact and from the indented form.
    #[test]
    fn a_whole_value_shown_parses_to_the_same_value(v in value()) {
        for text in [
            serde_json::to_string(&v).unwrap(),
            serde_json::to_string_pretty(&v).unwrap(),
        ] {
            let plan = plan(&text, Kind::Json).unwrap();
            let copied = shown(&text, &plan, 0..text.len());
            let back: Value = serde_json::from_str(&copied)
                .map_err(|e| TestCaseError::fail(format!("{e}: {copied:?} from {text:?}")))?;
            prop_assert_eq!(&back, &v);
        }
    }

    /// The whole text shown is the plan's rows, one per line, each at
    /// its depth.
    #[test]
    fn the_whole_text_is_the_rows_each_at_its_indent(v in value()) {
        let text = serde_json::to_string(&v).unwrap();
        let plan = plan(&text, Kind::Json).unwrap();
        let want: Vec<String> = all_rows(&plan, &text)
            .iter()
            .flat_map(|(_, rows)| rows.iter())
            .map(|row| format!("{}{}", "  ".repeat(row.depth), row_text(&text, row)))
            .collect();
        prop_assert_eq!(shown(&text, &plan, 0..text.len()), want.join("\n"));
    }

    /// A cut never shows more than the whole does, and never breaks a
    /// character.
    #[test]
    fn a_cut_is_part_of_the_whole(v in value(), a in any::<prop::sample::Index>(), b in any::<prop::sample::Index>()) {
        let text = serde_json::to_string(&v).unwrap();
        let plan = plan(&text, Kind::Json).unwrap();
        let mut cuts = [a.index(text.len() + 1), b.index(text.len() + 1)];
        cuts.sort_unstable();
        while !text.is_char_boundary(cuts[0]) { cuts[0] -= 1; }
        while !text.is_char_boundary(cuts[1]) { cuts[1] -= 1; }
        let cut = shown(&text, &plan, cuts[0]..cuts[1]);
        let all = shown(&text, &plan, 0..text.len());
        prop_assert!(cut.len() <= all.len());
        let squeeze = |s: &str| s.split_whitespace().collect::<String>();
        prop_assert!(squeeze(&all).contains(&squeeze(&cut)), "{cut:?} of {all:?}");
    }
}

#[test]
fn a_range_that_starts_at_an_empty_line_has_that_empty_row_first() {
    let text = "{\"a\":1}\n\n{\"b\":2}\n";
    // The empty line is at 8..8.
    assert_eq!(
        of(text, Kind::JsonLines, 8, text.len()),
        "\n{\n  \"b\": 2\n}"
    );
    // A range that starts after it does not have it.
    assert_eq!(of(text, Kind::JsonLines, 9, text.len()), "{\n  \"b\": 2\n}");
}
