//! The window title sequence (OSC 2) that `title::sequence` makes
//! (ext 3, session-title): `ESC ] 2 ; text ST`, the text sanitised so
//! that a file name can never end the sequence or start another, and
//! bounded.
//!
//! The bound the tests pin: the text between `ESC ] 2 ;` and the
//! terminator is at most [`BOUND`] bytes, 256, cut on a character
//! boundary.

use pathlamp_term::title;
use proptest::prelude::*;

/// Opens the title sequence.
const OPEN: &str = "\x1b]2;";
/// Ends it: ST.
const ST: &str = "\x1b\\";

/// The most bytes of text a title sequence holds.
const BOUND: usize = 256;

/// The text of `sequence`, checked to be one OSC 2 ended by ST.
fn text_of(sequence: &str) -> &str {
    let inner = sequence
        .strip_prefix(OPEN)
        .unwrap_or_else(|| panic!("not an OSC 2: {sequence:?}"));
    inner
        .strip_suffix(ST)
        .unwrap_or_else(|| panic!("not ended by ST: {sequence:?}"))
}

#[test]
fn a_plain_title_is_written_as_it_is() {
    assert_eq!(
        title::sequence("pathlamp: review · lib.rs"),
        "\x1b]2;pathlamp: review · lib.rs\x1b\\"
    );
}

#[test]
fn a_file_name_holding_esc_bel_a_c1_control_or_st_never_reaches_the_title_raw() {
    let hostile = [
        ("ESC", "a\x1b]0;pwned\x1b\\b.rs"),
        ("BEL", "a\x07b.rs"),
        ("an OSC ended by BEL", "a\x1b]2;pwned\x07b.rs"),
        ("C1 CSI", "a\u{9b}31mb.rs"),
        ("C1 OSC", "a\u{9d}2;pwned\u{9c}b.rs"),
        ("C1 ST", "a\u{9c}b.rs"),
        ("ESC \\ (ST)", "a\x1b\\b.rs"),
        ("newline and tab", "a\nb\tc.rs"),
        ("DEL", "a\x7fb.rs"),
    ];
    for (what, name) in hostile {
        let sequence = title::sequence(&format!("pathlamp: review · {name}"));
        let text = text_of(&sequence);
        assert!(
            !text.chars().any(char::is_control),
            "{what}: a control character in the title: {sequence:?}"
        );
        assert!(
            text.starts_with("pathlamp: review · a") && text.ends_with(".rs"),
            "{what}: the printable text is kept: {sequence:?}"
        );
    }
}

#[test]
fn a_long_title_is_cut_to_the_bound_on_a_character_boundary() {
    let long = "é".repeat(BOUND);
    let sequence = title::sequence(&long);
    let text = text_of(&sequence);
    assert!(text.len() <= BOUND, "{} bytes", text.len());
    assert!(text.len() >= BOUND - 1, "cut no shorter than needed");
    assert!(text.chars().all(|c| c == 'é'), "{text:?}");
}

/// File names of anything, and of what a hostile name is made of: the
/// introducers and terminators of escape sequences, backslashes,
/// brackets and wide characters, long enough to pass the bound.
fn file_name() -> impl Strategy<Value = String> {
    let hostile = prop::collection::vec(
        prop::sample::select(vec![
            '\x1b',
            '\x07',
            '\u{9b}',
            '\u{9c}',
            '\u{9d}',
            '\\',
            ']',
            ';',
            '2',
            '\n',
            '\t',
            '\x7f',
            '\0',
            'a',
            '.',
            'é',
            '·',
            '\u{202e}',
            '\u{1f600}',
        ]),
        0..400,
    )
    .prop_map(|chars| chars.into_iter().collect::<String>());
    prop_oneof![any::<String>(), hostile]
}

proptest! {
    #[test]
    fn any_file_name_gives_one_bounded_osc_2_with_no_control_character(name in file_name()) {
        let sequence = title::sequence(&format!("pathlamp: review · {name}"));
        let inner = sequence.strip_prefix(OPEN);
        prop_assert!(inner.is_some(), "not an OSC 2: {:?}", sequence);
        let inner = inner.unwrap();
        // The first character a terminal could end the sequence on is
        // the ESC of the final ST: nothing before it is a control.
        let end = inner.find(|c: char| c.is_control());
        prop_assert_eq!(end, Some(inner.len() - ST.len()), "{:?}", sequence);
        prop_assert!(inner.ends_with(ST), "not ended by ST: {:?}", sequence);
        let text = &inner[..inner.len() - ST.len()];
        prop_assert!(text.len() <= BOUND, "{} bytes: {:?}", text.len(), sequence);
        prop_assert!(text.starts_with("pathlamp: review · "), "{:?}", sequence);
    }

    #[test]
    fn a_plain_short_file_name_is_kept_as_it_is(name in "[a-zA-Z0-9._ é·-]{0,60}") {
        let text = format!("pathlamp: review · {name}");
        prop_assert_eq!(title::sequence(&text), format!("{OPEN}{text}{ST}"));
    }
}
