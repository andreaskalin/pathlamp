//! Token classes on formulas that are shown as they are written (markdown 6,
//! tex-colours-in-render): the TeX of a formula has the classes of its
//! tokens, over `math.block` and `math.inline`, which its marks keep, as the
//! code of a code block has them over `code.block`.

mod common;
#[path = "../../../test-support/formulas.rs"]
mod written;

use common::{doc, lay, texts};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, TokenSpan, apply_tokens, layout};
use pathlamp_text::{WidthOptions, grapheme_width, graphemes};
use proptest::prelude::*;
use written::documents;

const COMMAND: &str = "token.function";
const NUMBER: &str = "token.number";
const OPERATOR: &str = "token.operator";
const INLINE: &str = "math.inline";
const BLOCK: &str = "math.block";

/// Tokens on pieces of `md`, each the first there is after the one before.
fn tokens(md: &str, pieces: &[(&str, &str)]) -> Vec<TokenSpan> {
    let mut from = 0;
    let token = |(text, class): &(&str, &str)| {
        let found = md[from..].find(text);
        let start = from + found.unwrap_or_else(|| panic!("no {text:?} in {md:?}"));
        from = start + text.len();
        TokenSpan {
            range: start..from,
            class: (*class).to_owned(),
        }
    };
    pieces.iter().map(token).collect()
}

fn laid_out(md: &str, width: usize) -> Layout {
    layout(&doc(md), width, &LayoutOptions::default(), Glyphs::Unicode)
}

/// The runs of each line of `md` at `width` with tokens on `pieces`; the text
/// and the places are those without them.
#[track_caller]
fn painted_at(md: &str, width: usize, pieces: &[(&str, &str)]) -> Vec<Vec<(String, String)>> {
    let plain = laid_out(md, width);
    let mut layout = plain.clone();
    apply_tokens(&mut layout, &tokens(md, pieces), WidthOptions::default());
    assert_eq!(texts(&layout), texts(&plain));
    assert_eq!(layout.map, plain.map);
    let lines = layout.lines.into_iter();
    let runs = lines.map(|line| line.runs.into_iter().map(|r| (r.text, r.class)).collect());
    runs.collect()
}

fn painted(md: &str, pieces: &[(&str, &str)]) -> Vec<Vec<(String, String)>> {
    painted_at(md, 80, pieces)
}

/// Those runs of `line` that are of a formula: its own class or a token's.
fn of_formula(line: &[(String, String)]) -> Vec<(&str, &str)> {
    let runs = line.iter().map(|(text, class)| (&**text, &**class));
    runs.filter(|(_, class)| class.contains("math.") || class.starts_with("token."))
        .collect()
}

#[track_caller]
fn line_with<'a>(lines: &'a [Vec<(String, String)>], text: &str) -> &'a [(String, String)] {
    let shown = |line: &&Vec<(String, String)>| {
        let line: String = line.iter().map(|(text, _)| &**text).collect();
        line.contains(text)
    };
    let found = lines.iter().find(shown);
    found.unwrap_or_else(|| panic!("no line with {text:?} in {lines:?}"))
}

#[test]
fn the_tex_of_a_formula_in_a_paragraph_has_its_tokens_and_its_marks_have_not() {
    let md = "a $\\pi + 2$ b $`3 x`$ c\n";
    let tokens = [
        ("\\pi", COMMAND),
        ("+", OPERATOR),
        ("2", NUMBER),
        ("3", NUMBER),
    ];
    let lines = painted(md, &tokens);
    let runs: Vec<_> = lines[0].iter().map(|(t, c)| (&**t, &**c)).collect();
    assert_eq!(
        runs,
        [
            ("a ", "text"),
            ("$", INLINE),
            ("\\pi", COMMAND),
            (" ", INLINE),
            ("+", OPERATOR),
            (" ", INLINE),
            ("2", NUMBER),
            ("$", INLINE),
            (" b ", "text"),
            ("$`", INLINE),
            ("3", NUMBER),
            (" x`$", INLINE),
            (" c", "text"),
        ]
    );
}

