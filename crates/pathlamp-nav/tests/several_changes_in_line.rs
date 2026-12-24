//! Re-anchoring in a line that changed in several parts, as one-line JSON
//! does: a place between the first change and the last is found by the
//! text around it, `CONTEXT` bytes on either side, and a place in one of
//! the changes goes to its start (typed-place-after-resize, release 2).

use pathlamp_nav::{Heading, Stage, re_anchor};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// The bytes on either side of a place that re-anchoring compares.
const CONTEXT: usize = 64;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

fn moved(old: &str, new: &str, offset: usize) -> (usize, Stage) {
    re_anchor(&store(old), &store(new), &[], &[], offset)
}

/// The offset of `part` in `text`.
fn at(text: &str, part: &str) -> usize {
    text.find(part).unwrap()
}

/// 150 records on one line after the time `time`, the value of each one
/// in `edits` with that after it.
fn json(time: &str, edits: &[(usize, &str)]) -> String {
    let record = |n: usize| {
        let edit = edits.iter().find(|edit| edit.0 == n).map_or("", |e| e.1);
        format!("{{\"id\":{n},\"w\":\"word{n}{edit}\"}}")
    };
    let records: Vec<String> = (1..=150).map(record).collect();
    format!("{{\"at\":\"{time}\",\"rows\":[{}]}}\n", records.join(","))
}

/// Each of `parts` of `old` is found at the same text of `new`.
fn found(old: &str, new: &str, parts: &[&str]) {
    for part in parts {
        let place = moved(old, new, at(old, part));
        assert_eq!(place, (at(new, part), Stage::Snippet), "{part}");
    }
}

const BETWEEN: [&str; 3] = ["word20\"", "word40\"", "word55\""];

#[test]
fn a_place_between_two_longer_values_keeps_its_text() {
    let old = json("10:01", &[]);
    let new = json("10:01", &[(10, "xx"), (60, "yy")]);
    found(&old, &new, &BETWEEN);
}

#[test]
fn a_place_between_two_shorter_values_keeps_its_text() {
    let old = json("10:01", &[(10, "xx"), (60, "yy")]);
    let new = json("10:01", &[]);
    found(&old, &new, &BETWEEN);
}

#[test]
fn a_place_between_a_changed_time_and_a_changed_value_keeps_its_text() {
    let old = json("10:01", &[]);
    let new = json("10:02:33", &[(10, "xx"), (60, "yy")]);
    found(&old, &new, &BETWEEN);
}

/// The text around the place is in every record: the one nearest to where
/// the place would be is taken.
#[test]
fn of_repeated_texts_between_two_changes_the_nearest_is_taken() {
    let record = format!("{{\"w\":\"{}\"}},", "abcdefghij".repeat(10));
    // The line's start stays, so the line is known by it.
    let line = |time: &str, last: &str| {
        let head = "h".repeat(200);
        let records = record.repeat(40);
        format!("{{\"head\":\"{head}\",\"at\":\"{time}\",\"rows\":[{records}{{}}],\"n\":{last}}}\n")
    };
    for (times, lasts) in [
        (("10:01", "10:01:22"), ("9", "10000")),
        (("10:01:22", "10:01"), ("10000", "9")),
    ] {
        let (old, new) = (line(times.0, lasts.0), line(times.1, lasts.1));
        for n in [5, 20, 35] {
            let within = n * record.len() + 50;
            let offset = at(&old, "[") + within;
            assert!(within > CONTEXT);
            assert_eq!(
                moved(&old, &new, offset),
                (at(&new, "[") + within, Stage::Snippet),
                "{times:?}, record {n}"
            );
        }
    }
}

/// The value the place is on is changed too: the start of that change, as
/// in a line with one change, and not the heading, which can be far away.
#[test]
fn a_place_in_one_of_several_changes_goes_to_the_start_of_that_change() {
    let old = json("10:01", &[]);
    let new = json("10:01", &[(10, "xx"), (60, "yy")]).replace("\"word40\"", "\"other\"");
    let heading = |text: &str| Heading {
        slug: "rows".to_owned(),
        offset: at(text, "\"rows\""),
    };
    let place = re_anchor(
        &store(&old),
        &store(&new),
        &[heading(&old)],
        &[heading(&new)],
        at(&old, "word40\"") + 3,
    );
    assert_eq!(place, (at(&new, "other\""), Stage::Snippet));
}

/// Little is common to the two lines from their start or from their end.
#[test]
fn a_place_between_a_time_first_and_a_total_last_keeps_its_text() {
    let line = |time: &str, total: &str| {
        let rows = json("", &[]);
        format!(
            "{{\"at\":\"{time}\",\"file\":{},\"total\":{total}}}\n",
            rows.trim_end()
        )
    };
    let (old, new) = (line("10:01", "150"), line("11:22:33", "9"));
    found(&old, &new, &BETWEEN);
}

/// Record `n`, longer than a snippet and than [`CONTEXT`], with `value`.
fn record(n: usize, value: &str) -> String {
    let filler = "some words that every record has, ".repeat(3);
    format!("{{\"id\":{n},\"value\":\"{value}\",\"text\":\"{filler}\",\"end\":{n}}}")
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Two or more records of a line changed: a place in a record that
    /// is not changed and is beside none that is keeps its character.
    /// The first record stays, so the line is known by its start.
    #[test]
    fn a_place_in_an_unchanged_record_keeps_its_character(
        count in 8usize..40,
        changes in prop::collection::btree_map(
            1usize..40,
            prop::sample::select(vec!["", "v", "VALUE", "a much longer value"]),
            2..6,
        ),
        mine: prop::sample::Index,
        within: prop::sample::Index,
    ) {
        prop_assume!(changes.keys().all(|&n| n < count));
        let clear: Vec<usize> = (0..count)
            .filter(|&n| changes.keys().all(|&changed| changed.abs_diff(n) > 1))
            .collect();
        prop_assume!(!clear.is_empty());
        let mine = clear[mine.index(clear.len())];
        let line = |new: bool| {
            let value = |n| changes.get(&n).filter(|_| new).map_or("value", |v| v);
            let records: Vec<String> = (0..count).map(|n| record(n, value(n))).collect();
            format!("[{}]\n", records.join(","))
        };
        let (old, new) = (line(false), line(true));
        let start = format!("{{\"id\":{mine},");
        let within = within.index(record(mine, "value").len());
        let (found, stage) = moved(&old, &new, at(&old, &start) + within);
        prop_assert_eq!(found, at(&new, &start) + within);
        prop_assert!(matches!(stage, Stage::Exact | Stage::Snippet));
    }
}
