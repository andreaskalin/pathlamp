//! The own place of a line (release 2, reanchor-twin-below): a line in
//! common at the top of both texts keeps its number, one at the bottom
//! moves with the end of the text, and a twin elsewhere takes neither by
//! having more lines in common around it.

use pathlamp_nav::re_anchor;
use pathlamp_text::{PosSpec, TextStore};

/// The line (from 1) that `line` of `old` is found at in `new`, after
/// checking that it has the same text.
fn found(old: &[String], new: &[String], line: usize) -> usize {
    let text = |lines: &[String]| TextStore::from_bytes((lines.join("\n") + "\n").as_bytes());
    let (old_text, new_text) = (text(old), text(new));
    let offset = old[..line - 1].iter().map(|l| l.len() + 1).sum();
    let (place, _) = re_anchor(&old_text, &new_text, &[], &[], offset);
    let found = new_text.offset_to_pos(place).unwrap().line;
    assert_eq!(new[found - 1], old[line - 1], "line {found} has the text");
    found
}

fn lines(text: &str) -> Vec<String> {
    text.split('|').map(str::to_owned).collect()
}

/// `count` lines named `name`, no two alike.
fn run(name: &str, count: usize) -> Vec<String> {
    (1..=count).map(|i| format!("{name} {i}")).collect()
}

#[test]
fn a_block_added_above_with_more_of_the_same_lines_does_not_take_the_reader() {
    // The added block also repeats the lines above the reader's block.
    let (before, start) = (run("before", 10), run("start", 6));
    let old = [&before[..], &start, &run("a", 9)].concat();
    let new = [
        &before[..],
        &lines("added"),
        &before,
        &start,
        &run("x", 9),
        &start,
        &run("a", 9),
    ]
    .concat();
    let added = new.len() - old.len();
    for line in 12..=16 {
        assert_eq!(found(&old, &new, line), line + added);
    }
}

#[test]
fn the_end_of_a_block_below_two_changes_is_not_taken_by_a_later_block() {
    // A line is added above the block, and a block with the same end is
    // added below it: that end is common to the bottom of both texts.
    let (body, end) = (run("body", 9), lines("} else {|false|}|tidy|Ok|}"));
    let old = [&lines("top"), &body[..], &end, &run("after", 9)].concat();
    let new = [
        &lines("top|added"),
        &body[..],
        &end,
        &run("other", 9),
        &end,
        &run("after", 9),
    ]
    .concat();
    // The half of the end nearest to the body stays with it.
    assert_eq!(found(&old, &new, 11), 12);
    assert_eq!(found(&old, &new, 12), 13);
    assert_eq!(found(&old, &new, 13), 14);
}

#[test]
fn a_block_moved_from_above_to_below_keeps_its_lines() {
    let (block, rest) = (lines("fn a|x||}|"), lines("fn b|y||}|"));
    let (head, tail) = (run("head", 3), run("tail", 3));
    let old = [&head[..], &block, &rest, &tail].concat();
    let new = [&head[..], &rest, &block, &tail].concat();
    // Not the closing lines: both blocks end with them.
    for line in 4..=6 {
        assert_eq!(found(&old, &new, line), line + 5, "moved down");
        assert_eq!(found(&old, &new, line + 5), line, "stayed in order");
    }
}

#[test]
fn the_first_and_the_last_line_keep_their_place() {
    let old = lines("}|a|b|}");
    let below = [&old[..], &lines("}|x|y|}")].concat();
    assert_eq!((found(&old, &below, 1), found(&old, &below, 4)), (1, 4));
    let above = [&lines("x|}|y"), &old[..]].concat();
    assert_eq!((found(&old, &above, 1), found(&old, &above, 4)), (4, 7));
}

#[test]
fn a_blank_line_in_a_run_of_them_keeps_its_place_beside_a_change() {
    let old = lines("a||||b|c||||d");
    // A blank line more, at the end of the first run.
    let new = lines("a|||||b|c||||d");
    for line in 2..=3 {
        assert_eq!(found(&old, &new, line), line);
    }
    assert_eq!(found(&old, &new, 7), 8);
    // The line right below the run changed.
    let new = lines("a||||x|c||||d");
    for line in [2, 3, 4, 7, 8, 9] {
        assert_eq!(found(&old, &new, line), line);
    }
}

