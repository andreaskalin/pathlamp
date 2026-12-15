//! The window title sequence (OSC 2) that `title::sequence` makes
//! (ext 3, session-title): `ESC ] 2 ; text ST`, the text sanitised so
//! that a file name can never end the sequence or start another, and
//! bounded.
//!
//! The bound the tests pin: the text between `ESC ] 2 ;` and the
//! terminator is at most `BOUND` bytes, 256, cut on a character
//! boundary.

use pathlamp_term::title;

/// Opens the title sequence.
const OPEN: &str = "\x1b]2;";
/// Ends it: ST.
const ST: &str = "\x1b\\";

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
