//! OSC 52: the base64 encoder, the byte-exact sequence, the size cap and
//! truncation at a character boundary.

use std::sync::Mutex;

use codeless_term::clipboard::{
    ClipError, Copied, MAX_PAYLOAD, MAX_TEXT, copy, encode, fit, sequence, unsent,
};
use proptest::prelude::*;

/// `copy` records into process-global state: tests that use it run one
/// at a time.
static GLOBAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    GLOBAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// The payload of `sequence`, checked to be framed as OSC 52 with the
/// explicit `c` selection and a string terminator.
fn payload(sequence: &str) -> &str {
    sequence
        .strip_prefix("\x1b]52;c;")
        .and_then(|rest| rest.strip_suffix("\x1b\\"))
        .unwrap_or_else(|| panic!("not an OSC 52 sequence with selection c: {sequence:?}"))
}

fn base64_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '='
}

fn decode(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {c}"),
    };
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        let mut n = 0u32;
        for &c in &chunk[..4 - pad] {
            n = n << 6 | u32::from(value(c));
        }
        n <<= 6 * pad as u32;
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..4 - pad]);
    }
    out
}

#[test]
fn the_encoder_matches_the_rfc_4648_vectors() {
    for (plain, coded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(encode(plain.as_bytes()), coded, "{plain:?}");
    }
}

#[test]
fn the_encoder_uses_the_standard_alphabet_not_the_url_one() {
    assert_eq!(encode(&[0xfb, 0xff, 0xbe]), "+/++");
    assert_eq!(encode(&[0xff, 0xff]), "//8=");
}

#[test]
fn hello_is_framed_byte_for_byte() {
    assert_eq!(sequence("hello"), "\x1b]52;c;aGVsbG8=\x1b\\");
}

#[test]
fn the_selection_is_c_for_short_and_near_cap_text() {
    for text in ["", "x", &"y".repeat(MAX_TEXT)] {
        let s = sequence(text);
        assert!(s.starts_with("\x1b]52;c;"), "{:?}", &s[..12]);
    }
}

#[test]
fn the_cap_is_74994_bytes_and_its_payload_fits_100000() {
    assert_eq!(MAX_PAYLOAD, 100_000);
    assert_eq!(MAX_TEXT, 74_994);
    let at_cap = sequence(&"a".repeat(MAX_TEXT));
    assert!(payload(&at_cap).len() <= MAX_PAYLOAD);
    assert_eq!(payload(&at_cap).len(), 99_992);
}

#[test]
fn text_at_the_cap_is_accepted_and_one_byte_over_is_refused() {
    let at = "a".repeat(MAX_TEXT);
    assert_eq!(fit(&at, false), Ok(at.as_str()));
    let over = "a".repeat(MAX_TEXT + 1);
    assert_eq!(
        fit(&over, false),
        Err(ClipError::TooLarge {
            len: MAX_TEXT + 1,
            max: MAX_TEXT
        })
    );
}

#[test]
fn truncating_cuts_at_the_cap_for_ascii() {
    let over = "a".repeat(MAX_TEXT + 10);
    assert_eq!(fit(&over, true).unwrap().len(), MAX_TEXT);
}

#[test]
fn truncating_never_cuts_a_character_in_two() {
    // Two-byte characters straddle the cap when it is odd-aligned.
    let text = "é".repeat(MAX_TEXT);
    let cut = fit(&text, true).unwrap();
    assert_eq!(cut.len(), MAX_TEXT); // 74 994 is even
    let shifted = format!("a{text}");
    let cut = fit(&shifted, true).unwrap();
    assert_eq!(cut.len(), MAX_TEXT - 1);
    assert!(shifted.starts_with(cut));
    // Four-byte characters.
    let emoji = "😀".repeat(MAX_TEXT);
    let cut = fit(&emoji, true).unwrap();
    assert_eq!(cut.len(), MAX_TEXT / 4 * 4);
    // Truncating text that fits changes nothing.
    assert_eq!(fit("hello", true), Ok("hello"));
}

