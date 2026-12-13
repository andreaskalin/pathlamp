//! A span style's JSON leaves out the flags that are not set: `false`
//! is never written, so a style says only what the input set.

use pathlamp_model::{Span, SpanKind};
use pathlamp_text::{PosSpec, Range, TextStore};
use serde_json::{Value, json};

/// A span with `style`, read from JSON and written again: its `style`.
fn written_style(style: Value) -> Value {
    let store = TextStore::from_bytes(b"red");
    let range = Range {
        start: store.resolve(&PosSpec::at_offset(0)).unwrap(),
        end: store.resolve(&PosSpec::at_offset(3)).unwrap(),
    };
    let mut json = serde_json::to_value(Span::new(SpanKind::Text, range, "red")).unwrap();
    json["style"] = style;
    let span: Span = serde_json::from_value(json).unwrap();
    serde_json::to_value(&span).unwrap()["style"].clone()
}

#[test]
fn a_colour_alone_is_written_without_any_flag() {
    assert_eq!(written_style(json!({"fg": "red"})), json!({"fg": "red"}));
}

#[test]
fn only_the_flags_that_are_set_are_written() {
    let all_off = json!({
        "bg": "#000000", "bold": false, "dim": false, "italic": false,
        "underline": false, "strike": false, "reverse": false,
    });
    assert_eq!(written_style(all_off), json!({"bg": "#000000"}));
    assert_eq!(
        written_style(json!({"bold": true, "underline": false})),
        json!({"bold": true})
    );
    for flag in ["bold", "dim", "italic", "underline", "strike", "reverse"] {
        assert_eq!(
            written_style(json!({ flag: true })),
            json!({ flag: true }),
            "{flag}"
        );
    }
}
