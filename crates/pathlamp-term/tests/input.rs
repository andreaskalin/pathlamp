//! Decoding what the terminal sends: keys, and replies to queries,
//! which must never come out as keys however the bytes are split.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use pathlamp_term::input::{Decoder, PASTE_LIMIT, Pending, Token};
use pathlamp_term::query::{ColorSlot, Reply, Rgb};
use proptest::prelude::*;

fn decode(bytes: &[u8]) -> Vec<Token> {
    let mut decoder = Decoder::default();
    decoder.feed(bytes);
    let mut tokens = Vec::new();
    for token in decoder.by_ref() {
        tokens.push(token);
    }
    tokens
}

fn key(code: KeyCode) -> Token {
    Token::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn with(code: KeyCode, modifiers: KeyModifiers) -> Token {
    Token::Key(KeyEvent::new(code, modifiers))
}

fn ch(c: char) -> Token {
    key(KeyCode::Char(c))
}

#[test]
fn printable_text_is_one_key_per_character() {
    assert_eq!(decode("jé語".as_bytes()), vec![ch('j'), ch('é'), ch('語')]);
    assert_eq!(
        decode(b"G"),
        vec![with(KeyCode::Char('G'), KeyModifiers::SHIFT)]
    );
}

#[test]
fn control_bytes_are_the_keys_crossterm_made_of_them() {
    assert_eq!(
        decode(b"\r\t\x7f\x1a\x08\n\x00\x1c"),
        vec![
            key(KeyCode::Enter),
            key(KeyCode::Tab),
            key(KeyCode::Backspace),
            with(KeyCode::Char('z'), KeyModifiers::CONTROL),
            with(KeyCode::Char('h'), KeyModifiers::CONTROL),
            with(KeyCode::Char('j'), KeyModifiers::CONTROL),
            with(KeyCode::Char(' '), KeyModifiers::CONTROL),
            with(KeyCode::Char('4'), KeyModifiers::CONTROL),
        ]
    );
}

#[test]
fn csi_and_ss3_keys() {
    let ctrl_shift = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
    assert_eq!(
        decode(b"\x1b[A\x1b[B\x1b[C\x1b[D\x1b[H\x1b[F\x1bOA\x1bOP\x1b[1;5A\x1b[1;6D\x1b[Z"),
        vec![
            key(KeyCode::Up),
            key(KeyCode::Down),
            key(KeyCode::Right),
            key(KeyCode::Left),
            key(KeyCode::Home),
            key(KeyCode::End),
            key(KeyCode::Up),
            key(KeyCode::F(1)),
            with(KeyCode::Up, KeyModifiers::CONTROL),
            with(KeyCode::Left, ctrl_shift),
            with(KeyCode::BackTab, KeyModifiers::SHIFT),
        ]
    );
    assert_eq!(
        decode(b"\x1b[2~\x1b[3~\x1b[5~\x1b[6~\x1b[1~\x1b[4~\x1b[15~\x1b[24~\x1b[5;3~"),
        vec![
            key(KeyCode::Insert),
            key(KeyCode::Delete),
            key(KeyCode::PageUp),
            key(KeyCode::PageDown),
            key(KeyCode::Home),
            key(KeyCode::End),
            key(KeyCode::F(5)),
            key(KeyCode::F(12)),
            with(KeyCode::PageUp, KeyModifiers::ALT),
        ]
    );
}

#[test]
fn escape_then_a_key_is_that_key_with_alt() {
    assert_eq!(
        decode(b"\x1bx\x1b\r"),
        vec![
            with(KeyCode::Char('x'), KeyModifiers::ALT),
            with(KeyCode::Enter, KeyModifiers::ALT),
        ]
    );
}

#[test]
fn a_lone_escape_waits_and_is_the_escape_key_once_flushed() {
    let mut decoder = Decoder::default();
    decoder.feed(b"\x1b");
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.pending(), Pending::Escape);
    assert_eq!(decoder.flush(), Some(key(KeyCode::Esc)));
    assert_eq!(decoder.pending(), Pending::Nothing);
    assert_eq!(
        decode(b"\x1b\x1bj"),
        vec![key(KeyCode::Esc), {
            with(KeyCode::Char('j'), KeyModifiers::ALT)
        }]
    );
}

#[test]
fn an_incomplete_sequence_given_up_on_is_dropped_never_typed() {
    let mut decoder = Decoder::default();
    decoder.feed(b"\x1b[?62;5");
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.pending(), Pending::Sequence);
    assert_eq!(decoder.flush(), Some(Token::Ignored));
    assert_eq!(decoder.next(), None);
}

