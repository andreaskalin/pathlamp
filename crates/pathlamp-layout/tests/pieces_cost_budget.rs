//! Laying out and measuring one piece near the end of a long line costs
//! the same for a line of 1 MiB and of 8 MiB (release 2,
//! long-line-pieces, criterion 5).
//!
//! No wall-clock limit that depends on the machine: a count of work
//! (the bytes the work allocates on its thread's heap, which do not
//! depend on the load) and a ratio of times (as `long_line_linear.rs`
//! has one). The lines are a pattern of 64 bytes repeated, so every
//! piece of both lines is the same text and the piece near the end is
//! the same work in both; laying out the whole line would be eight
//! times the work in the longer one. One line is printable ASCII (the
//! height pass measures such a line from its bytes), the other is not
//! (wide and combining characters, a tab: the builder measures it).
//!
//! Making the piece table of a line that is not ASCII costs about what
//! an ASCII line costs (release 2, long-line-non-ascii-cost, criterion
//! 1): a ratio of times, the same pattern.
//!
//! A chopped piece that is not ASCII is measured without being laid out
//! (criterion 2): `heights_pieces` with wrapping off allocates less than
//! a quarter of what `layout_pieces` of that piece allocates.
//!
//! A chopped piece costs a bounded number of allocations, not several
//! per grapheme (release 2, chopped-turn-cost, criterion 2): measuring
//! one that is not ASCII makes fewer than 100, and laying one out fewer
//! than 1.1 per grapheme, ASCII or not.
//!
//! An entry of a list on one row is measured without being laid out too,
//! with fewer than 10 allocations: a sideways scroll measures them all.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

use pathlamp_layout::{Glyphs, LayoutOptions, PIECE_BYTES, heights_pieces, layout_pieces, pieces};
use pathlamp_model::{Document, Link, LinkKind, Span, SpanKind};
use pathlamp_text::TextStore;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const MIB: usize = 1024 * 1024;

/// A global allocator that counts, per thread, the bytes allocated and
/// the allocations (a grown or shrunk block is one), so a test counts
/// its own work while the other tests of the binary run on their
/// threads.
struct Counting;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn count(bytes: usize) {
    let _ = ALLOCATED.try_with(|a| a.set(a.get() + bytes));
    let _ = ALLOCATIONS.try_with(|a| a.set(a.get() + 1));
}