/// As in the viewer, a token has its own class whatever the heading's is.
#[test]
fn in_a_heading_a_token_has_its_plain_class_and_the_rest_the_heading_s() {
    let lines = painted("## On $x^2$ now\n", &[("^", OPERATOR), ("2", NUMBER)]);
    assert_eq!(
        of_formula(&lines[0]),
        [
            ("$x", "heading.2.math.inline"),
            ("^", OPERATOR),
            ("2", NUMBER),
            ("$", "heading.2.math.inline"),
        ]
    );
}

#[test]
fn in_a_link_the_tokens_are_of_the_link() {
    let md = "see [that $\\pi$ too](u) now\n";
    let mut layout = lay(&doc(md));
    apply_tokens(
        &mut layout,
        &tokens(md, &[("\\pi", COMMAND)]),
        WidthOptions::default(),
    );
    let runs = layout.lines[0].runs.iter();
    let runs: Vec<_> = runs
        .map(|r| (&*r.text, &*r.class, r.link.as_deref()))
        .filter(|(_, class, _)| *class != "text")
        .collect();
    let link = Some("l1");
    assert_eq!(
        runs,
        [
            ("that ", "link", link),
            ("$", INLINE, link),
            ("\\pi", COMMAND, link),
            ("$", INLINE, link),
            (" too", "link", link),
        ]
    );
}

#[test]
fn in_a_list_the_tex_has_its_tokens() {
    let md = "- so $1 a$\n  1. and $b 2$\n";
    let lines = painted(md, &[("1", NUMBER), ("2", NUMBER)]);
    assert_eq!(
        of_formula(line_with(&lines, "so")),
        [("$", INLINE), ("1", NUMBER), (" a$", INLINE)]
    );
    assert_eq!(
        of_formula(line_with(&lines, "and")),
        [("$b ", INLINE), ("2", NUMBER), ("$", INLINE)]
    );
}

/// The token on an escaped bar is on the bar and its backslash, and the cell
/// shows the bar.
#[test]
fn in_a_table_cell_the_tex_has_its_tokens_an_escaped_bar_too() {
    let md = "| $f^2$ | g |\n|---|---|\n| $P(A\\|B) = 5$ | $6 |\n";
    let tokens = [
        ("2", NUMBER),
        ("\\|", OPERATOR),
        ("=", OPERATOR),
        ("5", NUMBER),
    ];
    let lines = painted(md, &tokens);
    let header = of_formula(line_with(&lines, "$f^2$"));
    assert!(header.contains(&("2", NUMBER)), "{header:?}");
    assert!(header[0].0.contains("$f^"), "{header:?}");
    assert_eq!(
        of_formula(line_with(&lines, "$P(A|B) = 5$")),
        [
            ("$P(A", INLINE),
            ("|", OPERATOR),
            ("B) ", INLINE),
            ("=", OPERATOR),
            (" ", INLINE),
            ("5", NUMBER),
            ("$", INLINE),
        ]
    );
}

/// What the quote has before the second line is no part of the TeX, and is
/// not shown within it.
#[test]
fn a_formula_over_two_lines_of_a_quote_has_the_tokens_of_both() {
    let md = "> a $x + 1\n> = 2$ b\n";
    let tokens = [
        ("+", OPERATOR),
        ("1", NUMBER),
        ("=", OPERATOR),
        ("2", NUMBER),
    ];
    let lines = painted(md, &tokens);
    let runs: Vec<_> = lines.iter().flat_map(|line| of_formula(line)).collect();
    let visible: Vec<_> = runs
        .into_iter()
        .filter(|(t, _)| !t.trim().is_empty())
        .collect();
    assert_eq!(
        visible,
        [
            ("$x ", INLINE),
            ("+", OPERATOR),
            ("1", NUMBER),
            ("=", OPERATOR),
            ("2", NUMBER),
            ("$", INLINE),
        ]
    );
}

