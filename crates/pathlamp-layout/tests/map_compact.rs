//! The compact layout (markdown/m5, large-files): the same lines, runs
//! and position map as before, in a fraction of the units.
//!
//! The oracle is the crate as it was before the change, kept whole in
//! `map_compact/oracle/` (a copy of `src/`, one unit per grapheme): for
//! any document the layout properties generate, at any width from 1 to
//! 200, the layout must give the same lines, runs, tables and code
//! blocks, and its position map the same `units`, `to_source` and
//! `to_cell` answers, as the oracle. The round-trip laws of the `map`
//! module documentation are checked on the layout itself.
//!
//! The size criteria are measured, not timed: `PositionMap::unit_count`
//! counts the units a layout stores, and a counting allocator measures
//! the heap a layout takes per source byte. A wall-clock ceiling only
//! guards against a pathological slowdown.

mod common;
#[allow(dead_code, unused_imports, clippy::all)]
#[path = "map_compact/oracle/mod.rs"]
mod oracle;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use common::doc;
use in_turns::in_turns;
use pathlamp_layout::{
    BlockMode, Cell, Glyphs, Layout, LayoutOptions, LineUnit, PositionMap, layout,
};
use pathlamp_model::Document;
use pathlamp_text::{TextStore, graphemes};
use proptest::prelude::*;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell as StdCell;
use std::collections::BTreeMap;
use std::time::Duration;
use thread_time::thread_time;

// ---------------------------------------------------------------------
// Generators: those of `props.rs`, and `text` documents.
// ---------------------------------------------------------------------

fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

/// Paragraph-ish markdown, as `props.rs` makes it.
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
        1 => lit("\u{600}"),
        1 => lit("\u{9cb}"),
        1 => lit("\u{1933}"),
        1 => lit("\u{11d93}"),
        1 => lit("&fjlig;"),
        1 => lit("&ThickSpace;"),
        1 => lit("\r"),
        // A NUL alone is in `nasty` only: before an escape or an entity
        // it loses the text after it, which the strict law shows.
        1 => lit("`a\0\nb`"),
        1 => lit("`  "),
        1 => lit("![&copy;x](y)"),
        1 => lit("![&fjlig;](y)"),
        1 => lit("![[s](ea\u{301}b)e\u{301}b](y)"),
    ];
    prop::collection::vec(piece, 0..30).prop_map(|v| v.concat())
}

/// Everything, as `props.rs` makes it: links, block markup, tables,
/// footnotes, HTML and arbitrary strings.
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

/// Nested lists, as `props.rs` makes them.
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

/// Quotes and alerts nested in each other and in lists, as `props.rs`
/// makes them.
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

/// Plain text for a `text` document: mostly ASCII runs, the common case
/// the compact map coalesces, broken by everything that is a unit of its
/// own (wide, multibyte, combining, zero-width, tabs, controls, bidi)
/// and by line endings.
fn textish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        8 => "[ -~]{1,40}".boxed(),
        3 => lit("\n"),
        1 => lit("\r\n"),
        1 => lit("\t"),
        1 => lit("  \t "),
        1 => lit("é"),
        1 => lit("e\u{301}"),
        1 => lit("\u{301}"),
        1 => lit("\u{200b}"),
        1 => lit("日本"),
        1 => lit("😀"),
        1 => lit("👨\u{200d}👩\u{200d}👧"),
        1 => lit("\x1b[31m"),
        1 => lit("\x7f"),
        1 => lit("\r"),
        1 => lit("\0"),
        1 => lit("\u{202e}"),
        1 => lit("\u{600}"),
        1 => lit("\u{9cb}"),
        1 => lit("\u{1933}"),
        1 => lit("\u{11d93}"),
        1 => any::<String>().boxed(),
    ];
    prop::collection::vec(piece, 0..40).prop_map(|v| v.concat())
}

