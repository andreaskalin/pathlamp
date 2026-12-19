//! Re-anchoring: which line of the new text is the old one, where its
//! text and the bytes right around it do not tell.

use pathlamp_nav::{Stage, re_anchor};
use pathlamp_text::TextStore;

/// Where `offset` of `old` is in `new`, without headings.
fn moved(old: &str, new: &str, offset: usize) -> (usize, Stage) {
    let store = |text: &str| TextStore::from_bytes(text.as_bytes());
    re_anchor(&store(old), &store(new), &[], &[], offset)
}

// The same bytes around the offset, in another record.

/// Records of the same length that differ only in their first line, 70
/// bytes and two lines above `last`.
fn records(numbers: std::ops::Range<usize>) -> String {
    numbers
        .map(|n| {
            format!(
                "record {n:02}\n{}\n{}\nlast\n{}\n",
                "a".repeat(34),
                "b".repeat(34),
                "c".repeat(70)
            )
        })
        .collect()
}

/// The offset of `last` in record `number`.
fn last_of(text: &str, number: usize) -> usize {
    let record = text.find(&format!("record {number:02}")).unwrap();
    record + text[record..].find("last").unwrap()
}

#[test]
fn a_record_of_the_same_length_inserted_above_does_not_take_the_place() {
    let old = records(10..20);
    let new = records(9..20);
    assert_eq!(
        moved(&old, &new, last_of(&old, 15)),
        (last_of(&new, 15), Stage::Snippet)
    );
}

#[test]
fn a_record_inserted_above_does_not_take_the_place_when_the_end_changes_too() {
    let old = format!("{}the end\n", records(10..20));
    let new = format!("{}another end\n", records(9..20));
    assert_eq!(
        moved(&old, &new, last_of(&old, 18)),
        (last_of(&new, 18), Stage::Snippet)
    );
}