#[test]
fn control_characters_are_data_inside_the_base64() {
    let s = sequence("a\x1b[2J\x07\x00b\r\n");
    let body = payload(&s);
    assert!(body.chars().all(base64_char), "{body:?}");
    assert_eq!(decode(body), b"a\x1b[2J\x07\x00b\r\n");
}

#[test]
fn copy_without_a_terminal_keeps_the_sequence_unsent_and_reports_the_bytes() {
    let _serial = serial();
    assert_eq!(
        copy("hello", false),
        Ok(Copied {
            bytes: 5,
            truncated: false
        })
    );
    assert_eq!(unsent().as_deref(), Some("\x1b]52;c;aGVsbG8=\x1b\\"));
}

#[test]
fn seventy_kilobytes_go_in_one_untruncated_sequence() {
    let _serial = serial();
    let text = "0123456789".repeat(7_000);
    assert_eq!(
        copy(&text, false),
        Ok(Copied {
            bytes: 70_000,
            truncated: false
        })
    );
    let sent = unsent().unwrap();
    assert_eq!(sent.matches('\x1b').count(), 2, "one sequence");
    assert_eq!(decode(payload(&sent)), text.as_bytes());
}

#[test]
fn over_the_cap_without_truncate_sends_nothing() {
    let _serial = serial();
    copy("before", false).unwrap();
    let over = "a".repeat(MAX_TEXT + 1);
    assert!(matches!(
        copy(&over, false),
        Err(ClipError::TooLarge { .. })
    ));
    assert_eq!(unsent().as_deref(), Some("\x1b]52;c;YmVmb3Jl\x1b\\"));
}

#[test]
fn over_the_cap_with_truncate_sends_the_cut_text_and_says_how_much() {
    let _serial = serial();
    let over = "é".repeat(MAX_TEXT); // 2 * MAX_TEXT bytes
    let copied = copy(&over, true).unwrap();
    assert_eq!(
        copied,
        Copied {
            bytes: MAX_TEXT,
            truncated: true
        }
    );
    let sent = unsent().unwrap();
    assert_eq!(decode(payload(&sent)), over.as_bytes()[..MAX_TEXT]);
}

proptest! {
    #[test]
    fn any_text_is_framed_as_selection_c_and_only_base64_between(text in ".{0,200}") {
        let s = sequence(&text);
        let body = payload(&s);
        prop_assert!(body.chars().all(base64_char));
        prop_assert_eq!(body.len() % 4, 0);
        prop_assert_eq!(decode(body), text.as_bytes());
    }

    #[test]
    fn a_truncated_text_is_a_prefix_on_a_boundary_within_the_cap(
        text in proptest::collection::vec(any::<char>(), 0..40),
        extra in 0usize..8,
    ) {
        // Repeat so some cases straddle the cap.
        let text: String = text.iter().collect::<String>().repeat(3_000 + extra);
        let cut = fit(&text, true).unwrap();
        prop_assert!(cut.len() <= MAX_TEXT);
        prop_assert!(text.starts_with(cut));
        if text.len() > MAX_TEXT {
            let next = text[cut.len()..].chars().next().unwrap();
            prop_assert!(cut.len() + next.len_utf8() > MAX_TEXT);
        } else {
            prop_assert_eq!(cut, text.as_str());
        }
    }
}

#[test]
fn a_too_large_error_says_the_sizes_and_how_to_truncate() {
    let error = ClipError::TooLarge { len: 9, max: 6 };
    assert_eq!(
        error.to_string(),
        "the text is 9 bytes and one copy takes at most 6; pass truncate=true to copy the first 6"
    );
}

#[test]
fn too_large_errors_are_equal_only_with_the_same_sizes() {
    let error = ClipError::TooLarge { len: 9, max: 6 };
    assert_eq!(error, ClipError::TooLarge { len: 9, max: 6 });
    assert_ne!(error, ClipError::TooLarge { len: 8, max: 6 });
    assert_ne!(error, ClipError::TooLarge { len: 9, max: 7 });
    assert_ne!(error, ClipError::Io(std::io::Error::other("closed")));
}