#[test]
fn replies_to_the_queries() {
    assert_eq!(
        decode(b"\x1b[?62;22;52c"),
        vec![Token::Reply(Reply::PrimaryAttributes(vec![62, 22, 52]))]
    );
    assert_eq!(
        decode(b"\x1b[>1;4000;29c"),
        vec![Token::Reply(Reply::SecondaryAttributes(vec![1, 4000, 29]))]
    );
    assert_eq!(
        decode(b"\x1bP>|kitty(0.35.2)\x1b\\"),
        vec![Token::Reply(Reply::Version("kitty(0.35.2)".into()))]
    );
    assert_eq!(
        decode(b"\x1b[?1u"),
        vec![Token::Reply(Reply::KittyKeyboard(1))]
    );
    assert_eq!(
        decode(b"\x1b[?2026;2$y"),
        vec![Token::Reply(Reply::Mode {
            mode: 2026,
            setting: 2
        })]
    );
}

#[test]
fn colour_replies_end_in_st_or_bel_and_scale_to_eight_bits() {
    assert_eq!(
        decode(b"\x1b]11;rgb:ffff/8080/0000\x1b\\\x1b]10;rgb:f/80/000\x07"),
        vec![
            Token::Reply(Reply::Color {
                slot: ColorSlot::Background,
                rgb: Rgb {
                    r: 255,
                    g: 128,
                    b: 0
                }
            }),
            Token::Reply(Reply::Color {
                slot: ColorSlot::Foreground,
                rgb: Rgb {
                    r: 255,
                    g: 128,
                    b: 0
                }
            }),
        ]
    );
    assert_eq!(
        decode(b"\x1b]4;12;rgb:0000/0000/ffff\x1b\\"),
        vec![Token::Reply(Reply::Color {
            slot: ColorSlot::Palette(12),
            rgb: Rgb { r: 0, g: 0, b: 255 }
        })]
    );
}

#[test]
fn the_version_reply_keeps_no_control_characters() {
    assert_eq!(
        decode(b"\x1bP>|evil\x07\x08term\x1b\\"),
        vec![Token::Reply(Reply::Version("evilterm".into()))]
    );
}

#[test]
fn what_is_neither_key_nor_reply_is_ignored_whole() {
    // Mouse, focus, a kitty key, XTGETTCAP, an APC that is no reply to
    // a graphics query, an unknown OSC.
    for bytes in [
        &b"\x1b[<0;10;5M"[..],
        b"\x1b[M #!",
        b"\x1b[I",
        b"\x1b[97u",
        b"\x1bP0+r5463\x1b\\",
        b"\x1b_G\x1b\\",
        b"\x1b]52;c;aGk=\x07",
    ] {
        assert_eq!(decode(bytes), vec![Token::Ignored], "{bytes:?}");
    }
}

#[test]
fn bracketed_paste_is_one_token() {
    assert_eq!(
        decode(b"\x1b[200~a\x1b[Ab\x1b[201~j"),
        vec![Token::Paste("a\x1b[Ab".into()), ch('j')]
    );
}

#[test]
fn a_sequence_broken_by_a_new_escape_is_dropped_and_the_new_one_decoded() {
    assert_eq!(
        decode(b"\x1b]11;rgb:\x1b[A"),
        vec![Token::Ignored, key(KeyCode::Up)]
    );
}

fn replies() -> Vec<&'static [u8]> {
    vec![
        b"\x1b[?62;22;52c",
        b"\x1b[>1;4000;29c",
        b"\x1bP>|kitty(0.35.2)\x1b\\",
        b"\x1bP>|Zellij(0.43.1)\x1b\\",
        b"\x1b[?0u",
        b"\x1b[?2026;1$y",
        b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\",
        b"\x1b]10;rgb:cccc/cccc/cccc\x07",
        b"\x1b]4;1;rgb:cdcd/0000/0000\x1b\\",
        b"\x1bP0+r\x1b\\",
        b"\x1bP1$r0m\x1b\\",
        b"\x1b_Gi=1;OK\x1b\\",
        b"\x1b_Gi=31;ENOENT:no such picture\x1b\\",
        b"\x1b[6;20;9t",
        b"\x1b[6;0;0t",
    ]
}

fn split(bytes: &[u8], cuts: &[usize]) -> Vec<Token> {
    let mut decoder = Decoder::default();
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut cuts: Vec<usize> = cuts.iter().map(|cut| cut % (bytes.len() + 1)).collect();
    cuts.sort_unstable();
    for end in cuts.into_iter().chain([bytes.len()]) {
        decoder.feed(&bytes[start..end.max(start)]);
        start = end.max(start);
        for token in decoder.by_ref() {
            tokens.push(token);
        }
    }
    tokens
}

