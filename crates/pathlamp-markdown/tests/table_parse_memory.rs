//! Parsing small files with wide tables over short rows takes a bounded
//! amount of memory, comrak's tree included.
//!
//! comrak fills every row up to the table's columns before the crate sees
//! the table, at about 170 bytes a cell, and the limit comrak 0.55 has on
//! that never counts. So it is not enough that the model leaves the missing
//! cells out: comrak must not be given such a table. comrak 1 fills in at
//! most 500 000 cells for a document, all its tables together, which is about
//! 85 MB; the bound here has room for that and as much again.
//!
//! What is above the limit is shown as its source, in one block of code. Every
//! word is still in the document.
//!
//! Counts only, no times: the bytes are those allocated on the test's own
//! thread.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span};
use pathlamp_text::TextStore;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// The most bytes in use at once while one of these files is parsed.
const MOST: isize = 192 << 20;

/// A global allocator that keeps, per thread, the bytes in use and the most
/// that were in use.
struct Counting;

thread_local! {
    static IN_USE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn count(bytes: isize) {
    let _ = IN_USE.try_with(|used| {
        used.set(used.get() + bytes);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(used.get())));
    });
}

// SAFETY: every call is passed to `System` unchanged; the counters are
// const-initialised thread locals without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// A table of `columns` columns and as many rows of one word.
fn table(columns: usize) -> String {
    let header: String = (0..columns).map(|i| format!("|h{i}.")).collect();
    let rows: String = (0..columns).map(|i| format!("|w{i}.\n")).collect();
    format!("{header}\n{}\n{rows}", "|-".repeat(columns))
}

fn text_of(spans: &[Span], out: &mut String) {
    for span in spans {
        out.push_str(&span.text);
        text_of(&span.children, out);
    }
}

/// The text of every block and every cell, with a blank after each, and the
/// source of code in `md`.
fn text_of_blocks(md: &str, blocks: &[Block], out: &mut String) {
    for block in blocks {
        if matches!(block.kind, BlockKind::Code { .. }) {
            out.push_str(&md[block.source.start.offset..block.source.end.offset]);
        }
        for spans in [&block.spans]
            .into_iter()
            .chain(block.rows.iter().flatten())
        {
            text_of(spans, out);
            out.push(' ');
        }
        text_of_blocks(md, &block.children, out);
    }
}

/// How often `word` is in `text`.
fn times(text: &str, word: &str) -> usize {
    text.matches(word).count()
}

/// Parses `md` within [`MOST`].
#[track_caller]
fn parse_within(md: &str) -> Document {
    let store = TextStore::from_bytes(md.as_bytes());
    let before = IN_USE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    let doc = parse("t.md", store);
    let peak = PEAK.with(Cell::get) - before;
    assert!(
        peak <= MOST,
        "{} bytes took {} MiB (bound {} MiB)",
        md.len(),
        peak >> 20,
        MOST >> 20
    );
    doc
}

/// Parses `md`, `tables` times a table of `columns`, and looks for the words.
#[track_caller]
fn assert_bounded(md: &str, tables: usize, columns: usize) {
    let doc = parse_within(md);
    let mut text = String::new();
    text_of_blocks(md, &doc.blocks, &mut text);
    for i in (0..columns).step_by(columns / 50) {
        for word in [format!("h{i}."), format!("w{i}.")] {
            assert_eq!(times(&text, &word), tables, "{word}");
        }
    }
}

/// The larger files are only parsed when the small one is within the bound:
/// filled up, that of 60 kB would take 6 GB.
#[test]
fn one_wide_table() {
    for columns in [1_200, 3_000, 5_000] {
        assert_bounded(&table(columns), 1, columns);
    }
}

#[test]
fn one_wide_table_in_a_quote_and_in_a_list() {
    let md = table(1_200);
    let quote: String = md.lines().map(|line| format!("> {line}\n")).collect();
    assert_bounded(&quote, 1, 1_200);
    let list = format!("- {}", md.replace('\n', "\n  "));
    assert_bounded(&list, 1, 1_200);
}

/// Each of them has fewer than 500 000 cells to fill in.
#[test]
fn ten_tables_that_are_each_below_the_limit() {
    let md = vec![table(650); 10].join("\n");
    assert_bounded(&md, 10, 650);
}
