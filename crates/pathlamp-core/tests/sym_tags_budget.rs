//! Many tags of one name that name one place in different ways take about
//! the time of one: the line, which may be a whole file, is gone through
//! once for the name (story tags-that-name-one-place).
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! (`cargo xtask ci`). There is no count of the bytes gone through, so the
//! two are measured in turns, as the CPU time of the thread.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

mod sym_support;

use std::time::Duration;

use in_turns::in_turns;
use pathlamp_core::Session;
use serde_json::json;
use sym_support::{Scratch, call, write};
use thread_time::thread_time;

/// The bytes of the line.
const LONG: usize = 2 << 20;

/// How many tags there are: as many as are looked at for a name.
const TAGS: usize = 200;

/// All of them may take this many times the time of one: they are still
/// that many paths to look at.
const MOST: u32 = 3;

/// A project with `one.c`, the file `text`, and `count` tags for `helper`
/// at its first line, no two alike: the path is another one for each, and
/// the kind changes.
fn project(text: &str, count: usize) -> (Scratch, Session) {
    let scratch = Scratch::new("tags-budget");
    let root = scratch.root();
    write(&root, "one.c", text);
    write(&root, "sub/none.c", "");
    let tags: String = (0..count)
        .map(|n| {
            let path = match n % 2 {
                0 => "./".repeat(n / 2),
                _ => "sub/../".repeat(n / 2 + 1),
            };
            let kind = ["f", "m", "c", "v", "d"][n % 5];
            format!("helper\t{path}one.c\t1;\"\t{kind}\n")
        })
        .collect();
    write(&root, "tags", &tags);
    let session = scratch.session();
    (scratch, session)
}

/// The time to ask for `helper`, whose places are at `columns`.
fn time(session: &mut Session, columns: &[usize]) -> Duration {
    let (found, took) = thread_time(|| call(session, "sym.search", json!({"name": "helper"})));
    let symbols = found["symbols"].as_array().unwrap();
    let found = symbols.iter().map(|symbol| {
        let col = symbol["location"]["pos"]["col"].as_u64().unwrap();
        usize::try_from(col).unwrap()
    });
    assert_eq!(found.collect::<Vec<_>>(), columns);
    took
}

/// `word` over and over, then `end`, on one line: the time of many tags
/// for `helper` in it is about that of one.
#[track_caller]
fn assert_about_one(word: &str, end: &str) {
    let filled = word.repeat(LONG / word.len());
    let columns: Vec<usize> = end
        .find("helper")
        .map(|at| filled.chars().count() + at + 1)
        .into_iter()
        .collect();
    let text = filled + end + "\n";
    let (_one, mut one) = project(&text, 1);
    let (_many, mut many) = project(&text, TAGS);
    let times = in_turns(
        2,
        || [time(&mut one, &columns), time(&mut many, &columns)],
        |&[one, many]| many < one * MOST,
    );
    let [one, many] = times.unwrap_or_else(|[one, many]| {
        panic!("{word:?} and {end:?}: {many:?} for {TAGS} tags, {one:?} for one")
    });
    println!("{word:?} and {end:?}: {many:?} for {TAGS} tags, {one:?} for one");
}

#[test]
fn many_tags_for_a_line_without_the_name_take_the_time_of_one() {
    assert_about_one("xhelper ", "");
}

#[test]
fn many_tags_for_a_line_that_is_not_ascii_without_the_name_take_the_time_of_one() {
    assert_about_one("\u{e9}helper ", "");
}

#[test]
fn many_tags_for_a_name_at_the_end_of_a_line_take_the_time_of_one() {
    assert_about_one("xhelper ", "helper");
}

#[test]
fn many_tags_for_a_name_at_the_end_of_a_line_that_is_not_ascii_take_the_time_of_one() {
    assert_about_one("\u{e9}helper ", "helper");
}