/// One code block, fenced (with a language label or not), indented or in
/// a quote, of what wraps unevenly: tabs, marks that join a space or the
/// character before them, wide and clustered graphemes.
fn codeish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => "[a-c]{1,3}".boxed(),
        3 => lit(" "),
        3 => lit("\t"),
        2 => lit("\u{600}"),
        2 => lit("\u{9cb}"),
        1 => lit("\u{1933}"),
        1 => lit("\u{11d93}"),
        1 => lit("\u{301}"),
        1 => lit("\u{200d}"),
        1 => lit("👨\u{200d}👩"),
        1 => lit("日"),
        1 => lit("\x1b"),
    ];
    let line = prop::collection::vec(piece.clone(), 0..12).prop_map(|v| v.concat());
    let lines = prop::collection::vec(line, 1..4);
    let label = prop::collection::vec(piece, 0..4).prop_map(|v| v.concat());
    (0u8..3, label, lines).prop_map(|(kind, label, lines)| match kind {
        0 => format!("```{label}\n{}\n```", lines.join("\n")),
        1 => format!("    x{}", lines.join("\n    ")),
        _ => format!("> ```{label}\n> {}\n> ```", lines.join("\n> ")),
    })
}

fn text_doc(text: &str) -> Document {
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

/// How a layout is made apart from the document and the width.
#[derive(Debug, Clone)]
struct Params {
    tab_width: usize,
    join_lines: bool,
    code_line_numbers: bool,
    /// 0 Unicode, 1 Basic, 2 Ascii.
    glyphs: u8,
    /// A mode for block `b1` (a table or code block, if it is one):
    /// 0 none, 1 wrap, 2 scroll.
    mode: u8,
}

fn params() -> impl Strategy<Value = Params> {
    (0usize..9, any::<bool>(), any::<bool>(), 0u8..3, 0u8..3).prop_map(
        |(tab_width, join_lines, code_line_numbers, glyphs, mode)| Params {
            tab_width,
            join_lines,
            code_line_numbers,
            glyphs,
            mode,
        },
    )
}

fn options(p: &Params) -> (LayoutOptions, Glyphs) {
    let mut block_modes = BTreeMap::new();
    match p.mode {
        1 => drop(block_modes.insert("b1".to_string(), BlockMode::Wrap)),
        2 => drop(block_modes.insert("b1".to_string(), BlockMode::Scroll)),
        _ => {}
    }
    let options = LayoutOptions {
        tab_width: p.tab_width,
        block_modes,
        join_lines: p.join_lines,
        code_line_numbers: p.code_line_numbers,
        // The oracle predates wrapping a text document's long lines
        // (release 2, wrap-long-lines): it is compared with them chopped.
        // `source_wrap.rs` checks the map of wrapped lines.
        wrap_lines: false,
        ..LayoutOptions::default()
    };
    let glyphs = [Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii][usize::from(p.glyphs)];
    (options, glyphs)
}

fn oracle_options(p: &Params) -> (oracle::LayoutOptions, oracle::Glyphs) {
    let mut block_modes = BTreeMap::new();
    match p.mode {
        1 => drop(block_modes.insert("b1".to_string(), oracle::BlockMode::Wrap)),
        2 => drop(block_modes.insert("b1".to_string(), oracle::BlockMode::Scroll)),
        _ => {}
    }
    let options = oracle::LayoutOptions {
        tab_width: p.tab_width,
        block_modes,
        join_lines: p.join_lines,
        code_line_numbers: p.code_line_numbers,
        ..oracle::LayoutOptions::default()
    };
    let glyphs = [
        oracle::Glyphs::Unicode,
        oracle::Glyphs::Basic,
        oracle::Glyphs::Ascii,
    ][usize::from(p.glyphs)];
    (options, glyphs)
}

// ---------------------------------------------------------------------
// The oracle comparison and the round-trip laws.
// ---------------------------------------------------------------------

fn units_of(map: &PositionMap, line: usize) -> Vec<LineUnit> {
    map.units(line).collect()
}

fn oracle_units_of(map: &oracle::PositionMap, line: usize) -> Vec<(usize, usize, usize)> {
    map.units(line)
        .map(|u| (u.col, u.width, u.offset))
        .collect()
}

/// The columns past which every cell of the oracle's line `line` is
/// empty: the end of its last unit, or of its text.
fn line_end(old: &oracle::Layout, line: usize) -> usize {
    let units = old.map.line(line).iter().map(|u| u.col + u.width).max();
    let text = old.lines[line]
        .runs
        .iter()
        .map(|r| pathlamp_text::width_of(&r.text, Default::default()))
        .sum::<usize>();
    units.unwrap_or(0).max(text)
}

/// Whether the text has 8 columns on every line of the oracle's layout `old`
/// at `w`, or half of the width, behind what the blocks around it draw. The
/// layout leaves out some of that where it has not, and the oracle does not
/// know of it (`nesting_room.rs`).
fn has_room(old: &oracle::Layout, w: usize) -> bool {
    let leads = |class: &str| {
        matches!(class, "list.marker" | "prefix" | "quote.bar")
            || class.starts_with("list.task.")
            || (class.starts_with("alert.") && !class.ends_with(".title"))
    };
    old.lines.iter().all(|line| {
        let before = line.runs.iter().take_while(|run| leads(&run.class));
        let cells: usize = before
            .map(|run| pathlamp_text::width_of(&run.text, Default::default()))
            .sum();
        cells == 0 || cells + 8.min(w / 2) <= w
    })
}

/// The layout and the oracle agree on `d` at `w`, if the text has room there:
/// the same lines, runs,
/// tables and code blocks; the same units of every line; the same source
/// at every cell, a few past each line's end and on the line past the
/// last; the same cell for every offset, a few past the text's end.
fn agrees_with_oracle(d: &Document, w: usize, p: &Params) -> Result<Layout, TestCaseError> {
    let (opts, glyphs) = options(p);
    let (oopts, oglyphs) = oracle_options(p);
    let new = layout(d, w, &opts, glyphs);
    let old = oracle::layout(d, w, &oopts, oglyphs);
    if !has_room(&old, w) {
        return Ok(new);
    }
    // Where the source of a row starts is not said where what starts it is
    // no source, as the `[image: ` round an image's alt text is not.
    let shows_image = |l: &oracle::Line| l.runs.iter().any(|run| run.class.ends_with("image"));
    if old.lines.iter().any(shows_image) {
        let drawn = |runs: &dyn std::fmt::Debug, block: &str| format!("{block} {runs:?}");
        let new: Vec<String> = new.lines.iter().map(|l| drawn(&l.runs, &l.block)).collect();
        let old: Vec<String> = old.lines.iter().map(|l| drawn(&l.runs, &l.block)).collect();
        prop_assert_eq!(new, old);
    } else {
        prop_assert_eq!(format!("{:?}", new.lines), format!("{:?}", old.lines));
    }
    // The oracle's tables have no width.
    let new_tables: Vec<_> = new
        .tables
        .iter()
        .map(|t| (&t.block, t.stage, t.frozen))
        .collect();
    let old_tables: Vec<_> = old
        .tables
        .iter()
        .map(|t| (&t.block, t.stage, t.frozen))
        .collect();
    prop_assert_eq!(format!("{new_tables:?}"), format!("{old_tables:?}"));
    prop_assert_eq!(
        format!("{:?}", new.code_blocks),
        format!("{:?}", old.code_blocks)
    );
    for line in 0..=old.lines.len() + 1 {
        let got: Vec<(usize, usize, usize)> = units_of(&new.map, line)
            .iter()
            .map(|u| (u.col, u.width, u.offset))
            .collect();
        prop_assert_eq!(
            got,
            oracle_units_of(&old.map, line),
            "units of line {}",
            line
        );
    }
    for line in 0..old.lines.len() {
        for col in 0..line_end(&old, line) + 3 {
            let new_cell = Cell { line, col };
            let old_cell = oracle::Cell { line, col };
            prop_assert_eq!(
                new.map.to_source(new_cell),
                old.map.to_source(old_cell),
                "to_source({:?})",
                new_cell
            );
        }
    }
    for col in 0..3 {
        let line = old.lines.len();
        prop_assert_eq!(
            new.map.to_source(Cell { line, col }),
            old.map.to_source(oracle::Cell { line, col })
        );
    }
    for offset in 0..d.text.text().len() + 3 {
        let got = new.map.to_cell(offset).map(|c| (c.line, c.col));
        let want = old.map.to_cell(offset).map(|c| (c.line, c.col));
        prop_assert_eq!(got, want, "to_cell({})", offset);
    }
    Ok(new)
}

/// The round-trip laws of the `map` module documentation, on the layout
/// itself. For the start offset `o` of every unit at least one cell
/// wide, `to_source(to_cell(o)) == Some(o)`; every cell with a source
/// maps back to the first cell of its unit: on the same line, at or left
/// of it. `strict` is off for arbitrary input, where the parser can give
/// two spans of a table cell overlapping ranges, so one offset is shown
/// on two lines; there only the first law is checked, for the offsets
/// cells show.
///
/// One exception to the second law: both graphemes of an entity of two
/// (`TWO_GRAPHEMES`) come from the whole entity, so where the layout
/// wraps between them, the second one's cells map back to the line above.
fn round_trips(l: &Layout, src: &str, strict: bool) -> Result<(), TestCaseError> {
    for line in 0..l.lines.len() {
        let units = units_of(&l.map, line);
        for u in units.iter().filter(|u| u.width > 0) {
            if !strict {
                continue;
            }
            let c = l.map.to_cell(u.offset).expect("a unit's offset has a cell");
            prop_assert_eq!(l.map.to_source(c), Some(u.offset), "unit {:?}", u);
        }
        let end = units.iter().map(|u| u.col + u.width).max().unwrap_or(0);
        for col in 0..end {
            let at = Cell { line, col };
            let Some(o) = l.map.to_source(at) else {
                continue;
            };
            let first = l.map.to_cell(o).expect("a shown offset has a cell");
            prop_assert_eq!(l.map.to_source(first), Some(o), "cell {:?}", at);
            let wrapped_entity =
                first.line < line && TWO_GRAPHEMES.iter().any(|e| src[o..].starts_with(e));
            if strict && !wrapped_entity {
                prop_assert_eq!(first.line, line, "cell {:?}", at);
                prop_assert!(first.col <= col, "cell {:?} back to {:?}", at, first);
            }
        }
    }
    Ok(())
}

/// The named entities shown as two graphemes.
const TWO_GRAPHEMES: [&str; 2] = ["&fjlig;", "&ThickSpace;"];

fn any_width() -> impl Strategy<Value = usize> {
    1usize..=200
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn paragraphs_map_as_the_oracle(md in paragraphish(), w in any_width(), p in params()) {
        let l = agrees_with_oracle(&doc(&md), w, &p)?;
        round_trips(&l, &md, true)?;
    }

    #[test]
    fn lists_map_as_the_oracle(md in listish(), w in any_width(), p in params()) {
        let l = agrees_with_oracle(&doc(&md), w, &p)?;
        round_trips(&l, &md, true)?;
    }

    #[test]
    fn quotes_and_alerts_map_as_the_oracle(md in quoteish(), w in any_width(), p in params()) {
        let l = agrees_with_oracle(&doc(&md), w, &p)?;
        round_trips(&l, &md, true)?;
    }

    #[test]
    fn anything_maps_as_the_oracle(md in nasty(), w in any_width(), p in params()) {
        let l = agrees_with_oracle(&doc(&md), w, &p)?;
        round_trips(&l, &md, false)?;
    }

    #[test]
    fn code_maps_as_the_oracle(md in codeish(), w in 1usize..=24, p in params()) {
        let l = agrees_with_oracle(&doc(&md), w, &p)?;
        round_trips(&l, &md, false)?;
    }

    #[test]
    fn text_documents_map_as_the_oracle(t in textish(), w in any_width(), p in params()) {
        let l = agrees_with_oracle(&text_doc(&t), w, &p)?;
        round_trips(&l, &t, true)?;
    }
}

#[test]
fn fixtures_map_as_the_oracle() {
    let p = Params {
        tab_width: 4,
        join_lines: true,
        code_line_numbers: true,
        glyphs: 0,
        mode: 0,
    };
    for md in [
        include_str!("../../../fixtures/markdown/inlines.md"),
        include_str!("../../../fixtures/markdown/inlines-crlf.md"),
        include_str!("../../../fixtures/markdown/blocks.md"),
        include_str!("../../../fixtures/markdown/prompt.md"),
        include_str!("../../../fixtures/markdown/nested-lists.md"),
        include_str!("../../../fixtures/markdown/gfm.md"),
    ] {
        for w in [1, 7, 40, 80, 200] {
            agrees_with_oracle(&doc(md), w, &p).unwrap();
        }
    }
    for t in [
        include_str!("../../../fixtures/text/cjk.txt"),
        include_str!("../../../fixtures/text/emoji.txt"),
        include_str!("../../../fixtures/text/combining-chars.txt"),
        include_str!("../../../fixtures/hostile/escape-sequences.txt"),
    ] {
        for w in [1, 80] {
            agrees_with_oracle(&text_doc(t), w, &p).unwrap();
        }
    }
}

// ---------------------------------------------------------------------
// Size: units, heap, and a wall-clock ceiling.
// ---------------------------------------------------------------------

/// A global allocator that counts, per thread, the bytes live on the
/// heap and their peak, so a test measures what its own layout takes
/// while the other tests of the binary run on their threads.
struct Counting;

thread_local! {
    static LIVE: StdCell<usize> = const { StdCell::new(0) };
    static PEAK: StdCell<usize> = const { StdCell::new(0) };
}

fn grew(bytes: usize) {
    let _ = LIVE.try_with(|live| {
        let now = live.get() + bytes;
        live.set(now);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(now)));
    });
}

