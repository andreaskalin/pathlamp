//! The source of every cell, known from how the markdown was built: a
//! paragraph is put together piece by piece (text with accents, escapes,
//! entities, code spans, links, images with entities, escapes and links
//! in their alt text, joining marks), and each shown character is noted
//! with the bytes it was written as. Unlike the round-trip law, which
//! accepts any place that is unique and in order, and the oracle of
//! `map_compact.rs`, which aligns as the layout does, this knows the
//! right answer.
//!
//! A grapheme comes from the start of its first character's source to the
//! end of its last one's; both graphemes of an entity of two come from
//! the whole entity. Its cells map to the start, and every offset of its
//! characters' sources maps to it.

mod common;

use common::{cells, doc};
use pathlamp_layout::{Cell, Glyphs, LayoutOptions, layout};
use pathlamp_text::graphemes;
use proptest::prelude::*;
use std::ops::Range;

// ---------------------------------------------------------------------
// The document as it is written.
// ---------------------------------------------------------------------

/// What is shown from one stretch of source: a character written as
/// itself, an escape or an entity.
#[derive(Debug, Clone, Copy)]
struct Token {
    /// As written in the markdown.
    written: &'static str,
    /// As shown.
    shown: &'static str,
    /// How many bytes of `written` come before the source of what is
    /// shown: the backslash of an escape.
    skip: usize,
}

const fn plain(c: &'static str) -> Token {
    Token {
        written: c,
        shown: c,
        skip: 0,
    }
}

const fn escape(written: &'static str, shown: &'static str) -> Token {
    Token {
        written,
        shown,
        skip: 1,
    }
}

const fn entity(written: &'static str, shown: &'static str) -> Token {
    Token {
        written,
        shown,
        skip: 0,
    }
}

/// A character with what joins it: a prepended mark before it, marks
/// after it.
#[derive(Debug, Clone)]
struct Item {
    prepended: bool,
    base: Token,
    mark: Option<Token>,
}

fn base() -> impl Strategy<Value = Token> {
    let letter = prop::sample::select(vec!["a", "b", "c", "f", "j", "p", "m", "y"]).prop_map(plain);
    let accented =
        prop::sample::select(vec!["é", "e\u{301}", "a\u{301}", "o\u{308}", "日"]).prop_map(plain);
    let escaped = prop::sample::select(vec![
        escape("\\*", "*"),
        escape("\\_", "_"),
        escape("\\#", "#"),
        escape("\\\\", "\\"),
        escape("\\&", "&"),
        escape("\\[", "["),
        escape("\\]", "]"),
        escape("\\<", "<"),
        escape("\\`", "`"),
        escape("\\!", "!"),
        escape("\\(", "("),
        escape("\\)", ")"),
    ]);
    let entities = prop::sample::select(vec![
        entity("&copy;", "©"),
        entity("&amp;", "&"),
        entity("&lt;", "<"),
        entity("&#65;", "A"),
        entity("&#x62;", "b"),
        entity("&eacute;", "é"),
        entity("&nGt;", "\u{226b}\u{20d2}"),
        entity("&NotEqualTilde;", "\u{2242}\u{338}"),
        entity("&fjlig;", "fj"),
        entity("&ThickSpace;", "\u{205f}\u{200a}"),
    ]);
    prop_oneof![
        5 => letter,
        2 => accented,
        2 => escaped,
        3 => entities,
    ]
}

fn item() -> impl Strategy<Value = Item> {
    let mark = prop::sample::select(vec![
        plain("\u{301}"),
        plain("\u{9cb}"),
        entity("&#769;", "\u{301}"),
        entity("&#x9cb;", "\u{9cb}"),
    ]);
    (
        prop::bool::weighted(0.08),
        base(),
        prop::option::weighted(0.1, mark),
    )
        .prop_map(|(prepended, base, mark)| Item {
            prepended,
            base,
            mark,
        })
}

fn items(most: usize) -> impl Strategy<Value = Vec<Item>> {
    prop::collection::vec(item(), 1..=most)
}

/// A link's or image's destination: letters that the text after it can
/// hold too.
fn target() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop::sample::select(vec!["a", "b", "u", "p", "m", "e\u{301}", "ea\u{301}"]),
        1..5,
    )
    .prop_map(|v| v.concat())
}

#[derive(Debug, Clone)]
enum Alt {
    Text(Vec<Item>),
    Link(Vec<Item>, String),
}

/// A line of a code span after its first: how the line before it ends,
/// whether a NUL is before that, and whether a mark joins the space the
/// line ending is shown as.
#[derive(Debug, Clone)]
struct CodeLine {
    nul: bool,
    ending: &'static str,
    mark: bool,
    text: Vec<&'static str>,
}

