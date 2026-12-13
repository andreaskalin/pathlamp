use pathlamp_keymap::{Key, KeyCode, KeyParseError, Modifiers, format, parse};
use proptest::prelude::*;

fn key(s: &str) -> Key {
    parse(s).unwrap_or_else(|e| panic!("{s:?}: {e}"))
}

#[test]
fn ctrl_i_and_tab_are_the_same_key() {
    assert_eq!(key("ctrl-i"), key("tab"));
}

#[test]
fn ctrl_i_formats_as_tab() {
    assert_eq!(format(&key("ctrl-i")), "tab");
}

#[test]
fn ctrl_m_is_enter_and_ctrl_bracket_is_esc() {
    assert_eq!(key("ctrl-m"), key("enter"));
    assert_eq!(key("ctrl-["), key("esc"));
    assert_eq!(format(&key("ctrl-m")), "enter");
    assert_eq!(format(&key("ctrl-[")), "esc");
}

#[test]
fn canonicalisation_keeps_alt() {
    assert_eq!(key("alt-ctrl-i"), key("alt-tab"));
    assert_eq!(format(&key("alt-ctrl-i")), "alt-tab");
    assert_eq!(format(&key("ctrl-alt-m")), "alt-enter");
    assert_eq!(format(&key("alt-ctrl-[")), "alt-esc");
}

#[test]
fn ctrl_h_is_not_backspace() {
    assert_ne!(key("ctrl-h"), key("backspace"));
    assert_eq!(format(&key("ctrl-h")), "ctrl-h");
}

#[test]
fn unknown_modifier_is_an_error() {
    let e = parse("ctl-j").unwrap_err();
    assert!(matches!(e, KeyParseError::UnknownModifier(ref m) if m == "ctl"));
    assert!(e.to_string().contains("ctl"));
}

#[test]
fn malformed_notation_is_an_error() {
    assert_eq!(parse(""), Err(KeyParseError::Empty));
    assert!(matches!(
        parse("ctrl-"),
        Err(KeyParseError::DanglingModifier(_))
    ));
    assert!(matches!(
        parse("ctrl-ctrl-a"),
        Err(KeyParseError::DuplicateModifier(_))
    ));
    assert!(matches!(parse("bogus"), Err(KeyParseError::UnknownKey(_))));
    assert!(matches!(
        parse("-x"),
        Err(KeyParseError::UnknownModifier(_))
    ));
    assert!(matches!(parse("j k"), Err(KeyParseError::UnknownKey(_))));
    assert!(parse(" ").is_err());
    assert!(parse("f0").is_err());
    assert!(parse("f25").is_err());
    assert!(parse("f01").is_err());
    assert!(parse("ctrl").is_err());
    assert!(parse("Ctrl-o").is_err());
    assert!(parse("Enter").is_err());
    assert!(parse("\u{7}").is_err());
}

#[test]
fn parses_the_documented_examples() {
    assert_eq!(key("j").code, KeyCode::Char('j'));
    assert_eq!(key("G").code, KeyCode::Char('G'));
    assert_ne!(key("g"), key("G"));
    assert_eq!(key("space").code, KeyCode::Char(' '));
    assert_eq!(key("f1").code, KeyCode::F(1));
    assert_eq!(key("f24").code, KeyCode::F(24));
    assert_eq!(key("pgdn").code, KeyCode::PageDown);
    assert_eq!(
        key("alt-left").mods,
        Modifiers {
            ctrl: false,
            alt: true,
            shift: false
        }
    );
    assert_eq!(
        key("ctrl-o").mods,
        Modifiers {
            ctrl: true,
            alt: false,
            shift: false
        }
    );
    assert_eq!(key("é").code, KeyCode::Char('é'));
}

#[test]
fn modifiers_parse_in_any_order_and_format_canonically() {
    assert_eq!(key("alt-ctrl-left"), key("ctrl-alt-left"));
    assert_eq!(format(&key("shift-alt-ctrl-left")), "ctrl-alt-shift-left");
}

