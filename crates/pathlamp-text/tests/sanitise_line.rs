//! `sanitise_line` and `is_unsafe`: the one rule for text shown on one
//! row (release 2, sanitise-line). Control characters, tab and newline
//! included, become U+FFFD; the rest is `sanitise`d, so a bidi control
//! and a tag character become U+FFFD too. `is_unsafe` is true exactly
//! for the characters `sanitise_line` replaces.

use pathlamp_text::{is_unsafe, sanitise, sanitise_line};
use proptest::prelude::*;

const R: char = '\u{fffd}';

/// The characters the story names as unsafe, by range: C0, DEL and C1
/// controls, the nine bidi embedding, override and isolate characters,
/// and the 128 tag characters.
fn named_unsafe() -> Vec<char> {
    ('\u{0}'..='\u{1f}')
        .chain('\u{7f}'..='\u{9f}')
        .chain('\u{202a}'..='\u{202e}')
        .chain('\u{2066}'..='\u{2069}')
        .chain('\u{e0000}'..='\u{e007f}')
        .collect()
}

/// The definition of the story, from `sanitise`: control characters to
/// U+FFFD, then `sanitise`.
fn by_definition(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { R } else { c })
        .collect();
    sanitise(&flat).into_owned()
}

#[test]
fn esc_bidi_override_and_tag_each_become_one_replacement_character() {
    assert_eq!(
        sanitise_line("a\u{1b}[31mb\u{202e}c\u{e0041}d"),
        "a\u{fffd}[31mb\u{fffd}c\u{fffd}d"
    );
}

#[test]
fn esc_is_not_the_caret_form_on_one_row() {
    let out = sanitise_line("\u{1b}]0;x\u{7}");
    assert_eq!(out, "\u{fffd}]0;x\u{fffd}");
    assert!(!out.contains('^'), "{out:?}");
}

#[test]
fn tab_newline_and_carriage_returns_are_replaced_so_the_text_stays_on_its_row() {
    assert_eq!(
        sanitise_line("a\tb\nc\r\nd\re"),
        "a\u{fffd}b\u{fffd}c\u{fffd}\u{fffd}d\u{fffd}e"
    );
}

#[test]
fn c0_del_and_c1_controls_become_replacement_characters() {
    assert_eq!(
        sanitise_line("\0\u{7}\u{8}\u{7f}\u{85}\u{9b}"),
        "\u{fffd}".repeat(6)
    );
}

#[test]
fn every_named_unsafe_character_is_unsafe_and_becomes_one_replacement_character() {
    let named = named_unsafe();
    assert_eq!(named.len(), 32 + 33 + 5 + 4 + 128);
    for c in named {
        assert!(is_unsafe(c), "{c:?}");
        assert_eq!(sanitise_line(&format!("a{c}b")), "a\u{fffd}b", "{c:?}");
    }
}

#[test]
fn ordinary_characters_are_safe_and_pass_unchanged() {
    for c in [
        'a',
        ' ',
        '^',
        '[',
        '\\',
        '|',
        '`',
        '\u{e9}',
        '\u{8a9e}',
        '\u{fffd}',
        '\u{200d}',
        '\u{1f600}',
        '\u{dffff}',
        '\u{e0080}',
        '\u{e0100}',
        '\u{f0000}',
    ] {
        assert!(!is_unsafe(c), "{c:?}");
        let text = format!("a{c}b");
        assert_eq!(sanitise_line(&text), text, "{c:?}");
    }
}

#[test]
fn clean_and_empty_text_pass_unchanged() {
    for text in ["", "docs/architecture.md", "# A heading \u{b7} \u{8a9e}"] {
        assert_eq!(sanitise_line(text), text);
    }
}

/// Strings mixing any character with the ones the story is about.
fn mixed() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            3 => any::<char>(),
            2 => prop::char::range('\u{20}', '\u{7e}'),
            1 => prop::char::range('\u{0}', '\u{1f}'),
            1 => prop::char::range('\u{7f}', '\u{9f}'),
            1 => prop::char::range('\u{202a}', '\u{202e}'),
            1 => prop::char::range('\u{2066}', '\u{2069}'),
            2 => prop::char::range('\u{e0000}', '\u{e007f}'),
            1 => prop::sample::select(vec![
                '\t', '\n', '\r', '\u{200d}', '\u{dffff}', '\u{e0080}', '\u{e0100}', '\u{fffd}',
            ]),
        ],
        0..64,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

proptest! {
    #[test]
    fn no_output_character_is_unsafe(text in mixed()) {
        let out = sanitise_line(&text);
        prop_assert!(!out.chars().any(is_unsafe), "{:?}", out);
    }

    #[test]
    fn is_unsafe_is_exactly_what_sanitise_line_replaces(text in mixed()) {
        let out = sanitise_line(&text);
        let shown: Vec<char> = out.chars().collect();
        let source: Vec<char> = text.chars().collect();
        prop_assert_eq!(shown.len(), source.len(), "one character for one: {:?}", out);
        for (c, s) in source.into_iter().zip(shown) {
            if is_unsafe(c) {
                prop_assert_eq!(s, R, "{:?}", c);
            } else {
                prop_assert_eq!(s, c);
            }
        }
    }

    #[test]
    fn sanitise_line_is_controls_to_replacement_then_sanitise(text in mixed()) {
        prop_assert_eq!(sanitise_line(&text), by_definition(&text));
    }

    #[test]
    fn is_unsafe_is_what_sanitise_replaces_plus_control_characters(c in any::<char>()) {
        let one = c.to_string();
        let replaced = sanitise(&one) != one.as_str();
        prop_assert_eq!(is_unsafe(c), c.is_control() || replaced, "{:?}", c);
    }

    #[test]
    fn sanitise_line_is_idempotent(text in mixed()) {
        let once = sanitise_line(&text);
        prop_assert_eq!(sanitise_line(&once), once);
    }
}