proptest! {
    /// However a stream of keys and replies is split into reads, it
    /// decodes to the same tokens: a slow link changes nothing.
    #[test]
    fn decoding_does_not_depend_on_how_the_bytes_are_split(
        picks in prop::collection::vec((0..replies().len(), "[a-zA-Z0-9 ;:\\[]{0,3}"), 0..8),
        cuts in prop::collection::vec(any::<usize>(), 0..12),
    ) {
        let replies = replies();
        let mut bytes = Vec::new();
        for (reply, text) in &picks {
            bytes.extend_from_slice(replies[*reply]);
            bytes.extend_from_slice(text.as_bytes());
        }
        prop_assert_eq!(split(&bytes, &cuts), decode(&bytes));
    }

    /// A reply never yields a key, whole or in fragments.
    #[test]
    fn replies_never_become_keys(
        reply in 0..replies().len(),
        cuts in prop::collection::vec(any::<usize>(), 0..12),
    ) {
        let bytes = replies()[reply];
        let tokens = split(bytes, &cuts);
        prop_assert_eq!(tokens.len(), 1);
        prop_assert!(!matches!(tokens[0], Token::Key(_)), "{:?}", tokens);
    }
}

fn alt(code: KeyCode) -> Token {
    with(code, KeyModifiers::ALT)
}

#[test]
fn escape_and_a_string_introducer_typed_is_an_alt_key_not_a_string() {
    // Esc then `]`, `P`, `X`, `^` or `_` typed quickly, or in one read
    // over a slow link: crossterm made one Alt key of it, and what
    // follows is typed text, never the body of a string.
    let shift_alt = KeyModifiers::SHIFT | KeyModifiers::ALT;
    assert_eq!(
        decode(b"\x1b]jk"),
        vec![alt(KeyCode::Char(']')), ch('j'), ch('k')]
    );
    assert_eq!(
        decode(b"\x1bPjk"),
        vec![with(KeyCode::Char('P'), shift_alt), ch('j'), ch('k')]
    );
    assert_eq!(
        decode(b"\x1bP>x"),
        vec![with(KeyCode::Char('P'), shift_alt), ch('>'), ch('x')]
    );
    assert_eq!(
        decode(b"\x1bXa\x1b^a\x1b_a"),
        vec![
            with(KeyCode::Char('X'), shift_alt),
            ch('a'),
            alt(KeyCode::Char('^')),
            ch('a'),
            alt(KeyCode::Char('_')),
            ch('a'),
        ]
    );
}

#[test]
fn a_string_introducer_alone_waits_and_is_an_alt_key_once_flushed() {
    let mut decoder = Decoder::default();
    decoder.feed(b"\x1b]");
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.flush(), Some(alt(KeyCode::Char(']'))));
    // The start of a reply waits for the rest.
    decoder.feed(b"\x1bP>");
    assert_eq!(decoder.next(), None);
    decoder.feed(b"|kitty\x1b\\");
    assert_eq!(
        decoder.next(),
        Some(Token::Reply(Reply::Version("kitty".into())))
    );
}

#[test]
fn a_paste_waits_for_its_end_however_long_it_takes() {
    let mut decoder = Decoder::default();
    decoder.feed(b"\x1b[200~abc");
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.pending(), Pending::Paste);
    decoder.feed(b"def\x1b[201~j");
    assert_eq!(decoder.next(), Some(Token::Paste("abcdef".into())));
    assert_eq!(decoder.next(), Some(ch('j')));
}

#[test]
fn a_paste_too_long_to_keep_is_cut_and_the_rest_dropped_to_its_end_never_typed() {
    // The cut paste may come out as soon as the limit is passed or once
    // its end marker is read: the tokens are collected after each read.
    let mut decoder = Decoder::with_paste_limit(8);
    decoder.feed(b"\x1b[200~0123456789abcdef");
    let mut tokens: Vec<Token> = decoder.by_ref().collect();
    assert_eq!(decoder.pending(), Pending::Paste);
    decoder.feed(b"xyz\x1b[20");
    tokens.extend(decoder.by_ref());
    assert_eq!(decoder.pending(), Pending::Paste);
    decoder.feed(b"1~j");
    tokens.extend(decoder.by_ref());
    assert_eq!(tokens, vec![Token::PasteCut("01234567".into()), ch('j')]);
    assert_eq!(decoder.pending(), Pending::Nothing);
}

#[test]
fn the_tail_of_a_csi_given_up_on_is_swallowed_too() {
    let mut decoder = Decoder::default();
    decoder.feed(b"\x1b[?62;");
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.flush(), Some(Token::Ignored));
    // The rest of the late reply arrives: none of it is typed.
    decoder.feed(b"22;52c");
    assert_eq!(decoder.next(), None);
    decoder.feed(b"j");
    assert_eq!(decoder.next(), Some(ch('j')));
}

