//! `paste_line`: a terminal paste made fit for a prompt's one line
//! (release 2, paste-into-prompt). Each line break (`\r\n`, `\n`, `\r`)
//! becomes one space, every other character `is_unsafe` holds (control
//! characters, tab included, bidi controls and tag characters) is
//! removed, and the result is cut to at most `PASTE_LIMIT` (64 KiB)
//! bytes at a character boundary, saying whether it was cut.

use pathlamp_text::{PASTE_LIMIT, PasteLine, is_unsafe, paste_line};
use proptest::prelude::*;

fn line(text: &str) -> PasteLine {
    PasteLine {
        text: text.to_owned(),
        cut: false,
    }
}

fn cut(text: String) -> PasteLine {
    PasteLine { text, cut: true }
}

/// The story's definition, uncut: line breaks to one space each, the
/// other unsafe characters removed.
fn by_definition(paste: &str) -> String {
    let mut out = String::new();
    let mut chars = paste.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' => out.push(' '),
            c if is_unsafe(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// The longest start of `text` that ends on a character boundary and
/// is at most `limit` bytes.
fn longest_start(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[test]
fn the_limit_is_64_kib() {
    assert_eq!(PASTE_LIMIT, 65536);
}

#[test]
fn plain_text_is_kept_as_it_is() {
    assert_eq!(paste_line("hello world"), line("hello world"));
    assert_eq!(
        paste_line("smörgåsbord 😀 中文"),
        line("smörgåsbord 😀 中文")
    );
    assert_eq!(paste_line(""), line(""));
}

#[test]
fn each_line_break_becomes_one_space() {
    assert_eq!(paste_line("one\ntwo"), line("one two"));
    assert_eq!(paste_line("one\r\ntwo"), line("one two"));
    assert_eq!(paste_line("one\rtwo"), line("one two"));
    assert_eq!(paste_line("a\r\nb\nc\rd\n"), line("a b c d "));
    assert_eq!(paste_line("a\n\nb"), line("a  b"));
    assert_eq!(paste_line("a\r\r\nb"), line("a  b"));
    assert_eq!(paste_line("a\n\rb"), line("a  b"));
}

#[test]
fn an_escape_sequence_loses_its_escape_and_keeps_the_rest() {
    assert_eq!(paste_line("ab\x1b[2Jcd"), line("ab[2Jcd"));
    assert_eq!(paste_line("\x1b]52;c;aGk=\x07x"), line("]52;c;aGk=x"));
}

#[test]
fn control_characters_are_removed() {
    assert_eq!(paste_line("a\x00b\x07c\x7fd\u{9b}e"), line("abcde"));
    assert_eq!(paste_line("a\tb"), line("ab"));
    assert_eq!(paste_line("\x08\x0b\x0c"), line(""));
}

#[test]
fn bidi_controls_and_tag_characters_are_removed() {
    assert_eq!(paste_line("a\u{202e}b\u{2066}c\u{e0041}d"), line("abcd"));
}

#[test]
fn a_paste_of_exactly_64_kib_is_not_cut() {
    let text = "a".repeat(PASTE_LIMIT);
    assert_eq!(paste_line(&text), line(&text));
    let wide = "é".repeat(PASTE_LIMIT / 2);
    assert_eq!(paste_line(&wide), line(&wide));
}

#[test]
fn a_longer_paste_is_cut_at_64_kib() {
    let text = "a".repeat(PASTE_LIMIT + 1);
    assert_eq!(paste_line(&text), cut("a".repeat(PASTE_LIMIT)));
}

#[test]
fn the_cut_never_splits_a_character() {
    // One byte of `a`, then two-byte `é`s: the last `é` would straddle
    // the limit, so it goes whole.
    let text = format!("a{}", "é".repeat(PASTE_LIMIT / 2));
    assert_eq!(
        paste_line(&text),
        cut(format!("a{}", "é".repeat(PASTE_LIMIT / 2 - 1)))
    );
    // Four-byte emoji after three bytes of ASCII.
    let text = format!("abc{}", "😀".repeat(PASTE_LIMIT / 4));
    let got = paste_line(&text);
    assert!(got.cut);
    assert_eq!(got.text, format!("abc{}", "😀".repeat(PASTE_LIMIT / 4 - 1)));
    assert_eq!(got.text.len(), PASTE_LIMIT - 1);
}

#[test]
fn the_limit_counts_what_is_inserted_not_what_was_pasted() {
    // Removed characters do not count against the limit.
    let text = format!("{}{}", "\x1b".repeat(100), "a".repeat(PASTE_LIMIT));
    assert_eq!(paste_line(&text), line(&"a".repeat(PASTE_LIMIT)));
    // `\r\n` is one space: one byte.
    let text = format!("{}\r\n", "a".repeat(PASTE_LIMIT - 1));
    assert_eq!(
        paste_line(&text),
        line(&format!("{} ", "a".repeat(PASTE_LIMIT - 1)))
    );
}

/// Pastes of any characters, with line breaks and controls common,
/// some of them padded past the limit.
fn pastes() -> impl Strategy<Value = String> {
    let pieces = prop::collection::vec(
        prop_oneof![
            any::<char>().prop_map(String::from),
            Just("\r\n".to_owned()),
            Just("\n".to_owned()),
            Just("\r".to_owned()),
            Just("\x1b[2J".to_owned()),
            Just("\t".to_owned()),
            Just("\u{202e}".to_owned()),
            Just("é".to_owned()),
            Just("😀".to_owned()),
            "[a-z ]{1,8}",
        ],
        0..40,
    );
    let pad = prop_oneof![
        Just(0usize),
        0usize..16,
        (PASTE_LIMIT - 64)..(PASTE_LIMIT + 8),
    ];
    (pad, pieces).prop_map(|(pad, pieces)| format!("{}{}", "x".repeat(pad), pieces.concat()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn a_paste_line_is_the_definition_cut_at_a_character_boundary(paste in pastes()) {
        let got = paste_line(&paste);
        let whole = by_definition(&paste);
        prop_assert_eq!(got.text.as_str(), longest_start(&whole, PASTE_LIMIT));
        prop_assert_eq!(got.cut, whole.len() > PASTE_LIMIT);
    }

    #[test]
    fn a_paste_line_has_no_unsafe_character_and_fits_the_limit(paste in pastes()) {
        let got = paste_line(&paste);
        prop_assert!(got.text.len() <= PASTE_LIMIT, "{} bytes", got.text.len());
        prop_assert!(
            !got.text.chars().any(|c| c.is_control() || is_unsafe(c)),
            "{:?}",
            got.text.chars().filter(|&c| is_unsafe(c)).collect::<String>()
        );
        prop_assert!(std::str::from_utf8(got.text.as_bytes()).is_ok());
    }
}
