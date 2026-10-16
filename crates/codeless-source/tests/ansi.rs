//! Coloured input to document (P58): SGR sequences become the `style`
//! of `text` spans over the visible stretches of each `line` block; the
//! escape bytes stay in the text, between the spans.

use codeless_model::{BlockKind, Document, DocumentKind, Span, SpanKind};
use codeless_source::{has_sgr, parse_ansi};
use codeless_text::TextStore;
use serde_json::Value;

const GIT_DIFF: &[u8] = include_bytes!("../../../fixtures/ansi/git-diff.txt");

fn doc(bytes: &[u8]) -> Document {
    parse_ansi("-", TextStore::from_bytes(bytes))
}

/// A span's style as its JSON has it: colours in the theme's text form,
/// a flag set only when it is `true`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Look {
    fg: Option<String>,
    bg: Option<String>,
    bold: bool,
    dim: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    reverse: bool,
}

impl Look {
    fn plain() -> Look {
        Look::default()
    }
    fn fg(colour: &str) -> Look {
        Look {
            fg: Some(colour.to_owned()),
            ..Look::default()
        }
    }
    fn bg(colour: &str) -> Look {
        Look {
            bg: Some(colour.to_owned()),
            ..Look::default()
        }
    }
    fn on(mut self, colour: &str) -> Look {
        self.bg = Some(colour.to_owned());
        self
    }
    fn bold(mut self) -> Look {
        self.bold = true;
        self
    }
    fn dim(mut self) -> Look {
        self.dim = true;
        self
    }
    fn italic(mut self) -> Look {
        self.italic = true;
        self
    }
    fn underline(mut self) -> Look {
        self.underline = true;
        self
    }
    fn strike(mut self) -> Look {
        self.strike = true;
        self
    }
    fn reverse(mut self) -> Look {
        self.reverse = true;
        self
    }
}

fn look(span: &Span) -> Look {
    let json = serde_json::to_value(span).unwrap();
    let Some(style) = json.get("style") else {
        return Look::plain();
    };
    let colour = |name: &str| style.get(name).and_then(Value::as_str).map(str::to_owned);
    let flag = |name: &str| style.get(name).and_then(Value::as_bool) == Some(true);
    Look {
        fg: colour("fg"),
        bg: colour("bg"),
        bold: flag("bold"),
        dim: flag("dim"),
        italic: flag("italic"),
        underline: flag("underline"),
        strike: flag("strike"),
        reverse: flag("reverse"),
    }
}

fn s(text: &str, look: Look) -> (String, Look) {
    (text.to_owned(), look)
}

/// The spans of line `n` (1-based) as text and style.
fn line(d: &Document, n: usize) -> Vec<(String, Look)> {
    d.blocks[n - 1]
        .spans
        .iter()
        .map(|span| (span.text.clone(), look(span)))
        .collect()
}

