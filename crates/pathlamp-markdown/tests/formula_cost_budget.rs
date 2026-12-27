//! Parsing a text of dollar signs in any order costs time in proportion to
//! its length (markdown 6, formulas-in-the-model): a dollar sign that opens
//! no formula must not have the text after it read again, nor the paragraph
//! it is in.
//!
//! No wall-clock limit: a ratio of two times. 1 MiB is eight times 128 KiB
//! and takes at most sixteen times as long: in proportion it takes eight
//! times, with the square of the length sixty-four. The best of several
//! rounds in turns counts, as load only adds time. A sixteenth of both
//! lengths goes first: there a parser that is far from proportional fails
//! within seconds.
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

/// About `len` bytes of `pieces` in a random order, the same at each run.
fn shuffled(pieces: &[&str], len: usize) -> String {
    // The generator of Numerical Recipes; its high bits are the good ones.
    let mut state = 20_261_227_u64;
    let mut out = String::with_capacity(len + 8);
    // No line of it is a list, code or a heading.
    out.push('.');
    while out.len() < len {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_013_904_223);
        out.push_str(pieces[(state >> 33) as usize % pieces.len()]);
    }
    out
}

/// The time one parse of `md` takes.
fn time(md: &str) -> Duration {
    let store = TextStore::from_bytes(md.as_bytes());
    let (doc, took) = thread_time(|| parse("t.md", store));
    assert!(!doc.blocks.is_empty());
    took
}

/// Eight times the length of what `doc` gives takes at most sixteen times
/// the time.
fn proportional(what: &str, doc: impl Fn(usize) -> String) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    for long in [1024 * 1024 / 16, 1024 * 1024] {
        let (short, long) = (doc(long / 8), doc(long));
        let fastest = in_turns(
            3,
            || [time(&short), time(&long)],
            |&[short, long]| long <= short * 16,
        );
        let (Ok([took_short, took_long]) | Err([took_short, took_long])) = fastest;
        let took = format!(
            "{what}: {} bytes took {took_short:?}, {} bytes took {took_long:?}",
            short.len(),
            long.len()
        );
        assert!(fastest.is_ok(), "{took} (bound 16 times)");
        println!("{took}");
    }
}

fn repeated(unit: &str) {
    proportional(&format!("{unit:?}"), |len| unit.repeat(len / unit.len()));
}

fn in_any_order(pieces: &[&str]) {
    proportional(&format!("{pieces:?}"), |len| shuffled(pieces, len));
}

#[test]
fn one_line_of_variables() {
    repeated("$A");
}

/// Each dollar sign that is no opening one comes to light only when the one
/// before it is known for none.
#[test]
fn one_line_of_dollar_signs_that_hang_on_the_ones_before() {
    repeated("`$x` a$-b ");
}

#[test]
fn one_line_of_display_marks_that_are_never_closed() {
    repeated("$$x \\$ $ ");
    repeated("$`x ");
}

#[test]
fn one_line_of_formulas() {
    repeated("$x$ ");
}

#[test]
fn one_line_of_dollar_signs_and_letters() {
    in_any_order(&["$", "A", "b", " ", "-"]);
}

#[test]
fn one_line_of_dollar_signs_backticks_and_backslashes() {
    in_any_order(&["$", "$", "$$", "A", "-", " ", "`", "``", "\\"]);
}

#[test]
fn one_paragraph_of_many_lines() {
    in_any_order(&["$", "$", "$$", "A", "-", " ", "`", "\\", "\nb"]);
}

#[test]
fn many_paragraphs() {
    in_any_order(&["$", "$", "$$", "A", "-", " ", "`", "\\", "\nb", "\n\nb"]);
}

#[test]
fn a_table_of_many_rows() {
    let row = "| $A$B `$x` | a$-b $x$ $$ |\n";
    proportional("a table", |len| {
        format!("| h | i |\n|---|---|\n{}", row.repeat(len / row.len()))
    });
}
