//! A reload finds every history entry of the file again, each with the
//! top line of its view (release 2, reanchor-repeated-line). What those
//! places have in common, which lines the two texts share, is worked out
//! once per reload and not once per place.
//!
//! The file is 1 MiB of code whose `}` and blank lines repeat thousands
//! of times. It is changed at both ends, so that nearly every place lies
//! between two edits, or on every other line, so that no place has all of
//! its neighbours left.
//!
//! A history holds 1000 entries, but making one entry here copies the
//! open document, 20 ms in this file, so there are only 100. The bound is
//! therefore one on sharing the work: done once per place it takes some
//! 12 s in a debug build. The time of a full history is bounded in
//! `full_history_budget.rs` of pathlamp-nav.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use std::fmt::Write as _;
use std::fs;
use std::time::Duration;
use thread_time::thread_time;

use pathlamp_core::Session;
use serde_json::{Value, json};

/// For the whole reload: reading the file, its document and the places.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(2000)
} else {
    Duration::from_millis(200)
};

const SIZE: usize = 1024 * 1024;

const ENTRIES: usize = 100;

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn code() -> String {
    let mut text = String::new();
    for n in 0.. {
        if text.len() >= SIZE {
            break;
        }
        writeln!(
            text,
            "fn f{n}(x: u32) -> u32 {{\n    if x > 1 {{\n        return g{n}(x);\n    }}\n    x\n}}\n"
        )
        .unwrap();
    }
    text
}

/// The time of a reload from `old` to `new` with `entries` history
/// entries spread over the file, and the last entry's line before and
/// after it.
fn reload(old: &str, new: &str, entries: usize) -> (Duration, u64, u64) {
    let temp = tempfile::tempdir().unwrap();
    let file = fs::canonicalize(temp.path()).unwrap().join("a.rs");
    let path = file.to_str().unwrap();
    fs::write(&file, old).unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": path}));
    let lines = old.lines().count();
    let mut line = 1;
    for n in 1..entries {
        line = n * (lines / entries) + n % 5;
        call(
            &mut session,
            "nav.goto",
            json!({"path": path, "line": line}),
        );
        let top = line.saturating_sub(9).max(1);
        call(
            &mut session,
            "nav.update",
            json!({"line": line, "top_line": top}),
        );
    }
    let history = call(&mut session, "nav.history", json!({}));
    assert_eq!(history["entries"].as_array().unwrap().len(), entries);
    fs::write(&file, new).unwrap();
    let (_, took) = thread_time(|| call(&mut session, "doc.reload", json!({"path": path})));
    let info = call(&mut session, "session.info", json!({}));
    let after = info["location"]["pos"]["line"].as_u64().unwrap();
    (took, line as u64, after)
}

fn within_the_budget(what: &str, old: &str, new: &str) -> (u64, u64) {
    let (short, ..) = reload(old, new, 2);
    // A busy machine can make any one reload slow: the fastest of some
    // counts.
    let mut places = None;
    let round = || {
        let (long, before, after) = reload(old, new, ENTRIES);
        println!("doc.reload, {what}: {short:?} with 2 entries, {long:?} with {ENTRIES}");
        places = Some((before, after));
        [long]
    };
    in_turns(1, round, |&[long]| long < BUDGET)
        .unwrap_or_else(|[long]| panic!("{long:?} for {what}"));
    let (before, after) = places.expect("one round at least");
    (before, after)
}

#[test]
fn a_reload_with_a_history_between_two_edits_stays_within_the_budget() {
    let old = code();
    let new = format!("// one\n// two\n{old}// end\n").replacen("fn f0(", "fn first(", 1);
    let (before, after) = within_the_budget("changed at both ends", &old, &new);
    assert_eq!(after, before + 2, "the place is kept");
}

#[test]
fn a_reload_with_a_history_of_a_rewritten_file_stays_within_the_budget() {
    let old = code();
    let new: String = old
        .lines()
        .enumerate()
        .map(|(n, line)| match n % 2 {
            0 => format!("{line} // {n}\n"),
            _ => format!("{line}\n"),
        })
        .collect();
    within_the_budget("changed on every other line", &old, &new);
}

#[test]
fn a_reload_with_a_history_of_an_unchanged_file_stays_within_the_budget() {
    let old = code();
    let (before, after) = within_the_budget("unchanged", &old, &old);
    assert_eq!(after, before, "the place is kept");
}