#[test]
fn swallowing_a_csi_tail_ends_when_given_up_on_again() {
    let mut decoder = Decoder::default();
    decoder.feed(b"\x1b[1;");
    decoder.flush();
    assert_eq!(decoder.pending(), Pending::Sequence);
    decoder.flush();
    assert_eq!(decoder.pending(), Pending::Nothing);
    decoder.feed(b"j");
    assert_eq!(decoder.next(), Some(ch('j')));
}

#[test]
fn csi_alone_given_up_on_is_no_key_and_what_follows_is_typed() {
    // `ESC [` may be the start of a paste whose rest comes after the
    // timeout: it is not Alt-[, so that the paste is never typed (a
    // paste start split there is tested below). What follows once the
    // reader has stopped waiting for the rest of the marker is typed;
    // what follows in the next read may be the tail of a sequence (a
    // CSI split after `ESC [` is tested below).
    let mut decoder = Decoder::default();
    decoder.feed(b"\x1b[");
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.flush(), Some(Token::Ignored));
    let mut tokens = Vec::new();
    pause(&mut decoder, &mut tokens);
    decoder.feed(b"j");
    tokens.extend(decoder.by_ref());
    tokens.retain(|token| *token != Token::Ignored);
    assert_eq!(tokens, vec![ch('j')]);
}

#[test]
fn linux_console_function_keys() {
    assert_eq!(
        decode(b"\x1b[[A\x1b[[B\x1b[[E"),
        vec![key(KeyCode::F(1)), key(KeyCode::F(2)), key(KeyCode::F(5))]
    );
}

#[test]
fn an_escape_before_a_byte_that_is_no_key_drops_both() {
    assert_eq!(decode(b"\x1b\xffj"), vec![Token::Ignored, ch('j')]);
}

/// A paste of `size` bytes of text, with both markers.
fn big_paste(size: usize) -> Vec<u8> {
    let mut bytes = b"\x1b[200~".to_vec();
    bytes.extend((0..size).map(|i| b'a' + (i % 26) as u8));
    bytes.extend_from_slice(b"\x1b[201~");
    bytes
}

/// The bytes of `bytes`, fed `chunk` at a time to a default decoder,
/// with every token taken after each read; also the most bytes the
/// decoder held right after a read.
fn decode_in_chunks(bytes: &[u8], chunk: usize) -> (Vec<Token>, usize) {
    let mut decoder = Decoder::default();
    let mut tokens = Vec::new();
    let mut most = 0;
    for piece in bytes.chunks(chunk) {
        decoder.feed(piece);
        most = most.max(decoder.held_bytes());
        tokens.extend(decoder.by_ref());
    }
    (tokens, most)
}

