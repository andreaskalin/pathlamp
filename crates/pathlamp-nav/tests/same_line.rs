//! Re-anchoring: which line of the new text is the old one, where its
//! text and the bytes right around it do not tell.

use pathlamp_nav::{Stage, re_anchor};
use pathlamp_text::TextStore;
use proptest::prelude::*;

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

// Lines cut to the snippet's length.

#[test]
fn long_lines_with_the_same_start_are_told_apart_by_the_rest() {
    let start = "s".repeat(150);
    let line = |n: usize| format!("{start} {n}\n");
    let old: String = (10..20).map(line).collect();
    // Two more at the top, and the last one changed.
    let new: String = (8..19).map(line).collect::<String>() + "end\n";
    let offset = old.find(&line(15)).unwrap() + 5;
    let expected = new.find(&line(15)).unwrap() + 5;
    assert_eq!(moved(&old, &new, offset), (expected, Stage::Snippet));
}

#[test]
fn a_long_line_changed_past_the_snippet_is_still_found() {
    let start = "s".repeat(150);
    let old = format!("one\n{start} old\ntwo\n");
    let new = format!("zero\none\n{start} new\ntwo\n");
    let offset = old.find('s').unwrap() + 5;
    let expected = new.find('s').unwrap() + 5;
    assert_eq!(moved(&old, &new, offset), (expected, Stage::Snippet));
}

// Line endings and whitespace.

#[test]
fn a_repeated_line_is_found_in_a_text_with_crlf_endings() {
    let old = two_blocks().replace('\n', "\r\n");
    let new = format!("// added\r\n{}", old.replace("tail", "new tail"));
    for (at, _) in old.match_indices('}') {
        let expected = at + "// added\r\n".len();
        assert_eq!(moved(&old, &new, at), (expected, Stage::Snippet));
        // The blank line below it.
        let blank = at + "}\r\n".len();
        let expected = expected + "}\r\n".len();
        assert_eq!(moved(&old, &new, blank), (expected, Stage::Snippet));
    }
}

#[test]
fn a_repeated_line_is_found_when_the_line_endings_or_the_indentation_change() {
    let old = two_blocks();
    let crlf = old.replace('\n', "\r\n");
    let indented = old.replace('\n', "\n    ");
    for new in [crlf, indented] {
        let places = |text: &str| -> Vec<usize> { text.match_indices('}').map(|m| m.0).collect() };
        for (at, expected) in places(&old).into_iter().zip(places(&new)) {
            assert_eq!(moved(&old, &new, at).0, expected, "{new:?}");
        }
    }
}

// Nothing there.

#[test]
fn an_empty_old_or_new_text_gives_the_start() {
    assert_eq!(moved("", "", 0), (0, Stage::Exact));
    assert_eq!(moved("", "}\n\n}\n", 0), (0, Stage::Line));
    for offset in [0, 1, 2, 3, 5] {
        assert_eq!(moved("}\n\n}\n", "", offset), (0, Stage::Line));
    }
}

// Moved, not a twin.

#[test]
fn a_block_that_was_moved_is_followed_also_on_its_repeated_lines() {
    let block = "fn moved() {\n    if x {\n        y();\n    }\n\n    z();\n}\n";
    let rest = two_blocks();
    let old = format!("{block}\n{rest}last\n");
    let new = format!("{rest}{block}\nlast\n");
    let shift = rest.len();
    for (line, _) in block.match_indices('\n') {
        // The end of each line of the block, its blank one included.
        assert_eq!(moved(&old, &new, line).0, line + shift, "offset {line}");
    }
}

#[test]
fn a_line_that_occurs_once_is_followed_when_everything_around_it_was_edited() {
    let old = "one\ntwo\nthe line\nthree\nfour\n";
    let new = "1\n2\n2.5\nthe line\n3\n4\n";
    assert_eq!(
        moved(old, new, old.find("the").unwrap()),
        (new.find("the").unwrap(), Stage::Snippet)
    );
}

#[test]
fn a_line_that_had_a_twin_is_not_followed_without_a_neighbour() {
    let old = "}\none\n}\ntwo\n";
    let new = "1\n2\n3\n}\n4\n";
    assert_eq!(moved(old, new, 0), (0, Stage::Line));
}

#[test]
fn a_blank_line_that_is_gone_goes_to_the_line_above_it() {
    let old = "one\n\ntwo\n";
    let new = "zero\none\ntwo\nthree\n";
    let (found, stage) = moved(old, new, old.find("\ntwo").unwrap());
    assert_eq!(stage, Stage::Snippet);
    assert!((5..=9).contains(&found), "on `one` or right after: {found}");
}

proptest! {
    /// Whatever the two texts are, the result is a valid place in the new
    /// one, and the place itself when the text is the same.
    #[test]
    fn the_place_is_always_valid(
        old in "([}a\u{e9} ]{0,2}(\n|\r\n|\r)?){0,30}",
        new in "([}a\u{e9} ]{0,2}(\n|\r\n|\r)?){0,30}",
        keep in any::<prop::sample::Index>(),
        offset in 0usize..100,
    ) {
        // Half of the old text stays in the new one.
        let cut = (0..=keep.index(old.len() + 1)).rev().find(|&i| old.is_char_boundary(i)).unwrap();
        for new in [new.clone(), format!("{}{new}", &old[..cut]), format!("{new}{}", &old[cut..])] {
            let (found, _) = moved(&old, &new, offset);
            let store = TextStore::from_bytes(new.as_bytes());
            let pos = store.offset_to_pos(found);
            prop_assert!(pos.is_ok(), "{found} in {new:?}");
        }
        let offset = offset.min(old.len());
        if old.is_char_boundary(offset) {
            prop_assert_eq!(moved(&old, &old, offset), (offset, Stage::Exact));
        }
    }
}