#[test]
fn the_line_right_above_an_added_block_keeps_its_number() {
    // The block ends in the same two lines, so the line above it and the
    // line below it are both beside the last of them too.
    let (before, after) = (run("before", 9), run("after", 9));
    let old = [&before[..], &lines("|#[test]"), &after].concat();
    let new = [&before[..], &lines("|#[test]|fn x|}||#[test]"), &after].concat();
    assert_eq!(found(&old, &new, 10), 10, "the blank line");
    assert_eq!(found(&old, &new, 11), 11, "#[test]");
    assert_eq!(found(&old, &new, 12), 16, "the line below the block");
}

#[test]
fn the_line_right_above_a_removed_block_keeps_its_number() {
    let (before, after) = (run("before", 9), run("after", 9));
    let old = [&before[..], &lines("}||fn x|y|}|"), &after].concat();
    let new = [&before[..], &lines("}|"), &after].concat();
    // The block's own closing lines are gone or these, which is the same.
    for line in [9, 10, 11] {
        assert_eq!(found(&old, &new, line), line);
    }
    assert_eq!(found(&old, &new, 16), 12, "the line below the block");
}

#[test]
fn a_line_in_a_run_of_equal_lines_keeps_its_number_when_the_run_changes_below_it() {
    for text in ["", "}", "- item"] {
        let equal = |count| vec![text.to_owned(); count];
        let old = [&run("before", 3)[..], &equal(12), &run("after", 3)].concat();
        for count in [10, 11, 13, 14, 30] {
            let new = [&run("before", 3)[..], &equal(count), &run("after", 3)].concat();
            // Every line of the run that both texts have.
            for line in 4..=3 + count.min(12) {
                assert_eq!(found(&old, &new, line), line, "{text:?}, {count} of 12");
            }
        }
        // A block added below the run that ends in a run like it.
        let block = [&lines("x|y")[..], &equal(12)].concat();
        let new = [&old[..15], &block, &old[15..]].concat();
        for line in 4..=15 {
            assert_eq!(found(&old, &new, line), line, "{text:?}, a block below");
        }
    }
}

#[test]
fn with_several_changes_a_line_needs_its_neighbour_below_to_keep_its_number() {
    let old = [&run("before", 9)[..], &lines("}|"), &run("after", 9)].concat();
    // A block added below the blank line, and the last line changed.
    let mut new = [&old[..11], &lines("fn x|y|}|"), &old[11..]].concat();
    *new.last_mut().unwrap() = "changed".to_owned();
    assert_eq!(found(&old, &new, 10), 10);
    // Its neighbour below has changed: the twin agrees on both sides.
    assert_eq!(found(&old, &new, 11), 15);
}

#[test]
fn the_end_of_the_text_goes_with_the_last_line() {
    let end = |old: &str, new: &str| {
        let text = |text: &str| TextStore::from_bytes(text.as_bytes());
        re_anchor(&text(old), &text(new), &[], &[], old.len()).0
    };
    assert_eq!(end("a\nb\n", "a\nb\nc\n"), 4, "a line added after it");
    assert_eq!(end("a\nb\n", "x\na\nb\n"), 6, "a line added at the top");
    assert_eq!(end("\n", "}"), 0, "nothing in common");
    assert_eq!(end("a\nb\n", "a\nb"), 3, "only the last ending removed");
}

/// The line that the start of `line` (from 1) of `old` is found at.
fn line_found(old: &str, new: &str, line: usize) -> usize {
    let (old, new) = [old, new]
        .map(|t| TextStore::from_bytes(t.as_bytes()))
        .into();
    let start = old.pos_to_offset(&PosSpec::at_line_col(line, 1)).unwrap();
    let (found, _) = re_anchor(&old, &new, &[], &[], start);
    new.offset_to_pos(found).unwrap().line
}

#[test]
fn a_last_line_without_an_ending_is_in_common_with_one_that_has_it() {
    for end in ["\n", "\r\n"] {
        // Twins on both sides of the last line; more lines, or only the
        // ending, are added after it or taken away again.
        let short = ["", "a", "a", ""].join(end) + "a";
        for added in ["", "b", "a", "\na", "b\na", "a\na\na\na"] {
            let long = format!("{short}{end}{}", added.replace('\n', end));
            for line in 1..=4 {
                assert_eq!(line_found(&short, &long, line), line, "{short:?} {long:?}");
                assert_eq!(line_found(&long, &short, line), line, "{long:?} {short:?}");
            }
        }
    }
}

#[test]
fn an_empty_text_and_a_text_of_one_line_have_their_line_in_common() {
    assert_eq!(line_found("", "\nb\n\n", 1), 1);
    assert_eq!(line_found("\nb\n\n", "", 1), 1);
    assert_eq!(line_found("a", "a\nb\na", 1), 1);
    assert_eq!(line_found("a\nb\na", "a", 1), 1);
}