/// The longest start of `text` of at most `limit` bytes that ends at a
/// character boundary.
fn kept(text: &str, limit: usize) -> &str {
    let mut end = limit.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[test]
fn a_paste_over_16_mib_is_cut_to_its_first_64_kib_in_linear_time() {
    // One byte over the old 16 MiB limit, which dropped such a paste
    // without a word; a key after it.
    let mut bytes = big_paste(16 * 1024 * 1024 + 1);
    bytes.push(b'j');
    let body = std::str::from_utf8(&bytes[6..6 + PASTE_LIMIT]).unwrap();
    let expected = vec![Token::PasteCut(body.to_owned()), ch('j')];
    assert_eq!(decode(&bytes), expected);

    let started = std::time::Instant::now();
    let (tokens, _) = decode_in_chunks(&bytes, 4096);
    let took = started.elapsed();
    assert_eq!(tokens, expected);
    assert!(
        took < std::time::Duration::from_secs(10),
        "decoding took {took:?}"
    );
}

#[test]
fn a_paste_is_cut_at_a_character_boundary_and_one_of_64_kib_is_whole() {
    // 100 001 bytes of two-byte characters after one byte: the 64 KiB
    // limit falls inside a character, which is left out whole.
    let long = format!("a{}", "é".repeat(50_000));
    let mut bytes = format!("\x1b[200~{long}\x1b[201~j").into_bytes();
    let cut = format!("a{}", "é".repeat(32_767));
    assert_eq!(cut.len(), PASTE_LIMIT - 1);
    assert_eq!(decode(&bytes), vec![Token::PasteCut(cut), ch('j')]);

    // Exactly 64 KiB is not cut.
    let whole = "é".repeat(32_768);
    assert_eq!(whole.len(), PASTE_LIMIT);
    bytes = format!("\x1b[200~{whole}\x1b[201~j").into_bytes();
    assert_eq!(decode(&bytes), vec![Token::Paste(whole), ch('j')]);
}

#[test]
fn the_decoder_holds_about_the_limit_for_a_paste_however_long() {
    // A 16 MiB paste in 4 KiB reads: what the decoder holds stays near
    // the 64 KiB it keeps, never the whole paste.
    let bytes = big_paste(16 * 1024 * 1024 + 1);
    let (tokens, most) = decode_in_chunks(&bytes, 4096);
    assert_eq!(tokens.len(), 1);
    assert!(
        most <= 2 * PASTE_LIMIT + 4096,
        "the decoder held {most} bytes"
    );
}

#[test]
fn a_paste_end_split_across_two_reads_is_found_at_every_split() {
    let end = b"\x1b[201~";
    for at in 0..=end.len() {
        let mut decoder = Decoder::default();
        decoder.feed(b"\x1b[200~hello");
        decoder.feed(&end[..at]);
        let mut tokens: Vec<Token> = decoder.by_ref().collect();
        decoder.feed(&end[at..]);
        decoder.feed(b"jk");
        tokens.extend(decoder.by_ref());
        assert_eq!(
            tokens,
            vec![Token::Paste("hello".into()), ch('j'), ch('k')],
            "split at {at}"
        );
    }
}

proptest! {
    /// However a paste, with keys around it, is split into reads, it
    /// decodes to the same tokens.
    #[test]
    fn a_paste_decodes_the_same_however_it_is_split(
        before in "[a-z]{0,3}",
        body in "[a-z\\x1b\\[0-9~]{0,40}",
        after in "[a-z]{0,3}",
        cuts in prop::collection::vec(any::<usize>(), 0..12),
    ) {
        let mut bytes = before.into_bytes();
        bytes.extend_from_slice(b"\x1b[200~");
        bytes.extend_from_slice(body.as_bytes());
        bytes.extend_from_slice(b"\x1b[201~");
        bytes.extend_from_slice(after.as_bytes());
        prop_assert_eq!(split(&bytes, &cuts), decode(&bytes));
    }
}

/// `bytes` fed to a decoder that keeps `limit` bytes of a paste, split
/// at `cuts` as [`split`] does.
fn split_limited(bytes: &[u8], cuts: &[usize], limit: usize) -> Vec<Token> {
    let mut decoder = Decoder::with_paste_limit(limit);
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut cuts: Vec<usize> = cuts.iter().map(|cut| cut % (bytes.len() + 1)).collect();
    cuts.sort_unstable();
    for end in cuts.into_iter().chain([bytes.len()]) {
        decoder.feed(&bytes[start..end.max(start)]);
        start = end.max(start);
        tokens.extend(decoder.by_ref());
    }
    tokens
}

proptest! {
    /// However long a paste is and however it is split into reads, it
    /// comes out as the longest start of it that fits the limit and
    /// ends at a character boundary, said to be cut exactly when it was
    /// longer; the keys around it still decode.
    #[test]
    fn a_paste_keeps_its_first_bytes_and_is_cut_only_when_longer(
        before in "[a-z]{0,3}",
        body in "[a-z\\[0-9~é語😀]{0,60}",
        after in "[a-z]{0,3}",
        limit in 0usize..48,
        cuts in prop::collection::vec(any::<usize>(), 0..12),
    ) {
        let mut bytes = before.clone().into_bytes();
        bytes.extend_from_slice(b"\x1b[200~");
        bytes.extend_from_slice(body.as_bytes());
        bytes.extend_from_slice(b"\x1b[201~");
        bytes.extend_from_slice(after.as_bytes());
        let paste = if body.len() > limit {
            let text = kept(&body, limit);
            prop_assert!(text.len() + 4 > limit);
            Token::PasteCut(text.to_owned())
        } else {
            Token::Paste(body.clone())
        };
        let expected: Vec<Token> = before
            .chars()
            .map(ch)
            .chain([paste])
            .chain(after.chars().map(ch))
            .collect();
        prop_assert_eq!(split_limited(&bytes, &cuts, limit), expected);
    }
}

/// The shortest start of a paste's start marker, `ESC [`, that a
/// timeout between it and the rest must not make keys of. (After a
/// lone `ESC` the timeout gives the Escape key.)
const FIRST_SPLIT: usize = 2;

/// `first`, then the timeout flush the reader does when no more bytes
/// come in time, then `rest`: the tokens, taken after each step,
/// without the [`Token::Ignored`] ones, which the reader drops.
fn flushed_between(first: &[u8], rest: &[u8]) -> Vec<Token> {
    let mut decoder = Decoder::default();
    decoder.feed(first);
    let mut tokens: Vec<Token> = decoder.by_ref().collect();
    tokens.extend(decoder.flush());
    decoder.feed(rest);
    tokens.extend(decoder.by_ref());
    tokens.retain(|token| *token != Token::Ignored);
    tokens
}

#[test]
fn a_paste_start_split_by_a_timeout_is_still_a_paste_at_every_split() {
    // Over ssh, mosh or et the start marker can arrive in two reads
    // with the ESC timeout between them: the paste must not be typed.
    let start = b"\x1b[200~";
    let wrong: Vec<_> = (FIRST_SPLIT..start.len())
        .map(|at| {
            let mut rest = start[at..].to_vec();
            rest.extend_from_slice(b"hello\x1b[201~");
            (at, flushed_between(&start[..at], &rest))
        })
        .filter(|(_, tokens)| *tokens != vec![Token::Paste("hello".into())])
        .collect();
    assert!(wrong.is_empty(), "split after so many bytes: {wrong:?}");
}

#[test]
fn a_paste_start_split_by_a_timeout_between_keys_is_still_a_paste() {
    let start = b"\x1b[200~";
    let expected = vec![
        ch('j'),
        ch('k'),
        Token::Paste("he\rllo".into()),
        ch('g'),
        with(KeyCode::Char('G'), KeyModifiers::SHIFT),
    ];
    let wrong: Vec<_> = (FIRST_SPLIT..start.len())
        .map(|at| {
            let mut first = b"jk".to_vec();
            first.extend_from_slice(&start[..at]);
            let mut rest = start[at..].to_vec();
            rest.extend_from_slice(b"he\rllo\x1b[201~gG");
            (at, flushed_between(&first, &rest))
        })
        .filter(|(_, tokens)| *tokens != expected)
        .collect();
    assert!(wrong.is_empty(), "split after so many bytes: {wrong:?}");
}

#[test]
fn a_lone_escape_is_still_the_escape_key_after_the_timeout() {
    // Escape closes a prompt: holding back a paste's start must not
    // keep a lone ESC from acting once the timeout has passed.
    let mut decoder = Decoder::default();
    decoder.feed(b"j\x1b");
    assert_eq!(decoder.next(), Some(ch('j')));
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.pending(), Pending::Escape);
    assert_eq!(decoder.flush(), Some(key(KeyCode::Esc)));
    assert_eq!(decoder.pending(), Pending::Nothing);
    decoder.feed(b"k");
    assert_eq!(decoder.next(), Some(ch('k')));
}

