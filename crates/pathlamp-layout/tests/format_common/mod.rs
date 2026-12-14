//! Shared helpers of the formatted-data tests (code 6,
//! format-json-layout): documents of JSON text, options with a plan,
//! the plan's rows by block, and a generator of JSON text.

#![allow(dead_code)]

use std::ops::Range;
use std::sync::Arc;

use pathlamp_data::{Kind, Plan, Row, plan};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, Line, layout};
use pathlamp_model::{Document, Span, SpanKind};
use pathlamp_text::{TextStore, WidthOptions, grapheme_width, graphemes};
use proptest::prelude::*;

/// A text document of `text`: one `line` block per line, no spans.
pub fn text_doc(text: &str) -> Document {
    Document::from_text("t.json", TextStore::from_bytes(text.as_bytes()))
}

/// The document as a source document's `line` blocks are: each
/// non-empty line with one `token` span over it, as `pathlamp-source`
/// gives them before highlighting.
pub fn token_doc(text: &str) -> Document {
    let plain = text_doc(text);
    let mut tokens = plain.clone();
    for (i, block) in tokens.blocks.iter_mut().enumerate() {
        let line = plain.text.line_text(i + 1).unwrap();
        if !line.is_empty() {
            block
                .spans
                .push(Span::new(SpanKind::Token, block.source, line));
        }
    }
    tokens
}

/// The document of `text` as a text document (`tokens` false) or as a
/// source document (`tokens` true).
pub fn doc(text: &str, tokens: bool) -> Document {
    if tokens {
        token_doc(text)
    } else {
        text_doc(text)
    }
}

/// The plan of `text`, which must be valid.
pub fn plan_of(text: &str, kind: Kind) -> Arc<Plan> {
    Arc::new(plan(text, kind).expect("the text is valid"))
}

/// The default options with `plan` and `wrap_lines` at `wrap`.
pub fn formatted(plan: &Arc<Plan>, wrap: bool) -> LayoutOptions {
    LayoutOptions {
        wrap_lines: wrap,
        format: Some(plan.clone()),
        ..LayoutOptions::default()
    }
}

/// `text` as a JSON document laid out with its plan at `width`.
pub fn lay_json(text: &str, width: usize, wrap: bool) -> Layout {
    let p = plan_of(text, Kind::Json);
    layout(
        &text_doc(text),
        width,
        &formatted(&p, wrap),
        Glyphs::Unicode,
    )
}

/// The text of a line: its runs concatenated.
pub fn line_text(line: &Line) -> String {
    line.runs.iter().map(|r| r.text.as_str()).collect()
}

/// Every line's text.
pub fn texts(l: &Layout) -> Vec<String> {
    l.lines.iter().map(line_text).collect()
}

/// A line's runs as `(text, class)`.
pub fn runs(line: &Line) -> Vec<(String, String)> {
    line.runs
        .iter()
        .map(|r| (r.text.clone(), r.class.clone()))
        .collect()
}

/// The graphemes of a line with the display column each starts at.
pub fn cells(line: &Line) -> Vec<(usize, String)> {
    let mut col = 0;
    let mut out = Vec::new();
    for g in graphemes(&line_text(line)) {
        out.push((col, g.to_string()));
        col += grapheme_width(g, WidthOptions::default());
    }
    out
}

/// Display width of a line.
pub fn width(line: &Line) -> usize {
    cells(line)
        .last()
        .map_or(0, |(c, g)| c + grapheme_width(g, WidthOptions::default()))
}

/// The text a line shows in the cells `cols`: the graphemes that start
/// there.
pub fn shown(line: &Line, cols: Range<usize>) -> String {
    cells(line)
        .into_iter()
        .filter(|(c, _)| cols.contains(c))
        .map(|(_, g)| g)
        .collect()
}

/// The class of the run the cell `col` of `line` is in.
pub fn class_at(line: &Line, col: usize) -> Option<String> {
    let mut at = 0;
    for run in &line.runs {
        let w = pathlamp_text::width_of(&run.text, WidthOptions::default());
        if col < at + w {
            return Some(run.class.clone());
        }
        at += w;
    }
    None
}

/// The cells of a line, `0..width`, that map to no source offset.
pub fn unmapped(l: &Layout, line: usize) -> Vec<usize> {
    (0..width(&l.lines[line]))
        .filter(|&col| l.map.to_source(Cell { line, col }).is_none())
        .collect()
}

/// The plan's rows of every block of `d`, in order, with the block's
/// index.
pub fn rows_by_block(p: &Plan, d: &Document) -> Vec<(usize, Row)> {
    let text = d.text.text();
    d.blocks
        .iter()
        .enumerate()
        .flat_map(|(i, block)| {
            let range = block.source.start.offset..block.source.end.offset;
            p.rows(text, block.source.start.line, range)
                .into_iter()
                .map(move |row| (i, row))
        })
        .collect()
}

