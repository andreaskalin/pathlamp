//! `escape_json`: a finished JSON text that is safe to write to a terminal
//! and means what it meant (term/socket-answers-escaped).

use pathlamp_text::{escape_json, is_unsafe};
use proptest::prelude::*;
use serde_json::{Value, json};

/// Characters of the kinds a terminal acts on, or that reorder or hide
/// text, among harmless ones, many above U+FFFF.
fn character() -> impl Strategy<Value = char> {
    prop_oneof![
        Just('\u{7f}'),
        proptest::char::range('\u{80}', '\u{9f}'),
        proptest::char::range('\u{202a}', '\u{202e}'),
        proptest::char::range('\u{2066}', '\u{2069}'),
        proptest::char::range('\u{e0000}', '\u{e007f}'),
        proptest::char::range('\u{10000}', '\u{10ffff}'),
        proptest::char::range('\0', '\u{1f}'),
        Just('"'),
        Just('\\'),
        any::<char>(),
    ]
}

fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(character(), 0..12).prop_map(String::from_iter)
}

/// Any JSON value, the keys of its objects as rich as its strings.
fn value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        text().prop_map(Value::from),
    ];
    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..4).prop_map(Value::from),
            proptest::collection::vec((text(), inner), 0..4)
                .prop_map(|entries| Value::Object(entries.into_iter().collect())),
        ]
    })
}

proptest! {
    #[test]
    fn the_escaped_text_has_no_unsafe_character_and_the_same_value(value in value()) {
        let escaped = escape_json(&value.to_string());
        prop_assert!(!escaped.contains(is_unsafe), "{escaped:?}");
        prop_assert_eq!(serde_json::from_str::<Value>(&escaped).unwrap(), value);
    }

    /// The line feeds between the values of a pretty-printed text are not
    /// escaped, which would leave no JSON.
    #[test]
    fn a_text_over_several_lines_keeps_its_lines(value in value()) {
        let json = serde_json::to_string_pretty(&value).unwrap();
        let escaped = escape_json(&json);
        prop_assert!(!escaped.contains(|c| c != '\n' && is_unsafe(c)), "{escaped:?}");
        prop_assert_eq!(escaped.lines().count(), json.lines().count());
        prop_assert_eq!(serde_json::from_str::<Value>(&escaped).unwrap(), value);
    }

    /// Guard: it holds for the text returned as it is, too.
    #[test]
    fn escaping_twice_is_escaping_once(value in value()) {
        let once = escape_json(&value.to_string());
        prop_assert_eq!(escape_json(&once), once);
    }
}

#[test]
fn a_character_above_the_bmp_becomes_a_surrogate_pair() {
    let json = json!("a\u{e0041}b").to_string();
    assert_eq!(escape_json(&json), r#""a\udb40\udc41b""#);
}

#[test]
fn del_a_c1_control_and_a_bidi_control_become_escapes() {
    let json = json!("\u{7f}\u{9b}\u{202e}").to_string();
    assert_eq!(escape_json(&json), r#""\u007f\u009b\u202e""#);
}

/// Guard: a tab and a line feed between values stay.
#[test]
fn a_tab_or_a_line_feed_between_values_stays() {
    let json = "{\n\t\"a\": 1\n}";
    assert_eq!(escape_json(json), json);
}

/// Guard: what a terminal only shows is left as it is.
#[test]
fn harmless_characters_stay_as_they_are() {
    let json = json!({"é": "å ☕ 漢 🦀"}).to_string();
    assert_eq!(escape_json(&json), json);
}