#[test]
fn a_formula_of_its_own_has_its_tokens() {
    let md = "$$\n\\pi + 1\n$$\n";
    let lines = painted(md, &[("\\pi", COMMAND), ("1", NUMBER)]);
    let runs: Vec<_> = lines.iter().flat_map(|line| of_formula(line)).collect();
    let classes_of = |of: &str| -> Vec<&str> {
        let runs = runs.iter().filter(|(text, _)| text.contains(of));
        runs.map(|(_, class)| *class).collect()
    };
    assert_eq!(classes_of("\\pi"), [COMMAND], "{runs:?}");
    assert_eq!(classes_of("1"), [NUMBER], "{runs:?}");
    assert_eq!(classes_of("+"), [BLOCK], "{runs:?}");
    assert_eq!(classes_of("$$"), [BLOCK, BLOCK], "{runs:?}");
}

#[test]
fn a_math_fence_has_its_tokens_and_its_frame_has_not() {
    let md = "```math\n\\pi + 1\n```\n";
    let before = laid_out(md, 30);
    let lines = painted_at(md, 30, &[("\\pi", COMMAND), ("1", NUMBER)]);
    let line = line_with(&lines, "\\pi");
    let at = line.iter().position(|(_, class)| class == COMMAND);
    let at = at.unwrap_or_else(|| panic!("{line:?}"));
    let runs: Vec<_> = line[at..at + 4]
        .iter()
        .map(|(text, class)| (text.trim_end(), &**class))
        .collect();
    assert_eq!(
        runs,
        [("\\pi", COMMAND), (" +", BLOCK), ("1", NUMBER), ("", BLOCK)]
    );
    for (n, line) in lines.iter().enumerate() {
        let frame = |class: &str| class.starts_with("code.");
        let of: Vec<_> = line.iter().filter(|(_, class)| frame(class)).collect();
        let runs = before.lines[n].runs.iter();
        let was: Vec<_> = runs
            .filter(|run| frame(&run.class))
            .map(|run| (run.text.clone(), run.class.clone()))
            .collect();
        assert_eq!(of, was.iter().collect::<Vec<_>>());
    }
}

/// A token is on each row that shows a part of it.
#[test]
fn a_wrapped_formula_has_its_tokens_on_every_row() {
    let md = "of $\\alpha + \\beta + 10 + 20 = \\gamma$ it is\n";
    let pieces = [
        ("\\alpha", COMMAND),
        ("\\beta", COMMAND),
        ("10", NUMBER),
        ("20", NUMBER),
        ("\\gamma", COMMAND),
    ];
    for width in [4, 7, 12, 20] {
        let lines = painted_at(md, width, &pieces);
        assert!(lines.len() > 2, "{width}: {lines:?}");
        for class in [COMMAND, NUMBER] {
            let runs = lines.iter().flatten().filter(|(_, of)| of == class);
            let shown: String = runs.map(|(text, _)| &**text).collect();
            let of = pieces.iter().filter(|(_, of)| *of == class);
            let expected: String = of.map(|(text, _)| *text).collect();
            assert_eq!(shown, expected, "{class} at {width}: {lines:?}");
        }
    }
}

#[test]
fn wide_and_combining_characters_keep_tokens_on_their_own_text() {
    let md = "漢字 $漢 + \u{1f600}^2 e\u{301}3$ 漢\n";
    let pieces = [
        ("+", OPERATOR),
        ("^", OPERATOR),
        ("2", NUMBER),
        ("e\u{301}", COMMAND),
        ("3", NUMBER),
    ];
    let lines = painted(md, &pieces);
    assert_eq!(
        of_formula(&lines[0]),
        [
            ("$漢 ", INLINE),
            ("+", OPERATOR),
            (" \u{1f600}", INLINE),
            ("^", OPERATOR),
            ("2", NUMBER),
            (" ", INLINE),
            ("e\u{301}", COMMAND),
            ("3", NUMBER),
            ("$", INLINE),
        ]
    );
}

