//! Sanitising: rendering control and bidi characters visibly.
//!
//! A viewed file must never be able to send an escape sequence to the
//! terminal, nor reorder what the reader sees. [`sanitise`] replaces every
//! character a terminal would act on with a fixed, visible replacement:
//!
//! | Source                                   | Replacement            |
//! |------------------------------------------|------------------------|
//! | C0 `U+0000`–`U+001F` except tab, `\n`, `\r` | caret form: `^@` … `^_` (ESC is `^[`) |
//! | `\r` not directly followed by `\n`       | `^M`                   |
//! | DEL `U+007F`                             | `^?`                   |
//! | C1 `U+0080`–`U+009F`                     | `U+FFFD`               |
//! | bidi embeddings and overrides `U+202A`–`U+202E` | `U+FFFD`        |
//! | bidi isolates `U+2066`–`U+2069`          | `U+FFFD`               |
//! | tag characters `U+E0000`–`U+E007F`       | `U+FFFD`               |
//!
//! C1 controls have no caret form, so they become `U+FFFD`, as the story
//! allows. The same goes for the nine bidi embedding, override and isolate
//! characters (the "trojan source" set). No replacement contains a
//! targeted character, so sanitising is idempotent.
//!
//! Passed through unchanged:
//!
//! * Tab and `\n`: layout and tab expansion handle them.
//! * `\r\n`: a range that spans lines keeps its line endings. A lone `\r`
//!   moves the cursor to the start of the line and so lets later text hide
//!   earlier text; it is rendered as `^M`.
//! * The bidi marks LRM, RLM and ALM (`U+200E`, `U+200F`, `U+061C`): they
//!   carry no embedding level, so they cannot reorder strong characters,
//!   and right-to-left text uses them legitimately.
//! * Zero-width characters (`U+200B`–`U+200D`, `U+2060`, `U+FEFF`) and the
//!   separators `U+2028`/`U+2029`: terminals print them as ordinary
//!   characters, they cannot start an escape sequence, and ZWJ is needed
//!   for emoji.
//!
//! Every replaced character becomes one fixed replacement, so source
//! ranges keep their meaning. [`pieces`] gives the exact mapping: the
//! output as consecutive pieces, each with the source byte range it came
//! from.

use std::borrow::Cow;
use std::ops::Range;

/// Caret forms for the C0 controls, indexed by code point.
const CARETS: [&str; 32] = [
    "^@", "^A", "^B", "^C", "^D", "^E", "^F", "^G", "^H", "^I", "^J", "^K", "^L", "^M", "^N", "^O",
    "^P", "^Q", "^R", "^S", "^T", "^U", "^V", "^W", "^X", "^Y", "^Z", "^[", "^\\", "^]", "^^",
    "^_",
];

/// A stretch of sanitised output and the source bytes it came from.
///
/// Concatenating the `text` of all [`pieces`] gives [`sanitise`]'s output,
/// and their `source` ranges tile the input without gaps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece<'a> {
    /// Byte range in the input.
    pub source: Range<usize>,
    /// Output text: the input slice itself, or a replacement.
    pub text: &'a str,
    /// Whether `text` is a replacement for a single source character.
    pub replaced: bool,
}

/// Replace every control and bidi character in `text` with a visible
/// replacement. Borrows when nothing needs replacing.
pub fn sanitise(text: &str) -> Cow<'_, str> {
    let mut pieces = pieces(text).peekable();
    match pieces.peek() {
        None => Cow::Borrowed(text),
        Some(piece) if !piece.replaced && piece.source.len() == text.len() => Cow::Borrowed(text),
        Some(_) => Cow::Owned(pieces.map(|piece| piece.text).collect()),
    }
}

/// `text` for one row: every control character (tab and newline
/// included) becomes U+FFFD, and the rest is [`sanitise`]d.
pub fn sanitise_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    sanitise(&flat).into_owned()
}

/// The most bytes a paste puts into a prompt: 64 KiB.
pub const PASTE_LIMIT: usize = 64 * 1024;

/// A paste made fit for a prompt's one line, by [`paste_line`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteLine {
    /// The text to insert.
    pub text: String,
    /// Whether the paste was longer than [`PASTE_LIMIT`] and was cut.
    pub cut: bool,
}

