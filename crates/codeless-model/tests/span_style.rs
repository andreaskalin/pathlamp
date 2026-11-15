//! A span's `style` (P58): the SGR colours and attributes of coloured
//! input, `{ fg?, bg?, bold, dim, italic, underline, strike, reverse }`,
//! with `fg` and `bg` in the theme's colour text form; serialised only
//! when set.

use codeless_model::{Span, SpanKind, SpanStyle};
use codeless_text::{PosSpec, Range, TextStore};
use serde_json::{Map, Value, json};

fn range(store: &TextStore, start: usize, end: usize) -> Range {
    Range {
        start: store.resolve(&PosSpec::at_offset(start)).unwrap(),
        end: store.resolve(&PosSpec::at_offset(end)).unwrap(),
    }
}

/// `style` with every flag that is not `true` left out, so that a style
/// written with its unset flags and one written without them compare
/// equal.
fn normalised(style: &Value) -> Value {
    let kept: Map<String, Value> = style
        .as_object()
        .expect("a style is an object")
        .iter()
        .filter(|(_, v)| **v != Value::Bool(false))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Value::Object(kept)
}

/// A span's JSON as a client sends it, with `style`.
fn styled_span_json(style: Value) -> Value {
    let store = TextStore::from_bytes(b"\x1b[1;31mred\x1b[0m");
    let span = Span::new(SpanKind::Text, range(&store, 7, 10), "red");
    let mut json = serde_json::to_value(&span).unwrap();
    json["style"] = style;
    json
}

#[test]
fn a_span_without_a_style_has_no_style_in_its_json() {
    let store = TextStore::from_bytes(b"plain");
    let span = Span::new(SpanKind::Text, range(&store, 0, 5), "plain");
    let json = serde_json::to_value(&span).unwrap();
    assert!(json.get("style").is_none(), "{json}");
}

#[test]
fn a_style_with_colours_and_attributes_round_trips_through_the_json() {
    let styles = [
        json!({"fg": "red", "bold": true}),
        json!({"fg": "bright-blue", "bg": "black", "underline": true}),
        json!({"fg": "indexed:208", "dim": true, "italic": true}),
        json!({"bg": "#ff8000", "strike": true, "reverse": true}),
        json!({"bold": true, "dim": true, "italic": true, "underline": true,
               "strike": true, "reverse": true}),
    ];
    for style in styles {
        let json = styled_span_json(style.clone());
        let span: Span = serde_json::from_value(json).unwrap();
        let again = serde_json::to_value(&span).unwrap();
        let kept = again
            .get("style")
            .unwrap_or_else(|| panic!("{style} was dropped: {again}"));
        assert_eq!(normalised(kept), style);
    }
}

#[test]
fn the_span_schema_names_the_style() {
    let schema = serde_json::to_value(schemars::schema_for!(Span)).unwrap();
    assert!(
        schema["properties"].get("style").is_some(),
        "{}",
        schema["properties"]
    );
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    assert!(
        !required.contains(&json!("style")),
        "style is optional: {required:?}"
    );
}

#[test]
fn a_style_that_sets_nothing_is_plain() {
    assert!(SpanStyle::default().is_plain());
}

#[test]
fn a_style_that_sets_anything_is_not_plain() {
    let each: [fn(&mut SpanStyle); 8] = [
        |s| s.fg = Some("red".into()),
        |s| s.bg = Some("indexed:4".into()),
        |s| s.bold = true,
        |s| s.dim = true,
        |s| s.italic = true,
        |s| s.underline = true,
        |s| s.strike = true,
        |s| s.reverse = true,
    ];
    for (i, set) in each.iter().enumerate() {
        let mut style = SpanStyle::default();
        set(&mut style);
        assert!(!style.is_plain(), "setting field {i} leaves a plain style");
    }
}
