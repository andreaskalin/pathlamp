//! Property tests: runs concatenate to the plain text (soft breaks
//! joined as spaces, or kept as line endings), the position map
//! round-trips, every cell maps into its block, layout is deterministic
//! and incremental layout agrees with a full layout.

mod common;

use common::{block, cells, doc, text, width};
use pathlamp_layout::{
    BlockId, Cell, Glyphs, Layout, LayoutOptions, layout, layout_blocks, spacing,
};
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::{expand_tabs, sanitise};
use proptest::prelude::*;

fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

/// Paragraph-ish markdown in the style of the markdown crate's
/// generators, where text often differs from its source: delimiters,
/// escapes, entities, code spans, breaks, inline HTML, wide and
/// multibyte text, tabs and control characters.
fn paragraphish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => "[a-z]{1,4}".boxed(),
        3 => lit(" "),
        2 => lit("*"),
        2 => lit("_"),
        2 => lit("**"),
        1 => lit("__"),
        2 => lit("~~"),
        2 => lit("`"),
        1 => lit("``"),
        1 => lit("` "),
        2 => lit("\\"),
        1 => lit("\\*"),
        1 => lit("&amp;"),
        1 => lit("&copy;"),
        1 => lit("<b>"),
        1 => lit("</b>"),
        1 => lit("  "),
        3 => lit("\n"),
        1 => lit("\r\n"),
        1 => lit("  \n"),
        1 => lit("\\\n"),
        1 => lit("\n\n"),
        1 => lit("é"),
        1 => lit("e\u{301}"),
        1 => lit("日本"),
        1 => lit("😀"),
        1 => lit("👨\u{200d}👩\u{200d}👧"),
        1 => lit("\t"),
        1 => lit("\x1b"),
        1 => lit("\x7f"),
        1 => lit("\u{202e}"),
    ];
    prop::collection::vec(piece, 0..30).prop_map(|v| v.concat())
}

/// Everything, links, block markup and arbitrary strings included, for
/// validity only.
fn nasty() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => paragraphish().boxed(),
        1 => lit("> "),
        1 => lit("- "),
        1 => lit("1. "),
        1 => lit("# "),
        1 => lit("```\n"),
        1 => lit("    "),
        1 => lit("| a | b |\n|---|---|\n"),
        1 => lit("["),
        1 => lit("](x)"),
        1 => lit("![a](b)"),
        1 => lit("<http://a.b>"),
        1 => lit("www.x.com"),
        1 => lit("[^1]\n\n[^1]: n\n"),
        1 => lit("<div>\n"),
        1 => lit("\0"),
        1 => any::<String>().boxed(),
    ];
    prop::collection::vec(piece, 0..12).prop_map(|v| v.concat())
}

/// Text a container adds to the start of a line: list markers and
/// indentation.
fn is_prefix(class: &str) -> bool {
    class == "prefix"
        || class.ends_with(".prefix")
        || class.starts_with("list.")
        || class == "quote.bar"
        || (class.starts_with("alert.") && !class.ends_with(".title"))
}

/// The text of a line without its leading prefix.
fn body(line: &pathlamp_layout::Line) -> String {
    line.runs
        .iter()
        .skip_while(|r| is_prefix(&r.class))
        .map(|r| r.text.as_str())
        .collect()
}

/// The display width of a line's leading prefix.
fn prefix_width(line: &pathlamp_layout::Line) -> usize {
    line.runs
        .iter()
        .take_while(|r| is_prefix(&r.class))
        .map(|r| pathlamp_text::width_of(&r.text, Default::default()))
        .sum()
}

/// A nested list of paragraphish items: ordered, unordered and task,
/// tight and loose, with code blocks and second paragraphs.
fn listish() -> impl Strategy<Value = String> {
    let item = prop_oneof![
        4 => "[a-z]{1,6}( [a-z]{1,6}){0,5}".boxed(),
        1 => lit("[ ] task"),
        1 => lit("[x] task done"),
        1 => lit("x\n\n  second paragraph here"),
        1 => lit("x\n\n  ```\n  code\n  ```"),
        1 => lit("x\n\n  ```rust\n  a rather long line of code\n\tx\n  ```"),
        1 => lit("x\n\n      indented code\n      more"),
        1 => lit("日本語 日本語 日本語"),
        1 => lit(""),
    ];
    let marker = prop_oneof![
        Just("- ".to_string()),
        Just("* ".to_string()),
        Just("1. ".to_string()),
        Just("9. ".to_string()),
        Just("10) ".to_string()),
    ];
    let line = (0usize..4, marker, item, prop::bool::ANY).prop_map(|(depth, m, t, blank)| {
        let pad = "   ".repeat(depth);
        let sep = if blank { "\n" } else { "" };
        format!("{pad}{m}{t}\n{sep}")
    });
    prop::collection::vec(line, 1..8).prop_map(|v| v.concat())
}