/// A code span: the space or line ending stripped from each end (`None`
/// when nothing is), what is shown before its first letter (a space or a
/// line ending), and its lines.
#[derive(Debug, Clone)]
struct Code {
    padding: Option<&'static str>,
    lead: Option<&'static str>,
    first: Vec<&'static str>,
    lines: Vec<CodeLine>,
}

fn code_text() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(
        prop::sample::select(vec!["a", "b", "c", "é", "e\u{301}", "\\", "&", "*"]),
        0..4,
    )
}

fn code() -> impl Strategy<Value = Code> {
    let line = (
        prop::bool::weighted(0.15),
        prop::sample::select(vec!["\n", "\r\n", "\r"]),
        prop::bool::weighted(0.15),
        code_text(),
    )
        .prop_map(|(nul, ending, mark, text)| CodeLine {
            nul,
            ending,
            mark,
            text,
        });
    (
        prop::option::of(prop::sample::select(vec![" ", "\n"])),
        prop::option::weighted(0.4, prop::sample::select(vec![" ", "\n", "\r"])),
        code_text(),
        prop::collection::vec(line, 0..3),
    )
        .prop_map(|(padding, lead, first, lines)| Code {
            padding,
            // A line ending that opens the second line's indent would be
            // stripped by the parser before the code span sees it.
            lead: lead.filter(|_| padding != Some("\n")),
            first,
            lines,
        })
}

#[derive(Debug, Clone)]
enum Piece {
    Text(Vec<Item>),
    Code(Code),
    Link(Vec<Item>, String),
    Image(Vec<Alt>, String),
}

fn piece() -> impl Strategy<Value = Piece> {
    let alt = prop_oneof![
        3 => items(3).prop_map(Alt::Text),
        1 => (items(2), target()).prop_map(|(i, t)| Alt::Link(i, t)),
    ];
    prop_oneof![
        4 => items(5).prop_map(Piece::Text),
        2 => code().prop_map(Piece::Code),
        1 => (items(3), target()).prop_map(|(i, t)| Piece::Link(i, t)),
        2 => (prop::collection::vec(alt, 1..4), target()).prop_map(|(a, t)| Piece::Image(a, t)),
    ]
}

/// The pieces of a paragraph, each with what parts it from the one
/// before: a space or a letter.
fn pieces() -> impl Strategy<Value = Vec<(&'static str, Piece)>> {
    prop::collection::vec((prop::sample::select(vec![" ", "k"]), piece()), 1..6)
}

// ---------------------------------------------------------------------
// Writing it, and noting what is shown.
// ---------------------------------------------------------------------

/// The markdown so far and, for each stretch of it that is shown apart
/// (a span), its shown characters with their sources.
#[derive(Debug, Default)]
struct Written {
    md: String,
    spans: Vec<Vec<(char, Range<usize>)>>,
}

impl Written {
    fn span(&mut self) {
        self.spans.push(Vec::new());
    }

    fn markup(&mut self, s: &str) {
        self.md.push_str(s);
    }

    /// Note `shown`, which is added round an image and is no source.
    fn added(&mut self, shown: &str) {
        self.span();
        let span = self.spans.last_mut().expect("a span");
        span.extend(shown.chars().map(|c| (c, 0..0)));
    }

    /// Write `written`, shown as `shown` from all of it but its first
    /// `skip` bytes.
    fn shown(&mut self, written: &str, shown: &str, skip: usize) {
        let start = self.md.len() + skip;
        self.md.push_str(written);
        let source = start..self.md.len();
        let span = self.spans.last_mut().expect("a span");
        span.extend(shown.chars().map(|c| (c, source.clone())));
    }

    fn token(&mut self, t: Token) {
        self.shown(t.written, t.shown, t.skip);
    }

    fn text(&mut self, items: &[Item]) {
        for item in items {
            if item.prepended {
                self.token(plain("\u{600}"));
            }
            self.token(item.base);
            if let Some(mark) = item.mark {
                self.token(mark);
            }
        }
    }

    fn code(&mut self, code: &Code) {
        self.span();
        self.markup("`");
        if let Some(padding) = code.padding {
            self.markup(padding);
        }
        if let Some(lead) = code.lead {
            self.shown(lead, " ", 0);
        }
        // Letters at both ends of the content: nothing more is stripped.
        self.shown("x", "x", 0);
        for c in &code.first {
            self.shown(c, c, 0);
        }
        for line in &code.lines {
            if line.nul {
                self.shown("\0", "\0", 0);
            }
            self.shown(line.ending, " ", 0);
            if line.mark {
                self.shown("\u{9cb}", "\u{9cb}", 0);
            }
            self.shown("x", "x", 0);
            for c in &line.text {
                self.shown(c, c, 0);
            }
        }
        self.shown("z", "z", 0);
        if let Some(padding) = code.padding {
            self.markup(padding);
        }
        self.markup("`");
    }

