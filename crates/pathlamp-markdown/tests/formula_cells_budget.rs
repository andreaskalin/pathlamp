//! A table row of very many cells with formulas is read for these in time in
//! proportion to its length (markdown 6, formulas-in-the-model): the start of
//! the line is not looked for again at each cell.
//!
//! No wall-clock limit: eight times the length takes at most sixteen times as
//! long. The best of several rounds in turns counts.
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
use std::time::Duration;
use thread_time::thread_time;

/// What a cell starts with that can mean something at the start of a line.
const STARTS: [&str; 5] = ["[^", "[", "```", "~~~", "a"];

/// The time one parse of a table takes whose body has `rows` rows of `cells`
/// cells, each `start` and a formula.
fn time(start: &str, rows: usize, cells: usize) -> Duration {
    let head = "|a".repeat(cells);
    let line = "|-".repeat(cells);
    let row = format!("|{start}$x$").repeat(cells);
    let md = format!("{head}|\n{line}|\n{}", format!("{row}|\n").repeat(rows));
    let store = TextStore::from_bytes(md.as_bytes());
    let (doc, took) = thread_time(|| parse("t.md", store));
    assert_eq!(doc.blocks[0].rows.len(), rows + 1);
    took
}

/// `long` takes at most sixteen times as long as `short`, an eighth of it.
fn proportional(what: &str, short: impl Fn() -> Duration, long: impl Fn() -> Duration) {
    let fastest = in_turns(3, || [short(), long()], |&[short, long]| long <= short * 16);
    let (Ok([short, long]) | Err([short, long])) = fastest;
    let took = format!("{what}: an eighth took {short:?}, all of it {long:?}");
    assert!(fastest.is_ok(), "{took} (bound 16 times)");
    println!("{took}");
}

/// Both in one test, so that neither loads the times of the other.
#[test]
fn rows_of_many_cells() {
    const CELLS: usize = 12_000;
    for start in STARTS {
        let one_row = |cells| time(start, 1, cells);
        let what = format!("one row of {start:?}");
        proportional(&what, || one_row(CELLS / 8), || one_row(CELLS));
        let rows = |rows| time(start, rows, 6);
        let what = format!("many rows of {start:?}");
        proportional(&what, || rows(CELLS / 48), || rows(CELLS / 6));
    }
}