proptest! {
    /// Whatever its text, a paste whose start marker is split after
    /// `ESC [` or later, with the timeout between the reads, is the one
    /// paste the bytes in one read decode to: never keys.
    #[test]
    fn a_paste_start_split_by_a_timeout_decodes_as_if_unsplit(
        before in "[a-z]{0,3}",
        text in "[^\\x1b]{0,40}",
        after in "[a-z]{0,3}",
        at in FIRST_SPLIT..6,
    ) {
        let mut bytes = before.clone().into_bytes();
        bytes.extend_from_slice(b"\x1b[200~");
        bytes.extend_from_slice(text.as_bytes());
        bytes.extend_from_slice(b"\x1b[201~");
        bytes.extend_from_slice(after.as_bytes());
        let (first, rest) = bytes.split_at(before.len() + at);
        let expected: Vec<Token> = before
            .chars()
            .map(ch)
            .chain([Token::Paste(text.clone())])
            .chain(after.chars().map(ch))
            .collect();
        prop_assert_eq!(&decode(&bytes), &expected);
        prop_assert_eq!(flushed_between(first, rest), expected);
    }
}

/// What the reader ([`pathlamp_term::input::Reader`]) does, one step at
/// a time.
#[derive(Debug, Clone, Copy)]
enum Io<'a> {
    /// These bytes arrive in one read.
    Read(&'a [u8]),
    /// No bytes come in time: one timeout.
    Timeout,
    /// No bytes come for a long while: timeouts until the reader waits
    /// without one.
    Pause,
}

/// One timeout, as the reader has it: it waits with a timeout, and so
/// flushes, only while the decoder holds back something that is not a
/// paste (`pending()` is `Escape` or `Sequence`); otherwise it waits
/// for bytes however long they take, and never flushes.
fn timeout(decoder: &mut Decoder, tokens: &mut Vec<Token>) {
    if matches!(decoder.pending(), Pending::Escape | Pending::Sequence) {
        tokens.extend(decoder.flush());
        tokens.extend(decoder.by_ref());
    }
}

/// Timeouts while the reader would still time out.
fn pause(decoder: &mut Decoder, tokens: &mut Vec<Token>) {
    for _ in 0..16 {
        if !matches!(decoder.pending(), Pending::Escape | Pending::Sequence) {
            return;
        }
        timeout(decoder, tokens);
    }
    panic!(
        "the reader would time out for ever: {:?}",
        decoder.pending()
    );
}