/// How many cells a row's indent takes: two per depth, at most 64
/// levels; none for a row without pieces.
pub fn indent(row: &Row) -> usize {
    if row.pieces.is_empty() {
        0
    } else {
        2 * row.depth.min(64)
    }
}

// ---------------------------------------------------------------------
// Generator: JSON text with white space between its tokens.
// ---------------------------------------------------------------------

/// The inside of a JSON string, as written in the file. With `dirty`,
/// characters the sanitiser replaces (DEL, a C1 control, a bidi
/// override) are among the pieces; they are valid inside a JSON string.
fn string_body(dirty: bool) -> BoxedStrategy<String> {
    let lit = |s: &'static str| Just(s.to_string()).boxed();
    let mut pieces = vec![
        (4, "[a-z ]{1,5}".boxed()),
        (1, lit("é")),
        (1, lit("日本")),
        (1, lit("😀")),
        (1, lit("\\n")),
        (1, lit("\\\"")),
        (1, lit("\\\\")),
        (1, lit("\\/")),
        (1, lit("\\u00e9")),
        (1, lit("\\ud83d\\ude00")),
        (1, lit("\\t")),
        (1, lit(":,[]{}")),
    ];
    if dirty {
        pieces.push((1, lit("\u{7f}")));
        pieces.push((1, lit("\u{9b}")));
        pieces.push((1, lit("\u{202e}")));
    }
    prop::collection::vec(prop::strategy::Union::new_weighted(pieces), 0..5)
        .prop_map(|v| v.concat())
        .boxed()
}

fn string_token(dirty: bool) -> BoxedStrategy<String> {
    string_body(dirty).prop_map(|s| format!("\"{s}\"")).boxed()
}

fn number_token() -> BoxedStrategy<String> {
    "-?(0|[1-9][0-9]{0,5})(\\.[0-9]{1,3})?([eE][+-]?[0-9]{1,2})?".boxed()
}

/// The tokens of one JSON value, in order.
pub fn value_tokens(dirty: bool) -> BoxedStrategy<Vec<String>> {
    let leaf = prop_oneof![
        3 => string_token(dirty).prop_map(|s| vec![s]),
        2 => number_token().prop_map(|s| vec![s]),
        1 => Just(vec!["true".to_string()]),
        1 => Just(vec!["false".to_string()]),
        1 => Just(vec!["null".to_string()]),
    ];
    leaf.prop_recursive(5, 40, 4, move |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(|items| {
                let mut out = vec!["[".to_string()];
                for (i, item) in items.into_iter().enumerate() {
                    if i > 0 {
                        out.push(",".to_string());
                    }
                    out.extend(item);
                }
                out.push("]".to_string());
                out
            }),
            prop::collection::vec((string_token(dirty), inner), 0..4).prop_map(|members| {
                let mut out = vec!["{".to_string()];
                for (i, (key, value)) in members.into_iter().enumerate() {
                    if i > 0 {
                        out.push(",".to_string());
                    }
                    out.push(key);
                    out.push(":".to_string());
                    out.extend(value);
                }
                out.push("}".to_string());
                out
            }),
        ]
    })
    .boxed()
}

/// `tokens` joined with white space between them and around them, as
/// `ws` gives it: nothing, spaces, tabs, line endings.
fn joined(tokens: Vec<String>, minified: bool) -> BoxedStrategy<String> {
    let ws = if minified {
        Just(String::new()).boxed()
    } else {
        prop_oneof![
            6 => Just(String::new()),
            2 => Just(" ".to_string()),
            2 => Just("\n".to_string()),
            1 => Just("\n    ".to_string()),
            1 => Just("\t".to_string()),
            1 => Just("\r\n".to_string()),
            1 => Just("\n\n".to_string()),
        ]
        .boxed()
    };
    let n = tokens.len() + 1;
    prop::collection::vec(ws, n)
        .prop_map(move |ws| {
            let mut out = String::new();
            for (w, t) in ws.iter().zip(tokens.iter()) {
                out.push_str(w);
                out.push_str(t);
            }
            out.push_str(&ws[n - 1]);
            out
        })
        .boxed()
}

/// A JSON text: one value, its tokens on one line (`minified`) or with
/// white space and line endings between them.
pub fn json_text(dirty: bool) -> BoxedStrategy<String> {
    (value_tokens(dirty), any::<bool>())
        .prop_flat_map(|(tokens, minified)| joined(tokens, minified))
        .boxed()
}

/// A JSON Lines text: each line one compact value or a line that is not
/// one value; every line ends with `\n`.
pub fn json_lines_text() -> BoxedStrategy<String> {
    let line = prop_oneof![
        4 => value_tokens(false).prop_map(|t| t.concat()),
        1 => Just("not json".to_string()),
        1 => Just("{\"open\": [1, 2".to_string()),
        1 => Just("\tx\u{1b}[31m}".to_string()),
    ];
    prop::collection::vec(line, 1..6)
        .prop_map(|lines| lines.iter().map(|l| format!("{l}\n")).collect())
        .boxed()
}