// SAFETY: every call is passed to `System` unchanged; the counters are
// const-initialised thread locals without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        count(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: AllocLayout) -> *mut u8 {
        count(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        count(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Held by every test that times work, so that the timing tests of the
/// binary do not run beside one another and load each other's times.
static TIMING: Mutex<()> = Mutex::new(());

fn timing() -> std::sync::MutexGuard<'static, ()> {
    TIMING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A pattern of exactly 64 bytes that starts and ends with printable
/// ASCII, so that a line of it repeated is cut at every multiple of
/// `PIECE_BYTES` and every piece is the same text.
fn pattern(ascii: bool) -> String {
    let core = if ascii {
        "the quick brown fox jumps over the lazy dog"
    } else {
        "the quick 日本 fox e\u{301} over\tthe lazy dog"
    };
    let mut out = core.to_string();
    while out.len() < 63 {
        out.push('.');
    }
    out.push(' ');
    assert_eq!(out.len(), 64);
    out
}

/// A one-line text document of `len` bytes of the pattern.
fn line_doc(len: usize, ascii: bool) -> Document {
    assert_eq!(PIECE_BYTES % 64, 0);
    let text = pattern(ascii).repeat(len / 64);
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

/// The work: lay out and measure the last piece but one of the line,
/// with wrapping `wrap`, at width 100.
struct Work {
    document: Document,
    pieces: pathlamp_layout::Pieces,
    options: LayoutOptions,
}

impl Work {
    fn new(len: usize, ascii: bool, wrap: bool) -> Self {
        let document = line_doc(len, ascii);
        let options = LayoutOptions {
            wrap_lines: wrap,
            ..LayoutOptions::default()
        };
        let pieces = pieces(&document, &options);
        Work {
            document,
            pieces,
            options,
        }
    }

    fn run(&self) -> usize {
        let i = self.pieces.len().saturating_sub(2);
        let (d, p, o) = (&self.document, &self.pieces, &self.options);
        let l = layout_pieces(d, p, 100, o, Glyphs::Unicode, i..i + 1, None);
        let h = heights_pieces(d, p, 100, o, Glyphs::Unicode, i..i + 1);
        assert!(!l.lines.is_empty() && !h.is_empty());
        l.lines.len()
    }

    /// The bytes one run allocates.
    fn allocated(&self) -> usize {
        let before = ALLOCATED.with(Cell::get);
        std::hint::black_box(self.run());
        ALLOCATED.with(Cell::get) - before
    }

    /// The time one run takes.
    fn time(&self) -> Duration {
        let started = Instant::now();
        std::hint::black_box(self.run());
        started.elapsed()
    }
}

/// One piece allocates the same in both lines, give or take a little:
/// the whole line would allocate eight times as much.
#[test]
fn one_piece_near_the_end_allocates_the_same_in_a_line_of_1_and_of_8_mib() {
    for ascii in [false, true] {
        for wrap in [true, false] {
            let short = Work::new(MIB, ascii, wrap).allocated();
            let long = Work::new(8 * MIB, ascii, wrap).allocated();
            assert!(
                long <= short + short / 4 + 4096,
                "ascii {ascii}, wrap {wrap}: one piece allocated {short} bytes in 1 MiB \
                 and {long} in 8 MiB"
            );
        }
    }
}

/// One piece takes about as long in both lines. The bound is twice the
/// shorter line's time, the best of five runs (load only adds time);
/// the longer line gets three tries to come in under it. Laying out or
/// scanning the whole line takes about eight times as long.
#[test]
fn one_piece_near_the_end_takes_as_long_in_a_line_of_1_and_of_8_mib() {
    let _timing = timing();
    for ascii in [false, true] {
        let short = Work::new(MIB, ascii, true);
        let best = (0..5).map(|_| short.time()).min().unwrap();
        let long = Work::new(8 * MIB, ascii, true);
        let bound = best * 2;
        let mut tries = Vec::new();
        for _ in 0..3 {
            let took = long.time();
            tries.push(took);
            if took <= bound {
                break;
            }
        }
        let fastest = *tries.iter().min().unwrap();
        assert!(
            fastest <= bound,
            "ascii {ascii}: one piece took {best:?} in 1 MiB and {tries:?} in 8 MiB \
             (bound {bound:?})"
        );
    }
}

/// A one-line text document of `len` bytes of the pattern turned so
/// that it starts at the second wide character: every multiple of
/// `PIECE_BYTES` (and of 64) falls after a byte that is not ASCII, so
/// no cut is found from the two bytes beside its mark alone.
fn turned_doc(len: usize, ascii: bool) -> Document {
    let p = pattern(ascii);
    let at = p.find('本').unwrap_or(10);
    let turned = format!("{}{}", &p[at..], &p[..at]);
    assert_eq!(turned.len(), 64);
    let text = turned.repeat(len / 64);
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

/// The time `pieces` takes on `document`.
fn table_time(document: &Document) -> Duration {
    let options = LayoutOptions::default();
    let started = Instant::now();
    let table = std::hint::black_box(pieces(document, &options));
    let took = started.elapsed();
    assert!(table.len() > 1);
    took
}

/// The piece table of a line of 8 MiB with a unit that is not ASCII in
/// every 64 bytes, one at every mark, takes at most four times what
/// that of an ASCII line of 8 MiB takes. The bound is four times the ASCII line's time, the
/// best of five runs (load only adds time); the other line gets five
/// tries to come in under it. Finding each cut by walking the
/// graphemes from the piece before takes about fifty times as long in
/// release, several hundred in debug.
#[test]
fn the_piece_table_of_a_line_that_is_not_ascii_takes_at_most_4_times_an_ascii_lines() {
    let _timing = timing();
    let ascii = turned_doc(8 * MIB, true);
    let other = turned_doc(8 * MIB, false);
    let options = LayoutOptions::default();
    assert_eq!(pieces(&ascii, &options).len(), 8 * MIB / PIECE_BYTES);
    assert_eq!(pieces(&other, &options).len(), 8 * MIB / PIECE_BYTES);
    let best = (0..5).map(|_| table_time(&ascii)).min().unwrap();
    let bound = best * 4;
    let mut tries = Vec::new();
    for _ in 0..5 {
        let took = table_time(&other);
        tries.push(took);
        if took <= bound {
            break;
        }
    }
    let fastest = *tries.iter().min().unwrap();
    assert!(
        fastest <= bound,
        "the table took {best:?} on the ASCII line and {tries:?} on the other \
         (bound {bound:?})"
    );
}

/// The bytes `work` allocates on this thread.
fn allocated_by<T>(work: impl FnOnce() -> T) -> usize {
    let before = ALLOCATED.with(Cell::get);
    std::hint::black_box(work());
    ALLOCATED.with(Cell::get) - before
}

/// With wrapping off, measuring a piece that is not ASCII allocates
/// less than a quarter of what laying it out does: it is counted, not
/// laid out and its lines dropped. Laying it out allocates its row's
/// runs and a unit per grapheme for the map; a count needs the row's
/// text at most. Both lines: units of the pattern at the marks or not.
#[test]
fn a_chopped_piece_that_is_not_ascii_is_measured_with_under_a_quarter_of_its_layouts_bytes() {
    for (name, document) in [
        ("pattern", line_doc(MIB, false)),
        ("turned", turned_doc(MIB, false)),
    ] {
        for tab_width in [1, 4, 8] {
            let options = LayoutOptions {
                wrap_lines: false,
                tab_width,
                ..LayoutOptions::default()
            };
            let table = pieces(&document, &options);
            for i in [1, table.len() / 2, table.len() - 2] {
                let (d, p, o) = (&document, &table, &options);
                let laid =
                    allocated_by(|| layout_pieces(d, p, 100, o, Glyphs::Unicode, i..i + 1, None));
                let measured =
                    allocated_by(|| heights_pieces(d, p, 100, o, Glyphs::Unicode, i..i + 1));
                assert!(
                    measured * 4 < laid,
                    "{name}, tab width {tab_width}, piece {i}: measuring allocated \
                     {measured} bytes, laying out {laid}"
                );
            }
        }
    }
}

/// The allocations `work` makes on this thread.
fn allocations_by<T>(work: impl FnOnce() -> T) -> usize {
    let before = ALLOCATIONS.with(Cell::get);
    std::hint::black_box(work());
    ALLOCATIONS.with(Cell::get) - before
}

/// Chopped (wrapping off) at `tab_width`: the document, its table and
/// options, for each of the pattern's lines and the turned ones.
fn chopped(ascii: bool, tab_width: usize) -> Vec<(&'static str, Document, LayoutOptions)> {
    let options = LayoutOptions {
        wrap_lines: false,
        tab_width,
        ..LayoutOptions::default()
    };
    vec![
        ("pattern", line_doc(MIB, ascii), options.clone()),
        ("turned", turned_doc(MIB, ascii), options),
    ]
}

/// With wrapping off, measuring a piece that is not ASCII makes fewer
/// than 100 allocations: its row, not one or more per grapheme that is
/// not printable ASCII (about 8 200 when each was joined to the one
/// before it with a `format!`).
#[test]
fn a_chopped_piece_that_is_not_ascii_is_measured_with_fewer_than_100_allocations() {
    for tab_width in [1, 4, 8] {
        for (name, document, options) in chopped(false, tab_width) {
            let table = pieces(&document, &options);
            for i in [1, table.len() / 2, table.len() - 2] {
                let (d, p, o) = (&document, &table, &options);
                let made =
                    allocations_by(|| heights_pieces(d, p, 100, o, Glyphs::Unicode, i..i + 1));
                assert!(
                    made < 100,
                    "{name}, tab width {tab_width}, piece {i}: measuring made {made} allocations"
                );
            }
        }
    }
}

/// With wrapping off, laying out a piece makes fewer than 1.1
/// allocations per grapheme of it, ASCII or not: the row is made
/// directly, not through the wrapper's words, and a grapheme is
/// measured without allocating (about 1.44 per grapheme on the ASCII
/// line and 2.2 on the other before).
#[test]
fn a_chopped_piece_is_laid_out_with_fewer_than_1_1_allocations_per_grapheme() {
    for ascii in [true, false] {
        for tab_width in [1, 4, 8] {
            for (name, document, options) in chopped(ascii, tab_width) {
                let table = pieces(&document, &options);
                for i in [1, table.len() / 2, table.len() - 2] {
                    let piece = table.piece(&document, i).unwrap();
                    let text = &document.text.text()[piece.bytes];
                    let count = pathlamp_text::graphemes(text).count();
                    let (d, p, o) = (&document, &table, &options);
                    let made = allocations_by(|| {
                        layout_pieces(d, p, 100, o, Glyphs::Unicode, i..i + 1, None)
                    });
                    assert!(
                        made * 10 < count * 11,
                        "ascii {ascii}, {name}, tab width {tab_width}, piece {i}: \
                         laying out made {made} allocations for {count} graphemes \
                         ({:.2} each)",
                        made as f64 / count as f64
                    );
                }
            }
        }
    }
}

/// With wrapping off, measuring an entry of a list, a `line` block that
/// is one link, makes fewer than 10 allocations, ASCII or not.
#[test]
fn an_entry_on_one_row_is_measured_with_fewer_than_10_allocations() {
    const ENTRIES: usize = 100;
    let options = LayoutOptions {
        wrap_lines: false,
        ..LayoutOptions::default()
    };
    for ascii in [true, false] {
        // A tab is no part of an entry: a list shows it replaced.
        let line = pattern(ascii).replace('\t', " ");
        let text = format!("{line}\n").repeat(ENTRIES);
        let mut document = Document::from_text("t", TextStore::from_bytes(text.as_bytes()));
        for block in &mut document.blocks {
            let link = Link::new("/a.txt:1".to_owned(), LinkKind::Explicit);
            block
                .spans
                .push(Span::new(SpanKind::Link, block.source, line.as_str()).with_link(link));
        }
        let table = pieces(&document, &options);
        let (d, p, o) = (&document, &table, &options);
        let made = allocations_by(|| heights_pieces(d, p, 40, o, Glyphs::Unicode, 0..ENTRIES));
        assert!(
            made < 10 * ENTRIES,
            "ascii {ascii}: measuring {ENTRIES} entries made {made} allocations"
        );
    }
}