/// The visible text of each line: its spans' texts joined.
fn visible(d: &Document) -> Vec<String> {
    d.blocks
        .iter()
        .map(|b| b.spans.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

/// What every document `parse_ansi` makes holds to: kind `text`, the
/// `line` blocks `Document::from_text` gives, and spans that are `text`
/// leaves over stretches of their line, in order, without overlap, each
/// span's text the source it covers, with no ESC in it, and the
/// positions of its range those of the text store. A span is empty only
/// as the one span of a line that shows nothing.
fn check_structure(d: &Document) {
    let plain = Document::from_text(d.path.clone(), d.text.clone());
    assert_eq!(d.kind, DocumentKind::Text);
    assert_eq!(d.blocks.len(), plain.blocks.len(), "one block per line");
    let text = d.text.text();
    for (block, line) in d.blocks.iter().zip(&plain.blocks) {
        assert_eq!(block.kind, BlockKind::Line);
        assert_eq!(block.source, line.source, "{}", block.id);
        assert!(block.children.is_empty() && block.rows.is_empty());
        let mut at = block.source.start.offset;
        for span in &block.spans {
            let (start, end) = (span.source.start.offset, span.source.end.offset);
            assert_eq!(span.kind, SpanKind::Text, "{span:?}");
            assert!(span.children.is_empty() && span.link.is_none(), "{span:?}");
            assert!(start >= at, "spans in order, not overlapping: {span:?}");
            assert!(end <= block.source.end.offset, "{span:?} past {block:?}");
            assert!(
                start < end || block.spans.len() == 1,
                "an empty span beside others: {span:?}"
            );
            assert_eq!(span.text, text[start..end], "{span:?}");
            assert!(!span.text.contains('\x1b'), "ESC in a span: {span:?}");
            assert_eq!(span.source.start, d.text.offset_to_pos(start).unwrap());
            assert_eq!(span.source.end, d.text.offset_to_pos(end).unwrap());
            at = end;
        }
    }
}

// Criterion 1: SGR colour and bold become span styles.

#[test]
fn has_sgr_finds_an_sgr_sequence() {
    assert!(has_sgr("\x1b[31mred\x1b[0m\n"));
    assert!(has_sgr("plain, then \x1b[1mbold\x1b[m\n"));
    assert!(has_sgr("\x1b[1;4;38;5;208mmany\x1b[0m"));
    assert!(has_sgr(std::str::from_utf8(GIT_DIFF).unwrap()));
}

#[test]
fn has_sgr_is_false_without_one() {
    assert!(!has_sgr(""));
    assert!(!has_sgr("plain prose\nand more\n"));
    assert!(!has_sgr("[31m looks like one but has no escape\n"));
    assert!(!has_sgr("\x1b[2J\x1b[Hcleared, moved\n"));
    assert!(!has_sgr("\x1b]0;a title\x07 and text\n"));
    assert!(!has_sgr("cut short \x1b[31"));
}

#[test]
fn has_sgr_looks_at_the_first_4096_bytes_only() {
    let early = format!("{}\x1b[31mred\x1b[0m\n", "a".repeat(4000));
    assert!(has_sgr(&early));
    let late = format!("{}\x1b[31mred\x1b[0m\n", "a".repeat(4096));
    assert!(!has_sgr(&late));
}

#[test]
fn a_coloured_text_is_a_text_document_of_one_line_block_per_line() {
    let d = parse_ansi("out.log", TextStore::from_bytes(GIT_DIFF));
    assert_eq!(d.kind, DocumentKind::Text);
    assert_eq!(d.path, "out.log");
    assert_eq!(d.language, None);
    assert_eq!(d.blocks.len(), 15);
    check_structure(&d);
}

#[test]
fn the_escape_bytes_stay_in_the_text_and_lie_between_the_spans() {
    let bytes = b"\x1b[31mred\x1b[0m plain\n";
    let d = doc(bytes);
    assert_eq!(d.text.text().as_bytes(), bytes, "never discard text");
    let block = &d.blocks[0];
    assert_eq!(
        (block.source.start.offset, block.source.end.offset),
        (0, 21)
    );
    let ranges: Vec<(usize, usize)> = block
        .spans
        .iter()
        .map(|s| (s.source.start.offset, s.source.end.offset))
        .collect();
    assert_eq!(ranges, [(5, 8), (12, 18)]);
    assert_eq!(
        line(&d, 1),
        [s("red", Look::fg("red")), s(" plain", Look::plain())]
    );
    // Columns count characters: ESC is one.
    assert_eq!(block.spans[0].source.start.col, 6);
}

#[test]
fn the_git_diff_fixture_has_the_colours_git_wrote() {
    let d = doc(GIT_DIFF);
    check_structure(&d);
    assert_eq!(
        line(&d, 1),
        [s("diff --git a/greet.rs b/greet.rs", Look::plain().bold())]
    );
    assert_eq!(line(&d, 3), [s("--- a/greet.rs", Look::plain().bold())]);
    assert_eq!(line(&d, 5), [s("@@ -1,7 +1,7 @@", Look::fg("cyan"))]);
    assert_eq!(line(&d, 6), [s("-fn greet() {", Look::fg("red"))]);
    assert_eq!(
        line(&d, 8),
        [
            s("+", Look::fg("green")),
            s("fn greet(name: &str) {", Look::fg("green"))
        ]
    );
    assert_eq!(line(&d, 10), [s(" }", Look::plain())]);
    assert_eq!(line(&d, 13), [s("-    greet();", Look::fg("red"))]);
    assert_eq!(
        line(&d, 14),
        [
            s("+", Look::fg("green")),
            s("    greet(\"world\");", Look::fg("green"))
        ]
    );
}

#[test]
fn a_span_has_a_style_in_its_json_only_when_one_is_set() {
    let d = doc(GIT_DIFF);
    let mut styled = 0;
    for span in d.blocks.iter().flat_map(|b| &b.spans) {
        let json = serde_json::to_value(span).unwrap();
        match json.get("style") {
            Some(style) => {
                styled += 1;
                assert_ne!(look(span), Look::plain(), "an empty style: {style}");
            }
            None => assert_eq!(look(span), Look::plain()),
        }
    }
    assert!(styled >= 13, "{styled} styled spans");
    // ` }` is a context line: no style at all, not an empty one.
    let json = serde_json::to_value(&d.blocks[9].spans[0]).unwrap();
    assert!(json.get("style").is_none(), "{json}");
}

#[test]
fn man_style_bold_and_underline_become_attributes() {
    let d = doc(b"\x1b[1mNAME\x1b[0m\n       ls - list \x1b[4mdirectory\x1b[24m contents\n");
    assert_eq!(line(&d, 1), [s("NAME", Look::plain().bold())]);
    assert_eq!(
        line(&d, 2),
        [
            s("       ls - list ", Look::plain()),
            s("directory", Look::plain().underline()),
            s(" contents", Look::plain()),
        ]
    );
}

#[test]
fn each_attribute_is_set_by_its_code_and_cleared_by_its_reset() {
    let d = doc(
        b"\x1b[1ma\x1b[2mb\x1b[22mc\x1b[3md\x1b[23me\x1b[4mf\x1b[24mg\
          \x1b[7mh\x1b[27mi\x1b[9mj\x1b[29mk",
    );
    let p = Look::plain;
    assert_eq!(
        line(&d, 1),
        [
            s("a", p().bold()),
            s("b", p().bold().dim()),
            s("c", p()),
            s("d", p().italic()),
            s("e", p()),
            s("f", p().underline()),
            s("g", p()),
            s("h", p().reverse()),
            s("i", p()),
            s("j", p().strike()),
            s("k", p()),
        ]
    );
}

#[test]
fn the_sixteen_foreground_colours_have_the_themes_names() {
    let names = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    let mut text = String::new();
    for i in 0..8 {
        text.push_str(&format!("\x1b[{}mn{i}\x1b[{}mb{i}", 30 + i, 90 + i));
    }
    let d = doc(text.as_bytes());
    let mut expected = Vec::new();
    for (i, name) in names.iter().enumerate() {
        expected.push(s(&format!("n{i}"), Look::fg(name)));
        expected.push(s(&format!("b{i}"), Look::fg(&format!("bright-{name}"))));
    }
    assert_eq!(line(&d, 1), expected);
}

#[test]
fn the_sixteen_background_colours_have_the_themes_names() {
    let names = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    let mut text = String::new();
    for i in 0..8 {
        text.push_str(&format!("\x1b[{}mn{i}\x1b[{}mb{i}", 40 + i, 100 + i));
    }
    let d = doc(text.as_bytes());
    let mut expected = Vec::new();
    for (i, name) in names.iter().enumerate() {
        expected.push(s(&format!("n{i}"), Look::bg(name)));
        expected.push(s(&format!("b{i}"), Look::bg(&format!("bright-{name}"))));
    }
    assert_eq!(line(&d, 1), expected);
}

#[test]
fn default_colour_codes_clear_only_their_colour() {
    let d = doc(b"\x1b[1;31;42ma\x1b[39mb\x1b[49mc\x1b[0md");
    assert_eq!(
        line(&d, 1),
        [
            s("a", Look::fg("red").on("green").bold()),
            s("b", Look::bg("green").bold()),
            s("c", Look::plain().bold()),
            s("d", Look::plain()),
        ]
    );
}

#[test]
fn indexed_and_true_colours_are_kept_exactly() {
    let d = doc(b"\x1b[38;5;208ma\x1b[48;5;17mb\x1b[0m\x1b[38;2;255;128;0mc\x1b[48;2;0;0;0md");
    assert_eq!(
        line(&d, 1),
        [
            s("a", Look::fg("indexed:208")),
            s("b", Look::fg("indexed:208").on("indexed:17")),
            s("c", Look::fg("#ff8000")),
            s("d", Look::fg("#ff8000").on("#000000")),
        ]
    );
}

#[test]
fn codes_add_up_until_a_reset_and_an_empty_list_is_a_reset() {
    let d = doc(b"\x1b[1mbold \x1b[31mand red\x1b[mplain \x1b[4;32mgreen\x1b[0;33myellow");
    assert_eq!(
        line(&d, 1),
        [
            s("bold ", Look::plain().bold()),
            s("and red", Look::fg("red").bold()),
            s("plain ", Look::plain()),
            s("green", Look::fg("green").underline()),
            s("yellow", Look::fg("yellow")),
        ]
    );
}

#[test]
fn unknown_parameters_are_ignored() {
    // 53 (overline) and 5 (blink) are not among the codes that are
    // mapped: the codes around them still apply.
    let d = doc(b"\x1b[1;53;31ma\x1b[0m\x1b[5mb");
    assert_eq!(
        line(&d, 1),
        [s("a", Look::fg("red").bold()), s("b", Look::plain())]
    );
}

#[test]
fn the_style_in_force_carries_over_a_line_ending() {
    // As on a terminal: a colour set on one line holds on the next until
    // it is reset.
    let d = doc(b"\x1b[31mone\ntwo\x1b[0m\nthree\n");
    assert_eq!(line(&d, 1), [s("one", Look::fg("red"))]);
    assert_eq!(line(&d, 2), [s("two", Look::fg("red"))]);
    assert_eq!(line(&d, 3), [s("three", Look::plain())]);
}

#[test]
fn a_line_with_only_sequences_shows_nothing() {
    // It may hold one empty span, which tells layout that the line is
    // not plain text to be shown as its source.
    let d = doc(b"\x1b[31m\x1b[0m\nx\n");
    check_structure(&d);
    assert!(d.blocks[0].spans.iter().all(|s| s.text.is_empty()));
    assert_eq!(visible(&d), ["", "x"]);
}

// Criterion 2: every other escape sequence is skipped: no span, no text.

/// Coloured output with every kind of sequence that is not SGR in it,
/// each between two letters: CSI (erase, cursor position, a private
/// mode, one with an intermediate byte), OSC 0, 52 and 8 ended by BEL
/// or `ESC \`, DCS, APC, PM, SOS, and the two-byte escapes `ESC 7`,
/// `ESC 8` and `ESC c`.
const NON_SGR: &[u8] = b"\x1b[1mstart\x1b[0m a\x1b[2Jb\x1b[10;20Hc\x1b[?25ld\
    \x1b]0;evil title\x07e\x1b]52;c;ZXZpbA==\x1b\\f\x1b]8;;http://evil.example/\x1b\\g\
    \x1bPq#0;2;0;0;0\x1b\\h\x1b_apc payload\x1b\\i\x1b^pm payload\x1b\\j\
    \x1bXsos payload\x1b\\k\x1b7l\x1b8m\x1bcn\x1b[2 qo\n";

#[test]
fn sequences_other_than_sgr_leave_no_span_and_no_text() {
    let d = doc(NON_SGR);
    check_structure(&d);
    assert_eq!(visible(&d), ["start abcdefghijklmno"]);
    let spans = line(&d, 1);
    assert_eq!(spans[0], s("start", Look::plain().bold()));
    assert!(
        spans[1..].iter().all(|(_, look)| *look == Look::plain()),
        "{spans:?}"
    );
}

#[test]
fn a_sequence_other_than_sgr_does_not_change_the_style() {
    let d = doc(b"\x1b[31mred\x1b[2Kstill red\x1b]0;t\x07and red\x1b[0m");
    assert_eq!(
        line(&d, 1),
        [
            s("red", Look::fg("red")),
            s("still red", Look::fg("red")),
            s("and red", Look::fg("red")),
        ]
    );
}

#[test]
fn a_private_csi_ending_in_m_is_not_sgr() {
    // `CSI > 4 ; 2 m` sets xterm's modifyOtherKeys: not an underline.
    let d = doc(b"\x1b[1mx\x1b[0m\x1b[>4;2my\x1b[?1049hz");
    assert_eq!(
        line(&d, 1),
        [
            s("x", Look::plain().bold()),
            s("y", Look::plain()),
            s("z", Look::plain())
        ]
    );
}
