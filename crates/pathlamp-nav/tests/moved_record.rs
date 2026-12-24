//! Re-anchoring in one-line JSON of which a record was moved: a place in the
//! change after it does not go with that record (typed-place-after-resize,
//! release 2).

use pathlamp_nav::{Stage, re_anchor};
use pathlamp_text::TextStore;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

/// The offset of `part` in `text`.
fn at(text: &str, part: &str) -> usize {
    text.find(part).unwrap()
}

/// Record `n`, longer than two blocks of text that occurs once.
fn record(n: usize) -> String {
    let words: Vec<String> = (0..12)
        .map(|k| format!("{:x}", (n * 7919 + k) * 104_729))
        .collect();
    format!(
        "{{\"id\":{n},\"name\":\"user {n}\",\"text\":\"{}\"}}",
        words.join("-")
    )
}

fn line(records: &[String]) -> String {
    format!("{{\"rows\":[{}]}}\n", records.join(","))
}

/// A hundred records, and the same with record 40 moved to the end and
/// record 41 as `put` says, or removed.
fn moved(put: Option<&str>) -> (String, String) {
    let old: Vec<String> = (0..100).map(record).collect();
    let mut new = old.clone();
    match put {
        Some(put) => put.clone_into(&mut new[41]),
        None => drop(new.remove(41)),
    }
    let last = new.remove(40);
    new.push(last);
    (line(&old), line(&new))
}

/// Where the middle of record 41 goes, and where the change starts: right
/// after record 39, or in what the next one shares with the old record 40.
fn place_in_the_change(put: Option<&str>) -> (usize, std::ops::RangeInclusive<usize>, Stage) {
    let (old, new) = moved(put);
    let offset = at(&old, "\"name\":\"user 41\"") + 60;
    let (found, stage) = re_anchor(&store(&old), &store(&new), &[], &[], offset);
    let start = at(&new, &record(39)) + record(39).len();
    (found, start..=start + ",{\"id\":4".len(), stage)
}

#[test]
fn a_place_in_a_record_replaced_after_a_moved_one_goes_to_the_start_of_the_change() {
    let (found, start, stage) = place_in_the_change(Some("[\"wholly other\"]"));
    assert!(
        start.contains(&found),
        "{found}, the change is at {start:?}"
    );
    assert_eq!(stage, Stage::Snippet);
}

#[test]
fn a_place_in_a_record_removed_after_a_moved_one_goes_to_the_start_of_the_change() {
    let (found, start, stage) = place_in_the_change(None);
    assert!(
        start.contains(&found),
        "{found}, the change is at {start:?}"
    );
    assert_eq!(stage, Stage::Snippet);
}
