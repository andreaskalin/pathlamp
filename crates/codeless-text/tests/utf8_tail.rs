//! A chunk of a stream may end inside a multi-byte character: the
//! incomplete tail is kept for the next chunk, so no U+FFFD appears
//! for it. `complete_prefix_len` says how much of a chunk can be
//! decoded now.

use codeless_text::{TextStore, complete_prefix_len};

#[test]
fn complete_text_is_all_decodable() {
    assert_eq!(complete_prefix_len(b""), 0);
    assert_eq!(complete_prefix_len(b"plain\n"), 6);
    assert_eq!(complete_prefix_len("caf\u{e9}".as_bytes()), 5);
    assert_eq!(complete_prefix_len("\u{20ac}\u{1f600}".as_bytes()), 7);
}

#[test]
fn a_cut_inside_a_two_byte_character_keeps_its_first_byte() {
    assert_eq!(complete_prefix_len(b"ab\xC3"), 2);
    assert_eq!(complete_prefix_len(b"\xC3"), 0);
}

#[test]
fn a_cut_inside_a_three_byte_character_keeps_what_there_is_of_it() {
    assert_eq!(complete_prefix_len(b"ab\xE2"), 2);
    assert_eq!(complete_prefix_len(b"ab\xE2\x82"), 2);
}

#[test]
fn a_cut_inside_a_four_byte_character_keeps_what_there_is_of_it() {
    assert_eq!(complete_prefix_len(b"x\xF0"), 1);
    assert_eq!(complete_prefix_len(b"x\xF0\x9F"), 1);
    assert_eq!(complete_prefix_len(b"x\xF0\x9F\x98"), 1);
}

#[test]
fn bytes_that_can_never_become_a_character_are_not_held_back() {
    // A lone continuation, a byte no sequence uses, and a lead byte
    // followed by something that is not a continuation are invalid
    // now and later: they decode to U+FFFD as ever.
    assert_eq!(complete_prefix_len(b"a\x80"), 2);
    assert_eq!(complete_prefix_len(b"a\xFF"), 2);
    assert_eq!(complete_prefix_len(b"a\xC3z"), 3);
    assert_eq!(complete_prefix_len(b"a\xE2\x82z"), 4);
}

#[test]
fn a_stream_cut_anywhere_decodes_to_the_same_text_with_no_replacement() {
    let text = "na\u{ef}ve \u{20ac}5 \u{1f600} done\n";
    let bytes = text.as_bytes();
    for cut in 0..=bytes.len() {
        let (first, rest) = bytes.split_at(cut);
        let ready = complete_prefix_len(first);
        let mut decoded = TextStore::from_bytes(&first[..ready]).text().to_owned();
        assert!(!decoded.contains('\u{FFFD}'), "cut at {cut}: {decoded:?}");
        let mut carried = first[ready..].to_vec();
        carried.extend_from_slice(rest);
        decoded.push_str(TextStore::from_bytes(&carried).text());
        assert_eq!(decoded, text, "cut at {cut}");
    }
}
