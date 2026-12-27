//! Tags of many names on one line take about the time of a tag of one
//! name: the line, which may be a whole file, is gone through once for
//! all of them (story prefix-tags-on-one-line). A question for one exact
//! name is a second measure, so that the one does not become slow.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! (`cargo xtask ci`). There is no count of the bytes gone through, so the
//! times are measured in turns, as the CPU time of the thread.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

mod sym_support;

use std::time::Duration;

use in_turns::in_turns;
use pathlamp_core::Session;
use serde_json::{Value, json};
use sym_support::{Scratch, call, write};
use thread_time::thread_time;

/// The bytes of the line.
const LONG: usize = 2 << 20;

/// How many names there are: as many as are looked at for an answer.
const NAMES: usize = 200;

/// All of them may take this many times the time of one that is asked for
/// in the same way. One pass for all names took up to 3.6 times as long on
/// the lines that are not ASCII, a pass for each name 13 times and more.
const MOST: u32 = 5;

/// All of them may take this many times the time of one exact name.
const MOST_OF_EXACT: u32 = 5;

/// The `n`th name. All are as long, so none is a part of another.
fn name(n: usize) -> String {
    format!("helper{n:03}")
}

/// A project with `one.c`, the file `text`, and a tag at its first line
/// for each of the first `count` names.
fn project(text: &str, count: usize) -> (Scratch, Session) {
    let scratch = Scratch::new("prefix-budget");
    let root = scratch.root();
    write(&root, "one.c", text);
    let tags: String = (0..count)
        .map(|n| format!("{}\tone.c\t1;\"\tf\n", name(n)))
        .collect();
    write(&root, "tags", &tags);
    let session = scratch.session();
    (scratch, session)
}

/// The time to ask for the names that start with `helper`, which are at
/// `columns`, in their order.
fn time(session: &mut Session, columns: &[usize]) -> Duration {
    let params = json!({"name": "helper", "match": "prefix", "limit": NAMES});
    time_of(session, params, columns)
}

/// The time to ask for the first name itself.
fn time_of_exact(session: &mut Session, columns: &[usize]) -> Duration {
    time_of(session, json!({"name": name(0)}), columns)
}

/// The time to ask `sym.search` for `params`, which finds the first names,
/// one at each of `columns`.
fn time_of(session: &mut Session, params: Value, columns: &[usize]) -> Duration {
    let (found, took) = thread_time(|| call(session, "sym.search", params));
    let symbols = found["symbols"].as_array().unwrap();
    let found: Vec<(String, usize)> = symbols
        .iter()
        .map(|symbol| {
            let col = symbol["location"]["pos"]["col"].as_u64().unwrap();
            let name = symbol["name"].as_str().unwrap().to_owned();
            (name, usize::try_from(col).unwrap())
        })
        .collect();
    let expected: Vec<_> = (0..).map(name).zip(columns.iter().copied()).collect();
    assert_eq!(found, expected);
    took
}

/// `word` over and over on one line, with the names after it when they are
/// `there`: the time of the tags of all the names is about that of one.
#[track_caller]
fn assert_about_one(word: &str, there: bool) {
    let mut text = word.repeat(LONG / word.len());
    let mut columns = Vec::new();
    if there {
        let mut column = text.chars().count() + 1;
        for n in 0..NAMES {
            columns.push(column);
            let name = name(n) + " ";
            column += name.len();
            text += &name;
        }
    }
    text.push('\n');
    let (_one, mut one) = project(&text, 1);
    let (_many, mut many) = project(&text, NAMES);
    let of_one = &columns[..columns.len().min(1)];
    let times = in_turns(
        2,
        || {
            [
                time_of_exact(&mut one, of_one),
                time(&mut one, of_one),
                time(&mut many, &columns),
            ]
        },
        |&[exact, one, many]| many < one * MOST && many < exact * MOST_OF_EXACT,
    );
    let case = format!("{word:?}, names there: {there}");
    let said = |[exact, one, many]: [Duration; 3]| {
        format!("{case}: {many:?} for {NAMES} names, {one:?} for one, {exact:?} for an exact one")
    };
    match times {
        Ok(times) => println!("{}", said(times)),
        Err(times) => panic!("{}", said(times)),
    }
}

#[test]
fn many_names_that_a_line_does_not_have_take_the_time_of_one() {
    assert_about_one("xhelper ", false);
}

#[test]
fn many_names_that_a_line_that_is_not_ascii_does_not_have_take_the_time_of_one() {
    assert_about_one("\u{e9}helper ", false);
}

#[test]
fn many_names_at_the_end_of_a_line_take_the_time_of_one() {
    assert_about_one("xhelper ", true);
}

#[test]
fn many_names_at_the_end_of_a_line_that_is_not_ascii_take_the_time_of_one() {
    assert_about_one("\u{e9}helper ", true);
}

/// Each place on the line is the beginning of all the names.
#[test]
fn many_names_whose_beginning_fills_a_line_take_the_time_of_one() {
    assert_about_one("helper ", false);
}

/// Each place on the line has one of the names, inside a longer one.
#[test]
fn many_names_that_a_line_has_inside_longer_ones_take_the_time_of_one() {
    assert_about_one("helper000x ", false);
}