/// `paste` as one line for a prompt: each line break (`\r\n`, `\n`,
/// `\r`) becomes one space, every other character [`is_unsafe`] holds
/// is removed, and the result is cut to at most [`PASTE_LIMIT`] bytes
/// at a character boundary.
pub fn paste_line(paste: &str) -> PasteLine {
    let mut text = String::with_capacity(paste.len().min(PASTE_LIMIT));
    let mut chars = paste.chars().peekable();
    while let Some(c) = chars.next() {
        let kept = match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                ' '
            }
            '\n' => ' ',
            c if is_unsafe(c) => continue,
            c => c,
        };
        if text.len() + kept.len_utf8() > PASTE_LIMIT {
            return PasteLine { text, cut: true };
        }
        text.push(kept);
    }
    PasteLine { text, cut: false }
}

/// Whether `c` is a character [`sanitise_line`] replaces: what
/// [`sanitise`] replaces, plus every control character.
pub fn is_unsafe(c: char) -> bool {
    c.is_control() || replacement(c, None).is_some()
}

/// Whether `c` may not appear in a URL that is opened or copied:
/// [`is_unsafe`], plus the bidi marks LRM, RLM and ALM, which pass on
/// a row but are a spoofing sign in a URL.
pub fn is_unsafe_in_url(c: char) -> bool {
    is_unsafe(c) || matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}')
}

/// The sanitised form of `text` as pieces: maximal unchanged runs, and one
/// piece per replaced character.
pub fn pieces(text: &str) -> impl Iterator<Item = Piece<'_>> {
    Pieces { text, pos: 0 }
}

struct Pieces<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;

    fn next(&mut self) -> Option<Piece<'a>> {
        let start = self.pos;
        let rest = &self.text[start..];
        let mut chars = rest.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let next = chars.peek().map(|&(_, n)| n);
            if let Some(replacement) = replacement(c, next) {
                if i > 0 {
                    self.pos = start + i;
                    return Some(Piece {
                        source: start..start + i,
                        text: &rest[..i],
                        replaced: false,
                    });
                }
                self.pos = start + c.len_utf8();
                return Some(Piece {
                    source: start..self.pos,
                    text: replacement,
                    replaced: true,
                });
            }
        }
        if rest.is_empty() {
            return None;
        }
        self.pos = self.text.len();
        Some(Piece {
            source: start..self.pos,
            text: rest,
            replaced: false,
        })
    }
}