/// The tokens the reader takes from `script`, without the
/// [`Token::Ignored`] ones, which it drops.
fn reader(script: &[Io]) -> Vec<Token> {
    let mut decoder = Decoder::default();
    let mut tokens = Vec::new();
    for step in script {
        match *step {
            Io::Read(bytes) => {
                decoder.feed(bytes);
                tokens.extend(decoder.by_ref());
            }
            Io::Timeout => timeout(&mut decoder, &mut tokens),
            Io::Pause => pause(&mut decoder, &mut tokens),
        }
    }
    tokens.retain(|token| *token != Token::Ignored);
    tokens
}

fn keys(tokens: &[Token]) -> Vec<&Token> {
    tokens
        .iter()
        .filter(|token| matches!(token, Token::Key(_)))
        .collect()
}

/// The keys among `tokens`, short: a character for a character key
/// (`A` for Shift-A), the key's debug form for any other.
fn typed(tokens: &[Token]) -> String {
    keys(tokens)
        .into_iter()
        .map(|token| match token {
            Token::Key(KeyEvent {
                code: KeyCode::Char(c),
                ..
            }) => c.to_string(),
            other => format!(" {other:?} "),
        })
        .collect()
}

/// Where a graphics reply can be cut so that its start is no key typed:
/// after `ESC _ G`. (`ESC` alone is the Escape key after a timeout, and
/// `ESC _` a key with Alt.)
const GRAPHICS_START: usize = 3;

proptest! {
    /// A graphics reply over a slow link, after the batch is over: the
    /// reader's timeout falls inside it. The start is dropped, and what
    /// comes after it is the rest of the reply, not keys; the key after
    /// the reply is one.
    #[test]
    fn a_graphics_reply_split_by_a_timeout_is_never_a_key(
        id in 1u32..5000,
        message in "OK|E[A-Z]{3,12}:[a-zA-Z0-9 ,.=;/_-]{0,40}",
        at in any::<prop::sample::Index>(),
    ) {
        let reply = format!("\x1b_Gi={id};{message}\x1b\\");
        let at = GRAPHICS_START + at.index(reply.len() - GRAPHICS_START);
        let (first, rest) = reply.as_bytes().split_at(at);
        let tokens = reader(&[Io::Read(first), Io::Timeout, Io::Read(rest), Io::Read(b"q")]);
        let q = ch('q');
        prop_assert_eq!(
            keys(&tokens),
            vec![&q],
            "{:?} split after {} gave {}",
            reply,
            at,
            typed(&tokens)
        );
    }
}

/// The rest of it may never come: then the keys typed later are keys.
#[test]
fn a_graphics_reply_given_up_on_for_good_swallows_no_key() {
    for start in ["\x1b_G", "\x1b_Gi=31", "\x1b_Gi=31;OK", "\x1b_Gi=31;OK\x1b"] {
        let tokens = reader(&[Io::Read(start.as_bytes()), Io::Pause, Io::Read(b"jk")]);
        assert_eq!(typed(&tokens), "jk", "{start:?}");
    }
}

/// The rest of CSI sequences a terminal sends, after `ESC [`: mouse
/// reports, replies, keys and focus reports.
const CSI_TAILS: &[&[u8]] = &[
    b"<0;5;5M",
    b"<0;5;5m",
    b"<64;10;3M",
    b"<35;80;24M",
    b"?62;c",
    b"?62;22;52c",
    b">1;4000;29c",
    b"?2026;1$y",
    b"?0u",
    b"A",
    b"B",
    b"C",
    b"D",
    b"H",
    b"1;5A",
    b"5~",
    b"24~",
    b"2;5A",
    b"I",
    b"O",
];

#[test]
fn a_csi_split_after_esc_bracket_by_a_timeout_is_no_key() {
    // Over ssh, mosh or et a mouse report, a reply or an arrow key can
    // arrive in two reads with the timeout after `ESC [`: its tail must
    // not be typed (`?` would open the backward search, `A` be Shift-A).
    let wrong: Vec<_> = CSI_TAILS
        .iter()
        .flat_map(|tail| {
            let mut with_key = tail.to_vec();
            with_key.push(b'q');
            [
                reader(&[
                    Io::Read(b"\x1b["),
                    Io::Timeout,
                    Io::Read(tail),
                    Io::Read(b"q"),
                ]),
                reader(&[Io::Read(b"\x1b["), Io::Timeout, Io::Read(&with_key)]),
            ]
            .map(|tokens| (String::from_utf8_lossy(tail).into_owned(), tokens))
        })
        .filter(|(_, tokens)| keys(tokens) != vec![&ch('q')])
        .map(|(tail, tokens)| format!("{tail} gave {}", typed(&tokens)))
        .collect();
    assert!(wrong.is_empty(), "tails typed: {wrong:#?}");
}