fn shrank(bytes: usize) {
    let _ = LIVE.try_with(|live| live.set(live.get().saturating_sub(bytes)));
}

// SAFETY: every call is passed to `System` unchanged; the counters are
// const-initialised thread locals without destructors, which neither
// allocate nor panic (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        shrank(layout.size());
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: AllocLayout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        shrank(layout.size());
        grew(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// What laying out took on this thread's heap: the peak above what was
/// live before, and what is still live after (the layout itself).
struct Heap {
    peak: usize,
    kept: usize,
}

fn measured<T>(f: impl FnOnce() -> T) -> (T, Heap, Duration) {
    let before = LIVE.with(StdCell::get);
    PEAK.with(|p| p.set(before));
    let (out, took) = thread_time(f);
    let heap = Heap {
        peak: PEAK.with(StdCell::get) - before,
        kept: LIVE.with(StdCell::get).saturating_sub(before),
    };
    (out, heap, took)
}

/// As [`measured`], made again while it takes [`CEILING`] or more: the
/// layout and the heap of the last run, and the fastest time.
fn measured_under_the_ceiling(mut f: impl FnMut() -> Layout) -> (Layout, Heap, Duration) {
    let mut last = None;
    let round = || {
        // Freed before the heap is counted anew.
        last = None;
        let (out, heap, took) = measured(&mut f);
        last = Some((out, heap));
        [took]
    };
    let (Ok([took]) | Err([took])) = in_turns(1, round, |&[took]| took < CEILING);
    let (out, heap) = last.expect("one round at least");
    (out, heap, took)
}

fn runs(l: &Layout) -> usize {
    l.lines.iter().map(|line| line.runs.len()).sum()
}

/// A grapheme that maps linearly: one byte of source, one cell, shown
/// as itself (printable ASCII).
fn linear(g: &str) -> bool {
    g.len() == 1 && (b' '..=b'~').contains(&g.as_bytes()[0])
}

/// `lines` lines of ordinary ASCII text, about 60 bytes each.
fn ascii_lines(lines: usize) -> String {
    let mut out = String::new();
    for i in 0..lines {
        out.push_str(&format!(
            "{i:05}: the quick brown fox jumps over the lazy dog {}\n",
            "x".repeat(i % 13)
        ));
    }
    out
}

/// The ceiling on the time of the size tests, unoptimised: generous, a
/// guard against a pathological slowdown only, as long-lines' guarded
/// parse is bounded.
const CEILING: Duration = Duration::from_secs(20);

/// The heap a layout of plain ASCII text may keep, and take at its
/// peak, per source byte: room for the lines and runs themselves (their
/// text, class and block id, as `Line` and `Run` hold them) and a unit
/// and an index entry per run, not one per grapheme. Before the compact
/// layout, the 50 000-line document kept about 100 bytes per source
/// byte and peaked at about 116, the one long line kept about 122.
const KEPT_PER_BYTE: usize = 16;
const PEAK_PER_BYTE: usize = 24;

#[test]
fn a_50_000_line_ascii_text_document_stores_at_most_a_unit_per_line_and_run() {
    let text = ascii_lines(50_000);
    let d = text_doc(&text);
    let (l, heap, took) =
        measured_under_the_ceiling(|| layout(&d, 100, &LayoutOptions::default(), Glyphs::Unicode));
    assert_eq!(l.lines.len(), 50_000, "a line per source line");
    let bound = l.lines.len() + runs(&l);
    assert!(
        l.map.unit_count() <= bound,
        "{} units for {} lines and {} runs",
        l.map.unit_count(),
        l.lines.len(),
        runs(&l)
    );
    assert!(took < CEILING, "laying out took {took:?}");
    let bytes = text.len();
    assert!(
        heap.peak <= PEAK_PER_BYTE * bytes,
        "peak heap {} bytes for {bytes} source bytes ({} per byte)",
        heap.peak,
        heap.peak / bytes
    );
    assert!(
        heap.kept <= KEPT_PER_BYTE * bytes,
        "the layout keeps {} bytes for {bytes} source bytes ({} per byte)",
        heap.kept,
        heap.kept / bytes
    );
    // The map still answers as one unit per grapheme would.
    let o = text.find("25000:").unwrap() + 9;
    let c = l.map.to_cell(o).unwrap();
    assert_eq!(
        c,
        Cell {
            line: 25_000,
            col: 9
        }
    );
    assert_eq!(l.map.to_source(c), Some(o));
    assert_eq!(
        l.map.units(25_000).count(),
        text.lines().nth(25_000).unwrap().len()
    );
}

/// One line of 5 MB of ASCII text, with a grapheme that does not map
/// linearly (a tab, a wide, a multibyte, a combined, a control
/// character) every 4 KiB.
fn one_long_line() -> String {
    const ODD: [&str; 5] = ["\t", "日", "é", "e\u{301}", "\x1b"];
    let filler = "the quick brown fox jumps over the lazy dog 0123456789 ";
    let mut out = String::with_capacity(5_100_000);
    let mut odd = 0;
    while out.len() < 5_000_000 {
        out.push_str(filler);
        if out.len() / 4096 > odd {
            out.push_str(ODD[odd % ODD.len()]);
            odd += 1;
        }
    }
    out
}

#[test]
fn a_document_of_one_5_mb_line_has_no_unit_per_grapheme() {
    let text = one_long_line();
    let odd = graphemes(&text).filter(|g| !linear(g)).count();
    let d = text_doc(&text);
    let (l, heap, took) =
        measured_under_the_ceiling(|| layout(&d, 100, &LayoutOptions::default(), Glyphs::Unicode));
    // Each odd grapheme is a unit of its own and may split a linear
    // stretch in two; every line has at least one stretch.
    let bound = l.lines.len() + 2 * odd;
    assert!(
        l.map.unit_count() <= bound,
        "{} units for {} lines and {odd} odd graphemes",
        l.map.unit_count(),
        l.lines.len()
    );
    assert!(took < CEILING, "laying out took {took:?}");
    // Only what the layout keeps is bounded: the builder may still hold
    // the items of a logical line, here all of it, while it wraps them.
    let bytes = text.len();
    assert!(
        heap.kept <= KEPT_PER_BYTE * bytes,
        "the layout keeps {} bytes for {bytes} source bytes ({} per byte)",
        heap.kept,
        heap.kept / bytes
    );
    // `units` still reports one unit per grapheme, expanded.
    let graphemes_shown = graphemes(&text).count();
    let shown: usize = (0..l.lines.len()).map(|i| l.map.units(i).count()).sum();
    assert_eq!(shown, graphemes_shown);
    let o = 4_000_000 + text[4_000_000..].find(' ').unwrap() + 1;
    let c = l.map.to_cell(o).unwrap();
    assert_eq!(l.map.to_source(c), Some(o));
}

#[test]
fn a_mark_after_a_wide_character_maps_as_the_oracle() {
    let p = Params {
        tab_width: 0,
        join_lines: false,
        code_line_numbers: false,
        glyphs: 0,
        mode: 0,
    };
    agrees_with_oracle(&doc("\u{3134D}*\u{0BBF}*"), 2, &p).unwrap();
}

/// `agrees_with_oracle` for a code block, Unicode frame, tabs of
/// `tab_width`.
fn code_agrees_with_oracle(md: &str, w: usize, tab_width: usize) {
    let p = Params {
        tab_width,
        join_lines: false,
        code_line_numbers: false,
        glyphs: 0,
        mode: 0,
    };
    agrees_with_oracle(&doc(md), w, &p).unwrap();
}

#[test]
fn spacing_marks_in_a_fence_map_as_the_oracle() {
    code_agrees_with_oracle("```\n\u{9cb}\u{9cb}\n```", 8, 0);
}

#[test]
fn spacing_marks_in_indented_code_map_as_the_oracle() {
    code_agrees_with_oracle("    \u{9cb}\u{9cb}", 8, 0);
}

#[test]
fn a_tab_after_prepended_marks_in_code_maps_as_the_oracle() {
    code_agrees_with_oracle("```\n\u{600}\u{600}\t\n```", 6, 5);
}

#[test]
fn a_label_of_spacing_marks_maps_as_the_oracle() {
    code_agrees_with_oracle("```\u{9cb}\u{9cb}\nx\n```", 20, 0);
}

#[test]
fn a_rule_in_a_container_maps_as_the_oracle() {
    let p = Params {
        tab_width: 4,
        join_lines: false,
        code_line_numbers: false,
        glyphs: 0,
        mode: 0,
    };
    for md in ["---\n", "> ---\n", "> > ---\n", "- ***\n", "- > ---\n"] {
        for w in 0..=12 {
            agrees_with_oracle(&doc(md), w, &p).unwrap();
        }
    }
}

/// The strict law on `md` wrapped at width 1, where text that maps to
/// the wrong place is on another line than its source's first cell.
fn wrapped_round_trips(md: &str) {
    let p = Params {
        tab_width: 0,
        join_lines: false,
        code_line_numbers: false,
        glyphs: 0,
        mode: 0,
    };
    let l = agrees_with_oracle(&doc(md), 1, &p).unwrap();
    round_trips(&l, md, true).unwrap();
}

#[test]
fn a_wrapped_escape_after_a_prepended_mark_round_trips() {
    wrapped_round_trips("\u{600}\\_bcd");
}

#[test]
fn a_wrapped_entity_after_a_prepended_mark_round_trips() {
    wrapped_round_trips("\u{600}&copy;bcd");
}

#[test]
fn a_wrapped_code_span_with_a_spacing_mark_after_its_newline_round_trips() {
    wrapped_round_trips("`a\n\u{9cb}bcd`");
}

#[test]
fn a_wrapped_code_span_with_a_spacing_mark_after_its_crlf_round_trips() {
    wrapped_round_trips("`a\r\n\u{9cb}bcd`");
}

#[test]
fn a_wrapped_spacing_mark_after_a_newline_that_opens_a_code_span_round_trips() {
    wrapped_round_trips("`\n\u{9cb}bcd`");
}

#[test]
fn a_wrapped_spacing_mark_after_a_stripped_space_and_two_more_round_trips() {
    wrapped_round_trips("`  \n\u{9cb}bcd `");
}

#[test]
fn a_wrapped_spacing_mark_after_an_indented_newline_in_code_round_trips() {
    wrapped_round_trips("`a\n\t\u{9cb}bcd`");
}

#[test]
fn a_wrapped_spacing_mark_after_a_quoted_newline_in_code_round_trips() {
    wrapped_round_trips("> `a\n>\u{9cb}bcd`");
}

#[test]
fn a_wrapped_entity_in_alt_text_round_trips() {
    wrapped_round_trips("![&copy;bcd](y)");
}

#[test]
fn a_wrapped_entity_of_two_graphemes_round_trips() {
    wrapped_round_trips("&fjlig;bcd");
    wrapped_round_trips("&ThickSpace;bcd");
}

#[test]
fn a_wrapped_lone_cr_in_a_code_span_round_trips() {
    wrapped_round_trips("`a\rbcd`");
}

#[test]
fn a_wrapped_nul_before_a_newline_in_a_code_span_round_trips() {
    wrapped_round_trips("`a\0\nbcd`");
}