#[test]
fn shift_is_only_for_named_keys() {
    assert_eq!(format(&key("shift-tab")), "shift-tab");
    assert_ne!(key("shift-tab"), key("tab"));
    assert!(matches!(
        parse("shift-g"),
        Err(KeyParseError::ShiftOnPrintable(_))
    ));
    assert!(matches!(
        parse("ctrl-shift-a"),
        Err(KeyParseError::ShiftOnPrintable(_))
    ));
    assert!(matches!(
        parse("shift-space"),
        Err(KeyParseError::ShiftOnPrintable(_))
    ));
}

#[test]
fn ctrl_uppercase_normalises_to_lowercase() {
    assert_eq!(key("ctrl-A"), key("ctrl-a"));
    assert_eq!(format(&key("ctrl-A")), "ctrl-a");
    assert_eq!(key("ctrl-I"), key("tab"));
}

#[test]
fn literal_minus_and_space() {
    assert_eq!(key("-").code, KeyCode::Char('-'));
    assert_eq!(format(&key("-")), "-");
    assert_eq!(format(&key("ctrl--")), "ctrl--");
    assert_eq!(format(&key("alt-ctrl--")), "ctrl-alt--");
    assert_eq!(format(&key("ctrl-space")), "ctrl-space");
    assert!(parse("ctrl---").is_err());
}

#[test]
fn serde_uses_the_canonical_string() {
    let k = key("ctrl-i");
    assert_eq!(serde_json::to_string(&k).unwrap(), "\"tab\"");
    let back: Key = serde_json::from_str("\"alt-ctrl-left\"").unwrap();
    assert_eq!(back, key("ctrl-alt-left"));
    let err = serde_json::from_str::<Key>("\"ctl-j\"").unwrap_err();
    assert!(err.to_string().contains("ctl"));
}

#[test]
fn json_schema_is_a_string() {
    let schema = schemars::schema_for!(Key);
    assert_eq!(schema.as_value()["type"], "string");
}

fn arb_code() -> impl Strategy<Value = KeyCode> {
    prop_oneof![
        any::<char>().prop_map(KeyCode::Char),
        Just(KeyCode::Enter),
        Just(KeyCode::Esc),
        Just(KeyCode::Tab),
        Just(KeyCode::Backspace),
        Just(KeyCode::Delete),
        Just(KeyCode::Insert),
        Just(KeyCode::Home),
        Just(KeyCode::End),
        Just(KeyCode::PageUp),
        Just(KeyCode::PageDown),
        Just(KeyCode::Up),
        Just(KeyCode::Down),
        Just(KeyCode::Left),
        Just(KeyCode::Right),
        (1u8..=24).prop_map(KeyCode::F),
    ]
}

/// Valid canonical keys, generated from the types.
fn arb_key() -> impl Strategy<Value = Key> {
    (arb_code(), any::<bool>(), any::<bool>(), any::<bool>()).prop_filter_map(
        "not canonical",
        |(code, ctrl, alt, shift)| {
            let k = Key {
                code,
                mods: Modifiers { ctrl, alt, shift },
            };
            k.is_canonical().then_some(k)
        },
    )
}

proptest! {
    #[test]
    fn format_then_parse_round_trips(k in arb_key()) {
        prop_assert_eq!(parse(&format(&k)), Ok(k));
    }

    #[test]
    fn parse_never_panics_and_is_stable(s in ".{0,12}") {
        if let Ok(k) = parse(&s) {
            prop_assert!(k.is_canonical());
            prop_assert_eq!(parse(&format(&k)), Ok(k));
        }
    }

    #[test]
    fn parse_is_stable_on_key_like_strings(s in "[a-zA-Z0-9\\[\\- ]{0,14}") {
        if let Ok(k) = parse(&s) {
            prop_assert_eq!(parse(&format(&k)), Ok(k));
        }
    }
}
