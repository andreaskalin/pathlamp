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

// An equal line that is another old line's own, between two edits.

fn filler(count: usize) -> String {
    (1..=count).map(|n| format!("filler {n}\n")).collect()
}

/// Two blocks with a lone `}` before a blank line, far apart.
fn two_blocks() -> String {
    format!(
        "top\nalpha();\n}}\n\nomega();\n{}beta();\n}}\n\ntail\nend\n",
        filler(30)
    )
}

fn changed_at_both_ends(text: &str) -> String {
    text.replacen("top\n", "new top\n", 1)
        .replacen("\nend\n", "\nnew end\n", 1)
}

#[test]
fn a_removed_line_does_not_go_to_the_equal_line_of_another_block() {
    let old = two_blocks();
    let new = changed_at_both_ends(&old).replacen("alpha();\n}\n", "alpha();\n", 1);
    let (found, stage) = moved(&old, &new, old.find('}').unwrap());
    assert_eq!(
        (found, stage),
        (new.find("\nomega").unwrap(), Stage::Line),
        "its old line number, between its neighbours"
    );
}

#[test]
fn a_line_whose_next_line_changed_does_not_go_to_the_equal_line_of_another_block() {
    // The second `}` has both its neighbours in common with the first.
    let old = two_blocks().replace("beta();", "alpha();");
    let new = changed_at_both_ends(&old).replacen("}\n\nomega", "}\nadded();\nomega", 1);
    let brace = |text: &str| text.find('}').unwrap();
    assert_eq!(
        moved(&old, &new, brace(&old)),
        (brace(&new), Stage::Snippet)
    );
}
