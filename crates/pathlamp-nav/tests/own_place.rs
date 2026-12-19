//! The own place of a line (release 2, reanchor-twin-below): a line in
//! common at the top of both texts keeps its number, one at the bottom
//! moves with the end of the text, and a twin elsewhere takes neither by
//! having more lines in common around it.

use pathlamp_nav::re_anchor;
use pathlamp_text::TextStore;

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
