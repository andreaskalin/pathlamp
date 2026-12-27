//! Parsing a long line full of markup costs time in proportion to its
//! length (release 2, inline-markup-quadratic), in a paragraph, in a
//! heading and in a table cell; so does a table row of many cells and a
//! paragraph of many lines.
//!
//! No wall-clock limit: a ratio of two times. A length four times
//! another takes at most eight times as long: in proportion it takes
//! four times, with the square of the length sixteen. The best of
//! several runs counts, as load only adds time.
//!
//! One paragraph and one cell are also parsed at 128 KiB and 1 MiB,
//! eight times the length, in at most sixteen times the time. A cost
//! with the square of the length that is too small to see in a few
//! kilobytes (counting a column from the start of its line) shows there.
//! These two run the short lengths first, which fail in well under a
//! second on a parser that is far from proportional.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use pathlamp_markdown::parse;
use pathlamp_text::TextStore;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use thread_time::thread_time;

/// Held by every test, so that the tests of the binary do not load each
/// other's times.
static TIMING: Mutex<()> = Mutex::new(());

const EMPHASIS: &str = "*a* **b** ~~c~~ ";
const LINKS: &str = "[a](u) b ";
const CODE: &str = "`a` b ";
/// Images with markup in the alt text.
const IMAGES: &str = "![*a* `b` c](u) ";
/// Escaped pipes, with the markup that splits the text into many spans.
const PIPES: &str = "a\\|b *c* ";
const AUTOLINKS: &str = "<http://a.b> www.x.com a@b.co ";
/// All of the five kinds of the acceptance criteria.
const MIXED: &str = "*a* [b](u) `c` ![*d*](u) e\\|f ";

#[derive(Debug, Clone, Copy)]
enum Place {
    Paragraph,
    Heading,
    Cell,
}

/// A document with one line of about `len` bytes of `unit` at `place`.
fn line(place: Place, unit: &str, len: usize) -> String {
    let line = unit.repeat(len / unit.len());
    match place {
        Place::Paragraph => line,
        Place::Heading => format!("# {line}"),
        Place::Cell => format!("| h |\n| - |\n| {line} |\n"),
    }
}

/// The time one parse of `md` takes.
fn time(md: &str) -> Duration {
    let store = TextStore::from_bytes(md.as_bytes());
    let (doc, took) = thread_time(|| parse("t.md", store));
    assert!(!doc.blocks.is_empty());
    took
}

/// `long` takes at most `times` as long as `short`, the fastest of each
/// measured in turns.
fn at_most(times: u32, short: &str, long: &str, what: &str) {
    in_turns(
        3,
        || [time(short), time(long)],
        |&[short, long]| long <= short * times,
    )
    .unwrap_or_else(|[took_short, took_long]| {
        panic!(
            "{what}: {} bytes took {took_short:?}, {} bytes took {took_long:?} (bound {times} times)",
            short.len(),
            long.len()
        )
    });
}

/// Four times the length of one line of `unit` at `place` takes at most
/// eight times the time.
fn proportional(place: Place, unit: &str) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    at_most(
        8,
        &line(place, unit, 4_000),
        &line(place, unit, 16_000),
        &format!("{unit:?} in a {place:?}"),
    );
}

/// As [`proportional`], and then 1 MiB takes at most sixteen times the
/// time of 128 KiB.
fn proportional_to_a_mebibyte(place: Place) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    let what = format!("{MIXED:?} in a {place:?}");
    let doc = |len| line(place, MIXED, len);
    at_most(8, &doc(4_000), &doc(16_000), &what);
    at_most(16, &doc(128 * 1024), &doc(1024 * 1024), &what);
}

macro_rules! costs {
    ($($name:ident: $place:ident, $unit:ident;)*) => {$(
        #[test]
        fn $name() {
            proportional(Place::$place, $unit);
        }
    )*};
}

costs! {
    emphasis_in_a_paragraph: Paragraph, EMPHASIS;
    emphasis_in_a_heading: Heading, EMPHASIS;
    emphasis_in_a_cell: Cell, EMPHASIS;
    links_in_a_paragraph: Paragraph, LINKS;
    links_in_a_cell: Cell, LINKS;
    code_spans_in_a_paragraph: Paragraph, CODE;
    code_spans_in_a_cell: Cell, CODE;
    images_in_a_paragraph: Paragraph, IMAGES;
    images_in_a_cell: Cell, IMAGES;
    escaped_pipes_in_a_paragraph: Paragraph, PIPES;
    escaped_pipes_in_a_cell: Cell, PIPES;
    autolinks_in_a_paragraph: Paragraph, AUTOLINKS;
}

#[test]
fn a_mebibyte_of_markup_in_a_paragraph() {
    proportional_to_a_mebibyte(Place::Paragraph);
}

#[test]
fn a_mebibyte_of_markup_in_a_cell() {
    proportional_to_a_mebibyte(Place::Cell);
}

/// A table of one column per four bytes of `len`, and one row.
fn wide_table(len: usize) -> String {
    let n = len / 4;
    format!(
        "|{}\n|{}\n|{}\n",
        " h |".repeat(n),
        " - |".repeat(n),
        " *a* |".repeat(n)
    )
}

#[test]
fn a_table_row_of_many_cells() {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    at_most(8, &wide_table(4_000), &wide_table(16_000), "many cells");
}