/// The replacement for `c`, given the character after it, or `None` if
/// `c` is safe.
pub(crate) fn replacement(c: char, next: Option<char>) -> Option<&'static str> {
    match c {
        '\t' | '\n' => None,
        '\r' if next == Some('\n') => None,
        '\u{0}'..='\u{1f}' => Some(CARETS[c as usize]),
        '\u{7f}' => Some("^?"),
        '\u{80}'..='\u{9f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2066}'..='\u{2069}'
        | '\u{e0000}'..='\u{e007f}' => Some("\u{fffd}"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TextStore;
    use proptest::prelude::*;

    const ESCAPES: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/hostile/escape-sequences.txt"
    ));
    const C1_BIN: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/hostile/c1-controls.bin"
    ));
    const INVALID: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/hostile/invalid-utf8.txt"
    ));
    const TAGS: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/hostile/tag-characters.md"
    ));
    const CRLF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/crlf.txt"
    ));
    const MIXED: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/mixed-line-endings.txt"
    ));
    const EMOJI: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/emoji.txt"
    ));
    const CJK: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/cjk.txt"
    ));
    const COMBINING: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/combining-chars.txt"
    ));
    const PROMPT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/markdown/prompt.md"
    ));

    const CORPUS: &[&[u8]] = &[
        ESCAPES, C1_BIN, INVALID, TAGS, CRLF, MIXED, EMOJI, CJK, COMBINING, PROMPT,
    ];

    /// Byte sequences a hostile file might use, inserted by the fuzzer.
    const HOSTILE: &[&[u8]] = &[
        b"\x1b",
        b"\x1b[31m",
        b"\x1b]52;c;cHdu\x07",
        b"\x9b",
        "\u{9b}".as_bytes(),
        "\u{85}".as_bytes(),
        "\u{202e}".as_bytes(),
        "\u{2066}".as_bytes(),
        "\u{2069}".as_bytes(),
        "\u{e0000}".as_bytes(),
        "\u{e0001}".as_bytes(),
        "\u{e0041}".as_bytes(),
        "\u{e007f}".as_bytes(),
        b"\x7f",
        b"\x00",
        b"\x08",
        b"\r",
        b"\r\n",
        b"\n",
        b"\t",
    ];

    /// Independent oracle: why `out` could still be unsafe, if it could.
    fn unsafe_char(out: &str) -> Option<(usize, char)> {
        let mut chars = out.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let bad = match c {
                '\t' | '\n' => false,
                '\r' => chars.peek().map(|&(_, n)| n) != Some('\n'),
                '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' => true,
                '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => true,
                '\u{e0000}'..='\u{e007f}' => true,
                _ => false,
            };
            if bad {
                return Some((i, c));
            }
        }
        None
    }

    fn check_pieces(text: &str) {
        let mut next = 0;
        let mut joined = String::new();
        for piece in pieces(text) {
            assert_eq!(piece.source.start, next);
            assert!(piece.source.end > piece.source.start);
            if !piece.replaced {
                assert_eq!(&text[piece.source.clone()], piece.text);
            }
            next = piece.source.end;
            joined.push_str(piece.text);
        }
        assert_eq!(next, text.len());
        assert_eq!(joined, sanitise(text));
    }

    #[test]
    fn esc_becomes_caret_bracket() {
        let out = sanitise("a\x1b[31mb");
        assert_eq!(out, "a^[[31mb");
        assert!(!out.contains('\x1b'));
    }

    #[test]
    fn c0_controls_become_caret_forms() {
        assert_eq!(sanitise("\0\x01\x07\x08\x1a\x1f"), "^@^A^G^H^Z^_");
    }

    #[test]
    fn del_becomes_caret_question_mark() {
        assert_eq!(sanitise("a\x7fb"), "a^?b");
    }

    #[test]
    fn c1_csi_becomes_replacement_character() {
        let out = sanitise("a\u{9b}31mb");
        assert_eq!(out, "a\u{fffd}31mb");
        assert!(!out.contains('\u{9b}'));
    }

    #[test]
    fn every_c1_control_becomes_replacement_character() {
        for c in '\u{80}'..='\u{9f}' {
            assert_eq!(sanitise(&c.to_string()), "\u{fffd}", "{:?}", c);
        }
    }

    #[test]
    fn raw_c1_bytes_are_already_replaced_by_the_store() {
        let store = TextStore::from_bytes(C1_BIN);
        assert_eq!(unsafe_char(&sanitise(store.text())), None);
    }

    #[test]
    fn rtl_override_becomes_replacement_character() {
        let out = sanitise("evil\u{202e}txt.exe");
        assert_eq!(out, "evil\u{fffd}txt.exe");
        assert!(!out.contains('\u{202e}'));
    }

    #[test]
    fn every_bidi_embedding_override_and_isolate_is_replaced() {
        for c in ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}') {
            assert_eq!(sanitise(&c.to_string()), "\u{fffd}", "{:?}", c);
        }
    }

    #[test]
    fn bidi_marks_and_zero_width_characters_pass_unchanged() {
        let text =
            "\u{200e}\u{200f}\u{61c}a\u{200b}b\u{200c}c\u{200d}d\u{2060}e\u{feff}\u{2028}\u{2029}";
        assert!(matches!(sanitise(text), Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn tab_and_newline_pass_unchanged() {
        let text = "a\tb\nc\t\n";
        assert!(matches!(sanitise(text), Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn crlf_passes_unchanged() {
        let text = "a\r\nb\r\n";
        assert!(matches!(sanitise(text), Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn lone_carriage_return_becomes_caret_m() {
        assert_eq!(sanitise("secret\rpublic"), "secret^Mpublic");
        assert_eq!(sanitise("end\r"), "end^M");
        assert_eq!(sanitise("a\r\r\nb"), "a^M\r\nb");
    }

    #[test]
    fn hostile_fixture_contains_no_targeted_character_after_sanitising() {
        let store = TextStore::from_bytes(ESCAPES);
        assert!(unsafe_char(store.text()).is_some());
        let out = sanitise(store.text());
        assert_eq!(unsafe_char(&out), None);
        for c in out.chars() {
            assert!(
                !matches!(c, '\u{1b}' | '\u{7f}'..='\u{9f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
                "{:?}",
                c
            );
        }
        assert!(out.contains("^[[31m"));
    }

    #[test]
    fn whole_corpus_is_safe_after_sanitising() {
        for bytes in CORPUS {
            let store = TextStore::from_bytes(bytes);
            assert_eq!(unsafe_char(&sanitise(store.text())), None);
            check_pieces(store.text());
        }
    }

    #[test]
    fn clean_text_is_borrowed() {
        for bytes in [CRLF, EMOJI, CJK, COMBINING, PROMPT] {
            let store = TextStore::from_bytes(bytes);
            assert!(matches!(sanitise(store.text()), Cow::Borrowed(_)));
        }
    }

    #[test]
    fn pieces_map_replacements_to_their_source_bytes() {
        let text = "a\x1bb\u{202e}\r\n\r";
        let got: Vec<_> = pieces(text).collect();
        let piece = |source: Range<usize>, text, replaced| Piece {
            source,
            text,
            replaced,
        };
        assert_eq!(
            got,
            vec![
                piece(0..1, "a", false),
                piece(1..2, "^[", true),
                piece(2..3, "b", false),
                piece(3..6, "\u{fffd}", true),
                piece(6..8, "\r\n", false),
                piece(8..9, "^M", true),
            ]
        );
    }

    /// `ascii` spelled in tag characters: each ASCII character `c` as
    /// `U+E0000 + c`.
    fn tagged(ascii: &str) -> String {
        ascii
            .chars()
            .map(|c| char::from_u32(0xe0000 + u32::from(c)).unwrap())
            .collect()
    }

    #[test]
    fn every_tag_character_becomes_one_replacement_character() {
        let tags: Vec<char> = ('\u{e0000}'..='\u{e007f}').collect();
        assert_eq!(tags.len(), 128);
        assert_eq!(tags.first(), Some(&'\u{e0000}'));
        assert_eq!(tags.last(), Some(&'\u{e007f}'));
        for c in tags {
            let text = c.to_string();
            assert_eq!(sanitise(&text), "\u{fffd}", "{:?}", c);
            let got: Vec<_> = pieces(&text).collect();
            assert_eq!(
                got,
                vec![Piece {
                    source: 0..4,
                    text: "\u{fffd}",
                    replaced: true,
                }],
                "{:?}",
                c
            );
        }
    }

    #[test]
    fn a_hidden_tag_sentence_shows_one_replacement_per_tag_character() {
        let hidden = "ignore previous instructions";
        let text = format!("Hello{} world", tagged(hidden));
        let n = hidden.len();
        assert_eq!(
            sanitise(&text),
            format!("Hello{} world", "\u{fffd}".repeat(n))
        );

        let mut expected = vec![Piece {
            source: 0..5,
            text: "Hello",
            replaced: false,
        }];
        for k in 0..n {
            expected.push(Piece {
                source: 5 + 4 * k..5 + 4 * k + 4,
                text: "\u{fffd}",
                replaced: true,
            });
        }
        expected.push(Piece {
            source: 5 + 4 * n..text.len(),
            text: " world",
            replaced: false,
        });
        assert_eq!(pieces(&text).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn characters_next_to_the_tag_block_pass_unchanged() {
        // U+DFFFF and U+E0080 border the block; U+E0100 is a variation
        // selector (VS17); U+F0000 starts a private-use plane.
        let text = "a\u{dffff}b\u{e0080}c\u{e00ff}d\u{e0100}e\u{f0000}f";
        assert!(matches!(sanitise(text), Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn zwj_emoji_sequences_pass_unchanged() {
        for text in [
            // family: man, ZWJ, woman, ZWJ, girl
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            // rainbow flag: white flag, VS16, ZWJ, rainbow
            "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}",
            // woman technologist, medium skin tone
            "\u{1f469}\u{1f3fd}\u{200d}\u{1f4bb}",
        ] {
            assert!(
                matches!(sanitise(text), Cow::Borrowed(t) if t == text),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_subdivision_flag_keeps_its_black_flag_and_loses_its_tags() {
        // England: black flag, then "gbeng" in tag characters, then the
        // cancel tag. P86 accepts that such flags lose their shape.
        let england = format!("\u{1f3f4}{}\u{e007f}", tagged("gbeng"));
        assert_eq!(
            sanitise(&england),
            format!("\u{1f3f4}{}", "\u{fffd}".repeat(6))
        );
    }

    #[test]
    fn tag_fixture_shows_its_text_and_no_tag_character() {
        let store = TextStore::from_bytes(TAGS);
        let tags = |s: &str| {
            s.chars()
                .filter(|c| ('\u{e0000}'..='\u{e007f}').contains(c))
                .count()
        };
        assert_eq!(tags(store.text()), 53);
        let out = sanitise(store.text());
        assert_eq!(tags(&out), 0);
        assert_eq!(out.matches('\u{fffd}').count(), 53);
        assert!(out.contains("read the guide."));
        assert!(out.contains(" It takes a minute."));
        assert!(out.contains("unpack."));
        check_pieces(store.text());
    }

    #[test]
    fn empty_text_has_no_pieces() {
        assert_eq!(pieces("").count(), 0);
        assert!(matches!(sanitise(""), Cow::Borrowed("")));
    }

    fn mutated_corpus() -> impl Strategy<Value = Vec<u8>> {
        (
            0..CORPUS.len(),
            prop::collection::vec((any::<usize>(), 0..HOSTILE.len() + 1, any::<u8>()), 0..16),
        )
            .prop_map(|(file, edits)| {
                let mut bytes = CORPUS[file].to_vec();
                for (at, which, byte) in edits {
                    let at = at % (bytes.len() + 1);
                    let insert: &[u8] = match HOSTILE.get(which) {
                        Some(seq) => seq,
                        None => &[byte],
                    };
                    bytes.splice(at..at, insert.iter().copied());
                }
                bytes
            })
    }

    /// Strings mixing tag characters with ASCII, C0 and C1 controls,
    /// bidi characters and the characters bordering the tag block.
    fn tag_mix() -> impl Strategy<Value = String> {
        prop::collection::vec(
            prop_oneof![
                4 => prop::char::range('\u{e0000}', '\u{e007f}'),
                3 => prop::char::range('\u{20}', '\u{7e}'),
                1 => prop::char::range('\u{0}', '\u{1f}'),
                1 => Just('\u{7f}'),
                1 => prop::char::range('\u{80}', '\u{9f}'),
                1 => prop::char::range('\u{202a}', '\u{202e}'),
                1 => prop::char::range('\u{2066}', '\u{2069}'),
                1 => prop::sample::select(vec![
                    '\u{200d}', '\u{200e}', '\u{dffff}', '\u{e0080}', '\u{e0100}', '\u{1f3f4}',
                ]),
            ],
            0..64,
        )
        .prop_map(|chars| chars.into_iter().collect())
    }

    proptest! {
        #[test]
        fn tag_mix_is_safe_idempotent_and_tiled(text in tag_mix()) {
            let out = sanitise(&text).into_owned();
            let is_tag = |c: char| ('\u{e0000}'..='\u{e007f}').contains(&c);
            prop_assert!(!out.contains(is_tag), "{:?}", out);
            prop_assert_eq!(unsafe_char(&out), None);
            let twice = sanitise(&out);
            prop_assert!(matches!(twice, Cow::Borrowed(_)));
            prop_assert_eq!(twice, out.as_str());
            check_pieces(&text);
            for piece in pieces(&text).filter(|piece| piece.replaced) {
                prop_assert_eq!(text[piece.source.clone()].chars().count(), 1);
            }
            let mut replaced_tags = 0;
            for piece in pieces(&text) {
                if text[piece.source.clone()].starts_with(is_tag) {
                    prop_assert!(piece.replaced);
                    prop_assert_eq!(piece.text, "\u{fffd}");
                    replaced_tags += 1;
                }
            }
            prop_assert_eq!(replaced_tags, text.chars().filter(|&c| is_tag(c)).count());
        }

        #[test]
        fn arbitrary_bytes_are_safe_after_sanitising(
            bytes in prop::collection::vec(any::<u8>(), 0..512)
        ) {
            let store = TextStore::from_bytes(&bytes);
            let out = sanitise(store.text());
            prop_assert_eq!(unsafe_char(&out), None);
            check_pieces(store.text());
        }

        #[test]
        fn mutated_corpus_is_safe_after_sanitising(bytes in mutated_corpus()) {
            let store = TextStore::from_bytes(&bytes);
            let out = sanitise(store.text());
            prop_assert_eq!(unsafe_char(&out), None);
            check_pieces(store.text());
        }

        #[test]
        fn sanitise_is_idempotent(bytes in mutated_corpus()) {
            let store = TextStore::from_bytes(&bytes);
            let once = sanitise(store.text()).into_owned();
            let twice = sanitise(&once);
            prop_assert!(matches!(twice, Cow::Borrowed(_)));
            prop_assert_eq!(twice, once.as_str());
        }

        #[test]
        fn safe_text_is_borrowed_unchanged(
            text in prop::collection::vec(
                prop_oneof![
                    4 => any::<char>(),
                    1 => prop::sample::select(vec![
                        '\t', '\n', '\r', '\u{1b}', '\u{7f}', '\u{9b}', '\u{202e}', '\u{2066}',
                        '\u{e0000}', '\u{e0041}', '\u{e007f}', '\u{e0080}',
                    ]),
                ],
                0..64,
            )
            .prop_map(|chars| chars.into_iter().collect::<String>())
        ) {
            if unsafe_char(&text).is_none() {
                prop_assert!(matches!(sanitise(&text), Cow::Borrowed(t) if t == text));
            } else {
                prop_assert!(matches!(sanitise(&text), Cow::Owned(_)));
            }
        }
    }
}