/// A code span over up to five lines in quotes and lists, with quote
/// markers shown in it and blanks at the ends of its lines.
fn spanish() -> impl Strategy<Value = String> {
    let pick = |all: &[&'static str]| prop::sample::select(all.to_vec());
    let open = pick(&["`", "x`", "> `", "> x`", "> > x`", "- `", "- > x`"]);
    let line = (
        pick(&["", ">", "> ", "> > "]),
        pick(&["", "  ", "\t", "    ", "      "]),
        pick(&["", "a", ">", "> ", "a >"]),
    );
    (open, prop::collection::vec(line, 1..5)).prop_map(|(open, lines)| {
        let lines: String = lines
            .iter()
            .map(|(quote, indent, shown)| format!("\n{quote}{indent}{shown}"))
            .collect();
        format!("{open}{lines}`\n")
    })
}

/// Quotes and alerts nested in each other and in lists, built as a tree
/// and rendered with the container prefix on every line (no lazy
/// continuation lines, whose source ranges the parser gets wrong).
fn quoteish() -> impl Strategy<Value = String> {
    let text = prop_oneof![
        4 => "[a-z]{1,6}( [a-z]{1,6}){0,5}".boxed(),
        1 => lit("日本語 日本語 日本語"),
        1 => lit("a  \nb"),
        1 => lit("**bold** `code` \\* &amp;"),
        1 => lit("\tx\x1b[31mred"),
    ];
    let leaf = prop_oneof![
        5 => text,
        1 => lit("```\ncode line\n```"),
        1 => lit("```rust\na rather long line of code\n\n\tx\x1b\n```"),
        1 => lit("    indented code\n    more"),
        1 => lit("# head"),
    ];
    let alert = prop_oneof![
        Just("[!NOTE]"),
        Just("[!tip]"),
        Just("[!IMPORTANT]"),
        Just("[!Warning]"),
        Just("[!CAUTION]"),
        Just("[!NOTE] title"),
        Just("[!Warning] abc def ghi"),
        Just("[!TIP]  日本 title \\* x "),
    ];
    let marker = prop_oneof![Just("- "), Just("1. "), Just("10. "), Just("- [ ] "),];
    leaf.prop_recursive(4, 24, 3, move |inner| {
        let kids = prop::collection::vec(inner, 1..3);
        prop_oneof![
            kids.clone()
                .prop_map(|k| prefixed(&k.join("\n\n"), "> ", "> ")),
            (alert.clone(), kids.clone())
                .prop_map(|(a, k)| { prefixed(&format!("{a}\n{}", k.join("\n\n")), "> ", "> ") }),
            (marker.clone(), kids)
                .prop_map(|(m, k)| { prefixed(&k.join("\n\n"), m, &" ".repeat(m.len())) }),
        ]
    })
    .prop_map(|s| format!("{s}\n"))
}

/// `text` with `first` before its first line and `rest` before the
/// others (blank lines get the prefix without trailing space).
fn prefixed(text: &str, first: &str, rest: &str) -> String {
    text.lines()
        .enumerate()
        .map(|(i, l)| {
            let p = if i == 0 { first } else { rest };
            if l.is_empty() {
                p.trim_end().to_string()
            } else {
                format!("{p}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn paragraphs(blocks: &[Block], out: &mut Vec<Block>) {
    for b in blocks {
        if b.kind == BlockKind::Paragraph {
            out.push(b.clone());
        }
        paragraphs(&b.children, out);
    }
}

/// Plain text of spans with each leaf sanitised on its own (a lone `\r`
/// at the end of one leaf is not a line ending with the next), line
/// endings inside a leaf and breaks as `"\n"`, but soft breaks as `" "`
/// when `join`.
fn sanitised_plain_text(spans: &[Span], join: bool) -> String {
    spans
        .iter()
        .map(|s| match s.kind {
            SpanKind::Break if join && s.is_soft_break() => " ".to_string(),
            SpanKind::Break => "\n".to_string(),
            SpanKind::Image => {
                let alt = sanitised_plain_text(&s.children, join);
                if alt.is_empty() {
                    "[image]".to_string()
                } else {
                    format!("[image: {alt}]")
                }
            }
            _ if s.children.is_empty() => sanitise(&s.text).replace("\r\n", "\n"),
            _ => sanitised_plain_text(&s.children, join),
        })
        .collect()
}

/// The paragraph's plain text as lines: sanitised, a line per break (per
/// hard break when `join`), tabs expanded.
fn oracle(b: &Block, join: bool) -> Vec<String> {
    sanitised_plain_text(&b.spans, join)
        .split('\n')
        .map(|line| expand_tabs(line, LayoutOptions::default().tab_width, Default::default()))
        .collect()
}

/// The widths layout is checked at; `WIDE` is wider than any line, so
/// nothing wraps and lines equal the oracle's exactly.
const WIDTHS: [usize; 6] = [1, 2, 5, 20, 80, WIDE];
const WIDE: usize = 5_000;

fn lay(d: &Document, w: usize) -> Layout {
    layout(d, w, &LayoutOptions::default(), Glyphs::Unicode)
}

fn joining(join: bool) -> LayoutOptions {
    LayoutOptions {
        join_lines: join,
        ..LayoutOptions::default()
    }
}

/// `md` as it is, and with all its lines ending in CRLF.
fn both_endings(md: &str) -> [String; 2] {
    [
        md.to_string(),
        md.replace("\r\n", "\n").replace('\n', "\r\n"),
    ]
}

fn strip_space(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Unwrapped, a paragraph's lines are the oracle's (soft breaks as
/// spaces when `join`). Wrapped, they hold the same text but for
/// whitespace dropped at wraps, and no line is wider than `w`, unless
/// `w` is 1 and a grapheme is 2 cells wide.
fn runs_concatenate_to_plain_text(
    d: &Document,
    l: &Layout,
    w: usize,
    join: bool,
) -> Result<(), TestCaseError> {
    let mut ps = Vec::new();
    paragraphs(&d.blocks, &mut ps);
    for p in &ps {
        let own = own_lines(d, l, p);
        let got: Vec<String> = own.iter().map(|line| body(line)).collect();
        if w == WIDE {
            prop_assert_eq!(got, oracle(p, join), "paragraph {}", p.id);
        } else {
            prop_assert_eq!(
                strip_space(&got.concat()),
                strip_space(&oracle(p, join).concat()),
                "paragraph {} at {}",
                p.id,
                w
            );
        }
        for line in &own {
            // A prefix as wide as the width leaves room for one unit.
            prop_assert!(
                width(line) <= w || w < 2 || width(line) <= prefix_width(line) + 2,
                "{:?} at {}",
                text(line),
                w
            );
        }
    }
    Ok(())
}

/// The lines of the paragraph `p` itself: the blank lines above a block
/// (top-level, or between the children of a quote or alert) are lines of
/// its id, and are left out. (Those between the blocks of a list belong
/// to the list.)
fn own_lines<'l>(d: &Document, l: &'l Layout, p: &Block) -> Vec<&'l pathlamp_layout::Line> {
    let gap = match d.blocks.iter().position(|b| b.id == p.id) {
        Some(i) => spacing::blank_lines_above(&p.kind, i),
        None => {
            let parent = p.id.rsplit_once('.').map_or("", |(parent, _)| parent);
            let parent = block(&d.blocks, parent).expect("parent exists");
            let later = parent.children.first().is_some_and(|c| c.id != p.id);
            match parent.kind {
                BlockKind::Quote | BlockKind::Alert { .. } if later => {
                    spacing::nested_blank_lines()
                }
                _ => 0,
            }
        }
    };
    l.lines
        .iter()
        .filter(|line| line.block == p.id)
        .skip(gap)
        .collect()
}

/// No line, blank and label lines included, is wider than `w`, but for
/// the documented overflow: a prefix as wide as the width leaves room for
/// one unit, and a wide grapheme at width 1. Code, HTML and tables are
/// not wrapped, and are left out.
fn every_line_fits(d: &Document, l: &Layout, w: usize) -> Result<(), TestCaseError> {
    for line in &l.lines {
        let kind = &block(&d.blocks, &line.block)
            .expect("line block exists")
            .kind;
        if matches!(
            kind,
            BlockKind::Code { .. } | BlockKind::Html | BlockKind::Table { .. } | BlockKind::Line
        ) {
            continue;
        }
        prop_assert!(
            width(line) <= w || w < 2 || width(line) <= prefix_width(line) + 2,
            "{:?} at {}",
            text(line),
            w
        );
    }
    Ok(())
}

fn runs_are_sanitised(l: &Layout) -> Result<(), TestCaseError> {
    for r in l.lines.iter().flat_map(|l| &l.runs) {
        prop_assert!(!r.text.chars().any(char::is_control), "{:?}", r.text);
        prop_assert_eq!(sanitise(&r.text), r.text.as_str());
    }
    Ok(())
}

/// The class of the run that has column `col` of `line`.
fn class_at(line: &pathlamp_layout::Line, col: usize) -> Option<&str> {
    let mut end = 0;
    line.runs.iter().find_map(|run| {
        end += pathlamp_text::width_of(&run.text, Default::default());
        (col < end).then_some(run.class.as_str())
    })
}

/// Every cell maps to a source offset inside its line's block, and back
/// to a cell that maps to the same offset. When `strict`, that cell is
/// the first cell of the same unit: on the same line, at or before it,
/// with every cell in between showing the same offset. Arbitrary input is
/// not strict: the parser can give spans of a table cell empty or
/// overlapping ranges, so one offset is shown on two lines.
fn cells_round_trip(d: &Document, l: &Layout, strict: bool) -> Result<(), TestCaseError> {
    for (i, line) in l.lines.iter().enumerate() {
        let b = block(&d.blocks, &line.block).expect("line block exists");
        // Prefix cells (markers, indentation) map to no source offset.
        for col in prefix_width(line)..width(line) {
            let at = Cell { line: i, col };
            let o = l.map.to_source(at);
            if matches!(b.kind, BlockKind::Code { .. } | BlockKind::Table { .. }) {
                // A code frame's borders and padding, and a table's
                // separators, padding and divider, map to nothing.
                if o.is_none() {
                    continue;
                }
            }
            // What is added round an image's alt text is no source.
            if o.is_none()
                && class_at(line, col).is_some_and(|c| c.split('.').next_back() == Some("image"))
            {
                continue;
            }
            prop_assert!(o.is_some(), "cell {:?} maps nowhere", at);
            let o = o.unwrap();
            prop_assert!(
                b.source.start.offset <= o && o <= b.source.end.offset,
                "cell {:?} -> {} outside block {}",
                at,
                o,
                b.id
            );
            let first = l.map.to_cell(o).expect("mapped offsets map back");
            prop_assert_eq!(l.map.to_source(first), Some(o));
            if !strict {
                continue;
            }
            prop_assert_eq!(first.line, i);
            prop_assert!(first.col <= col);
            for c in first.col..=col {
                prop_assert_eq!(l.map.to_source(Cell { line: i, col: c }), Some(o));
            }
        }
    }
    Ok(())
}

/// Every source offset maps to a cell on a line, at most at its end.
fn every_offset_maps_to_a_cell(d: &Document, l: &Layout) -> Result<(), TestCaseError> {
    let t = d.text.text();
    for o in (0..=t.len()).filter(|&o| t.is_char_boundary(o)) {
        let c = l.map.to_cell(o);
        if l.lines.is_empty() {
            prop_assert_eq!(c, None);
            continue;
        }
        let c = c.expect("every offset maps somewhere");
        prop_assert!(c.line < l.lines.len());
        prop_assert!(c.col <= width(&l.lines[c.line]));
    }
    Ok(())
}

/// Byte ranges of everything in `md` shaped like an entity (`&name;`,
/// `&#35;`), whose letters may render as one other character.
fn entities(md: &str) -> Vec<std::ops::Range<usize>> {
    md.match_indices('&')
        .filter_map(|(i, _)| {
            let name = md[i + 1..].split(';').next()?;
            let ok = !name.is_empty()
                && name.len() <= 32
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'#');
            (ok && md[i + 1 + name.len()..].starts_with(';')).then(|| i..i + name.len() + 2)
        })
        .collect()
}

fn leaf_ranges(spans: &[Span], out: &mut Vec<std::ops::Range<usize>>) {
    for s in spans {
        if s.children.is_empty() {
            out.push(s.source.start.offset..s.source.end.offset);
        }
        leaf_ranges(&s.children, out);
    }
}

/// A letter of a paragraph renders as itself, and its offset and its
/// cell map to each other.
fn letters_round_trip(md: &str, d: &Document, l: &Layout) -> Result<(), TestCaseError> {
    let mut ps = Vec::new();
    paragraphs(&d.blocks, &mut ps);
    let ents = entities(md);
    for p in &ps {
        let src = &md[p.source.start.offset..p.source.end.offset];
        if p.id.contains('.') && src.contains('\t') {
            // The parser's documented limit: a tab in a lazy continuation
            // line inside a container can start a span late.
            continue;
        }
        let mut leaves = Vec::new();
        leaf_ranges(&p.spans, &mut leaves);
        for o in p.source.start.offset..p.source.end.offset {
            let ch = md.as_bytes()[o];
            // A letter outside every leaf's range renders nothing (the
            // destination of a link, say).
            let covered = leaves.iter().any(|r| r.contains(&o));
            if !ch.is_ascii_lowercase() || !covered || ents.iter().any(|e| e.contains(&o)) {
                continue;
            }
            let c = l.map.to_cell(o).expect("a letter has a cell");
            prop_assert_eq!(l.map.to_source(c), Some(o), "letter at {}", o);
            // Zero-width graphemes share the column of what follows them.
            let shown: Vec<String> = cells(&l.lines[c.line])
                .into_iter()
                .filter(|(col, _)| *col == c.col)
                .map(|(_, g)| g)
                .collect();
            prop_assert!(
                shown.iter().any(|g| g.starts_with(ch as char)),
                "letter at {} shows {:?}",
                o,
                shown
            );
        }
    }
    Ok(())
}

/// Every letter of an alert's title (after its `[!KIND]` marker) maps to
/// a cell that shows it.
fn alert_titles_round_trip(md: &str, d: &Document, l: &Layout) -> Result<(), TestCaseError> {
    fn alerts<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
        for b in blocks {
            if matches!(b.kind, BlockKind::Alert { .. }) {
                out.push(b);
            }
            alerts(&b.children, out);
        }
    }
    let mut all = Vec::new();
    alerts(&d.blocks, &mut all);
    for a in all {
        let (s, e) = (a.source.start.offset, a.source.end.offset);
        let line_end = md[s..e].find('\n').map_or(e, |n| s + n);
        let Some(close) = md[s..line_end].find(']') else {
            continue;
        };
        for o in s + close + 1..line_end {
            let ch = md.as_bytes()[o];
            if !ch.is_ascii_lowercase() {
                continue;
            }
            let c = l.map.to_cell(o).expect("a letter has a cell");
            prop_assert_eq!(l.map.to_source(c), Some(o), "title letter at {}", o);
            let shown: Vec<String> = cells(&l.lines[c.line])
                .into_iter()
                .filter(|(col, _)| *col == c.col)
                .map(|(_, g)| g)
                .collect();
            prop_assert!(
                shown.iter().any(|g| g.starts_with(ch as char)),
                "{:?}",
                shown
            );
        }
    }
    Ok(())
}

fn soft_breaks(spans: &[Span], out: &mut Vec<std::ops::Range<usize>>) {
    for s in spans {
        if s.is_soft_break() {
            out.push(s.source.start.offset..s.source.end.offset);
        }
        soft_breaks(&s.children, out);
    }
}

/// Joined, a soft break of a paragraph shows as one space cell that maps
/// back to its line ending, or, where wrapping dropped the space, at an
/// edge of a line. Kept, it ends a line: it maps to an edge.
fn soft_breaks_are_spaces(d: &Document, l: &Layout, join: bool) -> Result<(), TestCaseError> {
    let mut ps = Vec::new();
    paragraphs(&d.blocks, &mut ps);
    for p in &ps {
        let mut breaks = Vec::new();
        soft_breaks(&p.spans, &mut breaks);
        for b in breaks {
            let c = l.map.to_cell(b.start).expect("a soft break has a cell");
            let line = &l.lines[c.line];
            let shown: Vec<String> = cells(line)
                .into_iter()
                .filter(|(col, _)| *col == c.col)
                .map(|(_, g)| g)
                .collect();
            if join && l.map.to_source(c) == Some(b.start) {
                prop_assert_eq!(shown, vec![" ".to_string()], "soft break at {}", b.start);
            } else {
                let edge = c.col == prefix_width(line) || c.col >= width(line);
                prop_assert!(
                    shown.is_empty() || edge,
                    "soft break at {} is inside a line: {:?}",
                    b.start,
                    text(line)
                );
            }
        }
    }
    Ok(())
}

fn top(id: &str) -> &str {
    id.split('.').next().unwrap()
}

fn lines_with_maps(l: &Layout, keep: &[BlockId]) -> Vec<(String, String, Vec<Option<usize>>)> {
    l.lines
        .iter()
        .enumerate()
        .filter(|(_, line)| keep.iter().any(|b| b == top(&line.block)))
        .map(|(i, line)| {
            let map = (0..width(line))
                .map(|col| l.map.to_source(Cell { line: i, col }))
                .collect();
            (line.block.clone(), format!("{line:?}"), map)
        })
        .collect()
}

fn incremental_agrees(
    d: &Document,
    l: &Layout,
    mask: &[bool],
    w: usize,
    glyphs: Glyphs,
) -> Result<(), TestCaseError> {
    let keep: Vec<BlockId> = d
        .blocks
        .iter()
        .zip(mask.iter().cycle())
        .filter(|(_, k)| **k)
        .map(|(b, _)| b.id.clone())
        .collect();
    let part = layout_blocks(d, w, &LayoutOptions::default(), glyphs, None, &keep);
    prop_assert_eq!(lines_with_maps(&part, &keep), lines_with_maps(l, &keep));
    prop_assert_eq!(part.lines.len(), lines_with_maps(l, &keep).len());
    Ok(())
}

fn any_width() -> impl Strategy<Value = usize> {
    prop::sample::select(WIDTHS.to_vec())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn paragraphs_lay_out_exactly(md in paragraphish(), w in any_width(), mask in prop::collection::vec(any::<bool>(), 1..4)) {
        for md in both_endings(&md) {
            let d = doc(&md);
            let l = lay(&d, w);
            runs_concatenate_to_plain_text(&d, &l, w, true)?;
            runs_are_sanitised(&l)?;
            cells_round_trip(&d, &l, true)?;
            every_offset_maps_to_a_cell(&d, &l)?;
            letters_round_trip(&md, &d, &l)?;
            prop_assert_eq!(&lay(&d, w), &l, "deterministic");
            incremental_agrees(&d, &l, &mask, w, Glyphs::Unicode)?;
        }
    }

    #[test]
    fn lists_lay_out_exactly(md in listish(), w in any_width(), glyphs in prop::sample::select(vec![Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii]), mask in prop::collection::vec(any::<bool>(), 1..4)) {
        for md in both_endings(&md) {
            let d = doc(&md);
            let l = layout(&d, w, &LayoutOptions::default(), glyphs);
            runs_concatenate_to_plain_text(&d, &l, w, true)?;
            runs_are_sanitised(&l)?;
            cells_round_trip(&d, &l, true)?;
            every_offset_maps_to_a_cell(&d, &l)?;
            letters_round_trip(&md, &d, &l)?;
            prop_assert_eq!(&layout(&d, w, &LayoutOptions::default(), glyphs), &l, "deterministic");
            incremental_agrees(&d, &l, &mask, w, glyphs)?;
        }
    }

    #[test]
    fn quotes_and_alerts_lay_out_exactly(md in quoteish(), w in any_width(), glyphs in prop::sample::select(vec![Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii]), mask in prop::collection::vec(any::<bool>(), 1..4)) {
        for md in both_endings(&md) {
            let d = doc(&md);
            let l = layout(&d, w, &LayoutOptions::default(), glyphs);
            runs_concatenate_to_plain_text(&d, &l, w, true)?;
            runs_are_sanitised(&l)?;
            cells_round_trip(&d, &l, true)?;
            every_offset_maps_to_a_cell(&d, &l)?;
            letters_round_trip(&md, &d, &l)?;
            every_line_fits(&d, &l, w)?;
            alert_titles_round_trip(&md, &d, &l)?;
            prop_assert_eq!(&layout(&d, w, &LayoutOptions::default(), glyphs), &l, "deterministic");
            incremental_agrees(&d, &l, &mask, w, glyphs)?;
        }
    }

    #[test]
    fn soft_breaks_join_as_spaces_or_keep_their_line_endings(md in paragraphish(), w in any_width(), join in any::<bool>()) {
        for md in both_endings(&md) {
            let d = doc(&md);
            let l = layout(&d, w, &joining(join), Glyphs::Unicode);
            runs_concatenate_to_plain_text(&d, &l, w, join)?;
            soft_breaks_are_spaces(&d, &l, join)?;
            runs_are_sanitised(&l)?;
            cells_round_trip(&d, &l, true)?;
            every_offset_maps_to_a_cell(&d, &l)?;
            letters_round_trip(&md, &d, &l)?;
        }
    }

    #[test]
    fn anything_lays_out_validly(md in nasty(), w in any_width(), mask in prop::collection::vec(any::<bool>(), 1..4)) {
        for md in both_endings(&md) {
            let d = doc(&md);
            let l = lay(&d, w);
            runs_concatenate_to_plain_text(&d, &l, w, true)?;
            runs_are_sanitised(&l)?;
            cells_round_trip(&d, &l, false)?;
            every_offset_maps_to_a_cell(&d, &l)?;
            prop_assert_eq!(&lay(&d, w), &l, "deterministic");
            incremental_agrees(&d, &l, &mask, w, Glyphs::Unicode)?;
        }
    }
}

/// The offset in `md` with all its lines ending in CRLF that is `at` in
/// `md`, whose lines end in LF.
fn over_crlf(md: &str, at: usize) -> usize {
    at + md[..at].matches('\n').count()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// What is shown does not depend on the line endings, and each cell's
    /// place is further only by the CRs before it.
    #[test]
    fn a_code_span_over_crlf_lines_has_the_places_of_lf(md in spanish(), w in any_width()) {
        let [lf, crlf] = both_endings(&md);
        let (a, b) = (lay(&doc(&lf), w), lay(&doc(&crlf), w));
        prop_assert_eq!(a.lines.iter().map(text).collect::<Vec<_>>(), b.lines.iter().map(text).collect::<Vec<_>>());
        for (i, line) in a.lines.iter().enumerate() {
            for col in 0..width(line) {
                let at = Cell { line: i, col };
                let wanted = a.map.to_source(at).map(|o| over_crlf(&lf, o));
                prop_assert_eq!(b.map.to_source(at), wanted, "cell {:?} of {:?}", at, text(line));
            }
        }
    }
}

/// A mark after a code span, at width 5 (a random case from the CI run
/// of 2026-12-20 on linux-musl): the layout measures each style run on
/// its own, as it is drawn, so the mark has a cell of its own.
#[test]
fn a_mark_after_a_code_span_has_its_own_cell() {
    let d = doc("a`\u{1b164}`\u{9cb}");
    let l = lay(&d, 5);
    cells_round_trip(&d, &l, false).unwrap();
    every_offset_maps_to_a_cell(&d, &l).unwrap();
}

#[test]
fn fixtures_lay_out_exactly() {
    for md in [
        include_str!("../../../fixtures/markdown/inlines.md"),
        include_str!("../../../fixtures/markdown/inlines-crlf.md"),
        include_str!("../../../fixtures/markdown/blocks.md"),
        include_str!("../../../fixtures/markdown/prompt.md"),
        include_str!("../../../fixtures/markdown/nested-lists.md"),
        include_str!("../../../fixtures/markdown/gfm.md"),
        include_str!("../../../fixtures/text/cjk.txt"),
        include_str!("../../../fixtures/text/emoji.txt"),
        include_str!("../../../fixtures/text/combining-chars.txt"),
        include_str!("../../../fixtures/hostile/escape-sequences.txt"),
    ] {
        let d = doc(md);
        for w in WIDTHS {
            let l = lay(&d, w);
            assert!(!l.lines.is_empty());
            runs_concatenate_to_plain_text(&d, &l, w, true).unwrap();
            runs_are_sanitised(&l).unwrap();
            cells_round_trip(&d, &l, true).unwrap();
            every_offset_maps_to_a_cell(&d, &l).unwrap();
            letters_round_trip(md, &d, &l).unwrap();
        }
    }
}