/// The starts of a paste's start marker a timeout gives up on, after
/// which what is typed must be keys once the reader stops waiting.
const GIVEN_UP: &[&[u8]] = &[b"\x1b[", b"\x1b[2"];

#[test]
fn a_given_up_paste_start_expires_and_a_count_typed_after_it_is_keys() {
    // Esc then `[` typed quickly, then a pause: `2j` (a count) must not
    // be swallowed as the tail of a CSI sequence.
    let wrong: Vec<_> = GIVEN_UP
        .iter()
        .flat_map(|start| {
            [
                reader(&[Io::Read(start), Io::Pause, Io::Read(b"2j")]),
                reader(&[
                    Io::Read(start),
                    Io::Pause,
                    Io::Read(b"2"),
                    Io::Pause,
                    Io::Read(b"j"),
                ]),
                reader(&[
                    Io::Read(start),
                    Io::Pause,
                    Io::Read(b"2"),
                    Io::Timeout,
                    Io::Read(b"j"),
                ]),
            ]
            .map(|tokens| (String::from_utf8_lossy(start).into_owned(), tokens))
        })
        .filter(|(_, tokens)| *tokens != decode(b"2j"))
        .map(|(start, tokens)| format!("{start:?} then 2j gave {}", typed(&tokens)))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_given_up_paste_start_expires_and_the_marker_typed_after_it_is_keys_not_a_paste() {
    // `2`, `0`, `0`, `~` typed slowly after it must not start a paste
    // that every later key (`q`, Ctrl-C) goes into.
    let wrong: Vec<_> = GIVEN_UP
        .iter()
        .flat_map(|start| {
            let slowly = reader(&[
                Io::Read(start),
                Io::Pause,
                Io::Read(b"2"),
                Io::Pause,
                Io::Read(b"0"),
                Io::Pause,
                Io::Read(b"0"),
                Io::Pause,
                Io::Read(b"~"),
                Io::Pause,
                Io::Read(b"q"),
            ]);
            let with_timeouts = reader(&[
                Io::Read(start),
                Io::Pause,
                Io::Read(b"2"),
                Io::Timeout,
                Io::Read(b"0"),
                Io::Timeout,
                Io::Read(b"0"),
                Io::Timeout,
                Io::Read(b"~"),
                Io::Timeout,
                Io::Read(b"q"),
            ]);
            [slowly, with_timeouts]
                .map(|tokens| (String::from_utf8_lossy(start).into_owned(), tokens))
        })
        .filter(|(_, tokens)| *tokens != decode(b"200~q"))
        .map(|(start, tokens)| {
            format!(
                "{start:?} then 200~q gave {tokens:?}: keys {}",
                typed(&tokens)
            )
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A DA1 reply, an SGR mouse report or a CSI key (an arrow, Home or End,
/// with or without a modifier, or a `~` key, not the paste markers).
fn csi_sequence() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        (0u16..100, 0u16..60).prop_map(|(class, feature)| format!("\x1b[?{class};{feature}c")),
        (0u16..96, 1u16..300, 1u16..100, any::<bool>()).prop_map(|(button, x, y, press)| {
            format!("\x1b[<{button};{x};{y}{}", if press { 'M' } else { 'm' })
        }),
        (
            prop::sample::select(vec!['A', 'B', 'C', 'D', 'H', 'F']),
            prop::option::of(2u8..9)
        )
            .prop_map(|(key, modifier)| match modifier {
                None => format!("\x1b[{key}"),
                Some(modifier) => format!("\x1b[1;{modifier}{key}"),
            }),
        prop::sample::select(vec![1u8, 2, 3, 4, 5, 6, 15, 17, 20, 21, 23, 24])
            .prop_map(|number| format!("\x1b[{number}~")),
    ]
    .prop_map(String::into_bytes)
}

proptest! {
    /// However a reply, a mouse report or a CSI key is split after its
    /// `ESC`, with the reader's timeout at the split, none of it is
    /// typed, and a key after it is. (Split after the `ESC` alone, the
    /// timeout makes it the Escape key.)
    #[test]
    fn a_csi_split_by_a_timeout_is_never_a_key(
        bytes in csi_sequence(),
        at in any::<prop::sample::Index>(),
    ) {
        let at = 2 + at.index(bytes.len() - 2);
        let (first, rest) = bytes.split_at(at);
        let tokens = reader(&[Io::Read(first), Io::Timeout, Io::Read(rest), Io::Read(b"q")]);
        let q = ch('q');
        prop_assert_eq!(
            keys(&tokens),
            vec![&q],
            "{:?} split after {} gave {}",
            String::from_utf8_lossy(&bytes),
            at,
            typed(&tokens)
        );
    }
}