/// Code and formulas have their tokens beside each other, each over its own
/// class.
#[test]
fn code_and_formulas_have_their_tokens_in_one_document() {
    let md = "a $x 1$\n\n```rust\nfn f\n```\n";
    let lines = painted(md, &[("1", NUMBER), ("fn", "token.keyword")]);
    assert_eq!(
        of_formula(&lines[0]),
        [("$x ", INLINE), ("1", NUMBER), ("$", INLINE)]
    );
    let code = line_with(&lines, "fn f");
    let at = code.iter().position(|(text, _)| text == "fn").unwrap();
    assert_eq!(code[at].1, "token.keyword");
    assert!(code[at + 1].0.starts_with(" f"), "{code:?}");
    assert_eq!(code[at + 1].1, "code.block");
}

/// Whether text of `class` takes the classes of tokens.
fn takes_tokens(class: &str) -> bool {
    class == "code.block" || class == BLOCK || class == INLINE || class.ends_with(".math.inline")
}

/// Each character of `layout`, line by line, with its class and link.
fn characters(layout: &Layout) -> Vec<Vec<(char, String, Option<String>)>> {
    let lines = layout.lines.iter().map(|line| {
        let of = line.runs.iter().flat_map(|run| {
            let with = |c| (c, run.class.clone(), run.link.clone());
            run.text.chars().map(with)
        });
        of.collect()
    });
    lines.collect()
}

/// What [`characters`] should be with `tokens`, which are in order and apart:
/// a character of code or a formula has the class of the token that is where
/// its cell is written, and one without a cell that of the one before it in
/// its run. All else is as it was.
fn expected(plain: &Layout, tokens: &[TokenSpan]) -> Vec<Vec<(char, String, Option<String>)>> {
    let mut lines = Vec::new();
    for (n, line) in plain.lines.iter().enumerate() {
        let mut col = 0;
        let mut out = Vec::new();
        for run in &line.runs {
            let mut class = run.class.clone();
            for text in graphemes(&run.text) {
                let width = grapheme_width(text, WidthOptions::default());
                if width > 0 && takes_tokens(&run.class) {
                    let at = plain.map.to_source(Cell { line: n, col });
                    let token = tokens
                        .iter()
                        .find(|t| at.is_some_and(|at| t.range.contains(&at)));
                    class = token.map_or(&run.class, |t| &t.class).clone();
                }
                out.extend(text.chars().map(|c| (c, class.clone(), run.link.clone())));
                col += width;
            }
        }
        lines.push(out);
    }
    lines
}

/// A row may begin with a character that has no cell of its own.
#[test]
fn a_character_without_a_cell_at_the_start_of_a_run_keeps_the_formula_s_class() {
    let md = "## a $x 1$\n";
    let mut plain = lay(&doc(md));
    let line = &mut plain.lines[0];
    let run = line
        .runs
        .own_mut()
        .iter_mut()
        .find(|r| r.text.starts_with('$'));
    run.unwrap().text.insert(0, '\u{200b}');
    let tokens = tokens(md, &[("1", NUMBER)]);
    let mut layout = plain.clone();
    apply_tokens(&mut layout, &tokens, WidthOptions::default());
    assert_eq!(characters(&layout), expected(&plain, &tokens));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// In any document with formulas, at any width, each cell has the class
    /// that the viewer gives it, and nothing but classes is changed.
    #[test]
    fn every_cell_of_a_formula_has_the_class_of_the_token_there(
        written in documents(),
        width in 1usize..90,
        lengths in prop::collection::vec((0usize..6, 1usize..5), 1..80),
    ) {
        let md = &written.md;
        let mut tokens = Vec::new();
        let mut at = 0;
        for (n, (gap, len)) in lengths.iter().cycle().enumerate() {
            let start = md.ceil_char_boundary(at + gap);
            at = md.ceil_char_boundary(start + len);
            if start >= md.len() {
                break;
            }
            let class = [COMMAND, NUMBER, OPERATOR][n % 3].to_owned();
            tokens.push(TokenSpan { range: start..at, class });
        }
        let plain = laid_out(md, width);
        let mut layout = plain.clone();
        apply_tokens(&mut layout, &tokens, WidthOptions::default());
        prop_assert_eq!(characters(&layout), expected(&plain, &tokens));
        prop_assert_eq!(&layout.map, &plain.map);
        prop_assert!(layout.lines.iter().flat_map(|l| &l.runs).all(|r| !r.text.is_empty()));
    }
}
