//! Guards beside `look_alike_line.rs`: one line of JSON that grows or
//! shrinks to many times its length by one change is the same line, and
//! values of the same length keep every other place
//! (typed-place-after-resize, release 2).

use pathlamp_nav::{Stage, re_anchor};
use pathlamp_text::TextStore;

fn moved(old: &str, new: &str, offset: usize) -> (usize, Stage) {
    re_anchor(
        &TextStore::from_bytes(old.as_bytes()),
        &TextStore::from_bytes(new.as_bytes()),
        &[],
        &[],
        offset,
    )
}

/// Records 1, 2 and `more` after them on one line, then a last field.
fn json(more: usize) -> String {
    let records: Vec<String> = (1..=more + 2)
        .map(|n| format!("{{\"id\":{n},\"w\":\"word{n}\"}}"))
        .collect();
    format!("{{\"rows\":[{}],\"last\":true}}\n", records.join(","))
}

#[test]
fn one_line_json_that_grows_or_shrinks_to_many_times_its_length_is_the_same_line() {
    let (short, long) = (json(0), json(500));
    for (old, new) in [(&short, &long), (&long, &short)] {
        for part in ["\"id\":2,", "\"last\""] {
            let offset = old.find(part).unwrap();
            let (found, stage) = moved(old, new, offset);
            assert_eq!(found, new.find(part).unwrap(), "{part}");
            // Before the change the same bytes may be around the place.
            assert!(matches!(stage, Stage::Exact | Stage::Snippet), "{part}");
        }
    }
}

/// The same with the line's start changed, so that it is not found by its
/// snippet.
#[test]
fn also_when_the_change_is_at_the_start_of_the_line() {
    let short = json(0);
    let long = json(0).replacen(
        "{\"rows\"",
        &format!("{{\"new\":\"{}\",\"rows\"", "x".repeat(2000)),
        1,
    );
    for (old, new) in [(&short, &long), (&long, &short)] {
        let part = "\"id\":2,";
        let place = moved(old, new, old.find(part).unwrap());
        assert_eq!(place, (new.find(part).unwrap(), Stage::Snippet));
    }
}

#[test]
fn a_place_between_two_values_of_the_same_length_stays() {
    let old = json(150);
    let new = old
        .replacen("word10\"", "WORD10\"", 1)
        .replacen("word60\"", "WORD60\"", 1);
    let offset = old.find("word40\"").unwrap();
    assert_eq!(moved(&old, &new, offset), (offset, Stage::Exact));
}