    fn piece(&mut self, piece: &Piece) {
        match piece {
            Piece::Text(items) => self.text(items),
            Piece::Code(code) => self.code(code),
            Piece::Link(items, target) => {
                self.span();
                self.markup("[");
                self.text(items);
                self.markup(&format!("]({target})"));
            }
            Piece::Image(alt, target) => {
                self.added("[image: ");
                self.span();
                self.markup("![");
                for part in alt {
                    match part {
                        Alt::Text(items) => self.text(items),
                        Alt::Link(items, target) => {
                            self.markup("[");
                            self.text(items);
                            self.markup(&format!("]({target})"));
                        }
                    }
                }
                self.markup(&format!("]({target})"));
                self.added("]");
            }
        }
    }
}

fn write(pieces: &[(&'static str, Piece)]) -> Written {
    let mut w = Written::default();
    w.span();
    w.shown("q", "q", 0);
    let mut in_text = true;
    for (parting, piece) in pieces {
        if !in_text {
            w.span();
        }
        w.shown(parting, parting, 0);
        in_text = matches!(piece, Piece::Text(_));
        w.piece(piece);
    }
    if !in_text {
        w.span();
    }
    w.shown("q", "q", 0);
    w
}

/// A grapheme as it should be shown and mapped: from the start of its
/// first character's source; `characters` are the sources of them all.
#[derive(Debug)]
struct Grapheme {
    text: String,
    characters: Vec<Range<usize>>,
}

fn expected(w: &Written) -> Vec<Grapheme> {
    let mut out = Vec::new();
    for span in &w.spans {
        let text: String = span.iter().map(|&(c, _)| c).collect();
        let mut chars = span.iter();
        for g in graphemes(&text) {
            let characters: Vec<Range<usize>> = g
                .chars()
                .map(|_| chars.next().expect("a character").1.clone())
                .collect();
            // A NUL is shown as `^@`, two cells of its one byte.
            let shown = if g == "\0" { vec!["^", "@"] } else { vec![g] };
            out.extend(shown.into_iter().map(|text| Grapheme {
                text: text.to_string(),
                characters: characters.clone(),
            }));
        }
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn every_cell_maps_to_the_source_of_what_it_shows(pieces in pieces()) {
        let w = write(&pieces);
        let md = w.md.as_str();
        let want = expected(&w);
        let l = layout(&doc(md), 10_000, &LayoutOptions::default(), Glyphs::Unicode);

        // First that the generator knows what is shown.
        prop_assert_eq!(l.lines.len(), 1, "generator: {:?} is one line", md);
        let line = cells(&l.lines[0]);
        let got: Vec<&str> = line.iter().map(|(_, g)| g.as_str()).collect();
        let shown: Vec<&str> = want.iter().map(|g| g.text.as_str()).collect();
        prop_assert_eq!(got, shown, "generator: {:?} shown", md);

        let end = l.map.units(0).map(|u| u.col + u.width).max().unwrap_or(0);
        for (i, (&(col, _), g)) in line.iter().zip(&want).enumerate() {
            let next = line.get(i + 1).map_or(end, |&(c, _)| c);
            for col in col..next {
                prop_assert_eq!(
                    l.map.to_source(Cell { line: 0, col }),
                    Some(&g.characters[0]).filter(|r| !r.is_empty()).map(|r| r.start),
                    "{:?}: column {} of {:?}",
                    md,
                    col,
                    &g.text
                );
            }
        }

        for (i, g) in want.iter().enumerate() {
            if line.get(i + 1).map_or(end, |&(c, _)| c) == line[i].0 {
                continue;
            }
            for source in &g.characters {
                for offset in source.clone().filter(|&o| md.is_char_boundary(o)) {
                    // The graphemes that hold this stretch of source: one,
                    // or both of an entity of two.
                    let holders: Vec<usize> = (0..want.len())
                        .filter(|&j| want[j].characters.contains(source))
                        .map(|j| line[j].0)
                        .collect();
                    let cell = l.map.to_cell(offset).map(|c| c.col);
                    prop_assert!(
                        cell.is_some_and(|c| holders.contains(&c)),
                        "{:?}: offset {} of {:?} maps to column {:?}",
                        md,
                        offset,
                        &g.text,
                        cell
                    );
                }
            }
        }
    }
}
