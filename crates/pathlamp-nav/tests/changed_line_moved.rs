//! A line whose text changed, with lines added or removed above it in the
//! same edit, is that line still: a place in it keeps its character where
//! the text around it is unchanged, and goes to the start of the change
//! where it is in it (changed-line-with-new-number, release 2).

mod changed_line_common;

use changed_line_common::{characters, edit};
use pathlamp_nav::{Heading, Stage, re_anchor};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

/// The offset of `part` in `text`, where it is once.
fn at(text: &str, part: &str) -> usize {
    assert_eq!(text.matches(part).count(), 1, "the fixture: {part:?}");
    text.find(part).unwrap()
}

/// Each place of `old` in `places`, a part of the old text and the one of
/// the new that it is to be found at, is found there and by the text.
fn found(old: &str, new: &str, places: &[(&str, &str)]) {
    for (from, to) in places {
        let place = re_anchor(&store(old), &store(new), &[], &[], at(old, from));
        assert_eq!(place, (at(new, to), Stage::Snippet), "{from:?} to {to:?}");
    }
}

// Code.

const CODE: &str = "\
use std::fmt;

/// The price of all of them.
fn total(price: u32, count: u32) -> u32 {
    price * count
}

fn main() {
    println!(\"{}\", total(2, 3));
}
";

#[test]
fn a_function_is_renamed_and_an_import_added() {
    let new = CODE
        .replacen("use std::fmt;\n", "use std::fmt;\nuse std::io;\n", 1)
        .replacen("fn total(", "fn sum(", 1);
    found(
        CODE,
        &new,
        &[
            ("fn total", "fn sum"),
            ("count: u32", "count: u32"),
            (") -> u32", ") -> u32"),
            // In the name that was replaced: the start of the change.
            ("tal(price", "sum(price"),
        ],
    );
}

// Text under a heading.

#[test]
fn a_word_is_changed_and_a_heading_put_in_above() {
    let old = "# Notes\n\nThe first paragraph stays as it is.\n\n\
               The parser reads the whole file before it starts.\n\n\
               The last one stays too.\n";
    let new = old
        .replacen("The parser", "## Reading\n\nThe parser", 1)
        .replacen("whole", "entire", 1);
    let title = |text: &str| Heading {
        slug: "notes".to_owned(),
        offset: at(text, "# Notes"),
    };
    for (from, to) in [
        ("parser", "parser"),
        ("file before", "file before"),
        ("hole file", "entire"),
    ] {
        let place = re_anchor(
            &store(old),
            &store(&new),
            &[title(old)],
            &[title(&new)],
            at(old, from),
        );
        assert_eq!(place, (at(&new, to), Stage::Snippet), "{from}");
    }
}

// Where the lines are added or removed.

/// Line `n` of [`steps`].
fn step(n: usize) -> String {
    let what = [
        "open the valve",
        "read the gauge",
        "note the time",
        "close the lid",
    ];
    format!("Step {n}: {} of tank {}.\n", what[n % 4], n * 37 % 101)
}

/// Forty numbered steps, all different.
fn steps() -> String {
    (1..=40).map(step).collect()
}

/// [`steps`] with one word of step 30 changed.
fn step_30_changed(text: &str) -> String {
    let line = step(30);
    text.replacen(&line, &line.replace("note", "remember"), 1)
}

/// The places looked at in step 30: before the change, in it and after it.
const IN_STEP_30: [(&str, &str); 3] = [
    ("Step 30:", "Step 30:"),
    ("ote the time of tank 100", "remember the time of tank 100"),
    ("tank 100.", "tank 100."),
];

const ADDED: &str = "A new line about pumps.\nAnd one about hoses.\nThen a third.\n";

fn added_before(text: &str, part: &str, lines: &str) -> String {
    text.replacen(part, &format!("{lines}{part}"), 1)
}

#[test]
fn lines_added_right_above_the_changed_line() {
    let old = steps();
    let new = added_before(&step_30_changed(&old), "Step 30:", ADDED);
    found(&old, &new, &IN_STEP_30);
}

#[test]
fn lines_added_far_above_the_changed_line() {
    let old = steps();
    let new = added_before(&step_30_changed(&old), "Step 4:", ADDED);
    found(&old, &new, &IN_STEP_30);
}

#[test]
fn lines_added_at_the_top() {
    let old = steps();
    let new = format!("{ADDED}{}", step_30_changed(&old));
    found(&old, &new, &IN_STEP_30);
}

#[test]
fn lines_added_above_the_first_line_which_changed() {
    let old = steps();
    let line = step(1);
    let new = old.replacen(&line, &line.replace("read", "watch"), 1);
    let new = format!("{ADDED}{new}");
    found(
        &old,
        &new,
        &[
            ("Step 1:", "Step 1:"),
            ("gauge of tank 37.", "gauge of tank 37."),
        ],
    );
}

#[test]
fn lines_added_above_the_last_line_which_changed_and_has_no_ending() {
    let old = steps();
    let old = old.trim_end();
    let new = old.replacen("open the valve of tank 66", "shut the valve of tank 66", 1);
    let new = format!("{ADDED}{new}");
    found(old, &new, &[("valve of tank 66.", "valve of tank 66.")]);
}

#[test]
fn lines_removed_above_the_changed_line() {
    let old = steps();
    let removed: String = (10..14).map(step).collect();
    let new = step_30_changed(&old).replacen(&removed, "", 1);
    found(&old, &new, &IN_STEP_30);
}

#[test]
fn lines_added_above_and_more_of_them_below() {
    let old = steps();
    let new = added_before(&step_30_changed(&old), "Step 12:", ADDED);
    let below: String = (1..=7).map(|n| format!("Appendix {n}.\n")).collect();
    let new = added_before(&new, "Step 35:", &below);
    found(&old, &new, &IN_STEP_30);
}

// One record on each line.

/// A record with words of its own.
fn record(id: usize, level: &str) -> String {
    let words = [
        "disk", "queue", "socket", "cache", "index", "lease", "shard",
    ];
    let (one, other) = (words[id % 7], words[id * 3 % 7]);
    format!(
        "{{\"id\":{id},\"level\":\"{level}\",\"msg\":\"{one} {id} waits for {other} {}\"}}\n",
        id * 7919 % 1000
    )
}

fn log(ids: impl IntoIterator<Item = usize>, changed: &[usize]) -> String {
    ids.into_iter()
        .map(|id| {
            let level = if changed.contains(&id) {
                "warning"
            } else {
                "info"
            };
            record(id, level)
        })
        .collect()
}

#[test]
fn a_record_is_changed_and_records_are_added_above_it() {
    let old = log(10..40, &[]);
    let new = log((1..4).chain(10..40), &[25]);
    found(
        &old,
        &new,
        &[
            ("\"id\":25,", "\"id\":25,"),
            ("25 waits for", "25 waits for"),
            ("info\",\"msg\":\"index 25", "warning\",\"msg\":\"index 25"),
        ],
    );
}

#[test]
fn a_record_is_changed_and_records_are_removed_above_it() {
    let old = log(10..40, &[]);
    let new = log((10..40).filter(|&id| id != 12 && id != 13), &[25]);
    found(
        &old,
        &new,
        &[
            ("\"id\":25,", "\"id\":25,"),
            ("25 waits for", "25 waits for"),
        ],
    );
}

/// The line with the old number is a new one that looks like the old line,
/// and the line that was changed holds all of it.
#[test]
fn a_new_line_that_looks_alike_does_not_take_the_place_by_having_its_number() {
    let old = "## Friday\n\n- [ ] send the invoice to Bob\n\n## Monday\n";
    let new = "## Friday\n\n- [ ] send the invoice to Rob\n\
               - [ ] send the invoice to Bob today\n\n## Monday\n";
    found(
        old,
        new,
        &[("send", "send the invoice to Bob"), ("Bob", "Bob today")],
    );
}

// Several changed lines beside each other.

const SIZES: &str = "\
//! Sizes.

use crate::cells::Cells;

fn size(cells: &Cells) -> Size {
    let width = cells.columns * cells.cell_width;
    let height = cells.rows * cells.cell_height;
    let depth = cells.layers * cells.cell_depth;
    Size { width, height, depth }
}
";

/// [`SIZES`] with the three lines that compute a side changed.
fn sizes_changed() -> String {
    SIZES
        .replacen("cell_width;", "cell_width + LEFT;", 1)
        .replacen("cell_height;", "cell_height + TOP;", 1)
        .replacen("cell_depth;", "cell_depth + FRONT;", 1)
}

const IN_SIZES: [(&str, &str); 6] = [
    ("let width", "let width"),
    ("columns", "columns"),
    ("let height", "let height"),
    ("rows", "rows"),
    ("let depth", "let depth"),
    ("layers", "layers"),
];

#[test]
fn each_of_several_changed_lines_keeps_its_places_with_a_line_added_above() {
    let new = sizes_changed().replacen("use crate", "use std::fmt;\nuse crate", 1);
    found(SIZES, &new, &IN_SIZES);
}

#[test]
fn each_of_several_changed_lines_keeps_its_places_with_two_lines_added_above() {
    let new = sizes_changed().replacen("use crate", "use std::fmt;\nuse std::io;\nuse crate", 1);
    found(SIZES, &new, &IN_SIZES);
}

#[test]
fn each_of_several_changed_lines_keeps_its_places_with_a_line_removed_above() {
    let new = sizes_changed().replacen("//! Sizes.\n\n", "//! Sizes.\n", 1);
    found(SIZES, &new, &IN_SIZES);
}

#[test]
fn each_of_several_changed_records_keeps_its_places_with_a_record_added_above() {
    let old = log(10..40, &[]);
    let new = log([1].into_iter().chain(10..40), &[24, 25, 26]);
    found(
        &old,
        &new,
        &[
            ("24 waits for", "24 waits for"),
            ("25 waits for", "25 waits for"),
            ("26 waits for", "26 waits for"),
        ],
    );
}

// Any such edit.

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// One word of a line changed: a place in the rest of the line is at
    /// the same character of the same line.
    #[test]
    fn a_place_in_an_unchanged_part_of_a_changed_line_keeps_its_character(
        edit in edit(),
        from in any::<prop::sample::Index>(),
        length in 1usize..5,
        other in 0usize..6,
        mine in any::<prop::sample::Index>(),
    ) {
        let line: Vec<char> = edit.old[edit.target].trim_end().chars().collect();
        let from = from.index(line.len());
        let to = (from + length).min(line.len());
        let word = characters(7000, other);
        let changed: String = line[..from].iter().copied()
            .chain(word.chars())
            .chain(line[to..].iter().copied())
            .collect();
        let kept: Vec<char> = line[..from].iter().chain(&line[to..]).copied().collect();
        let kept = kept[mine.index(kept.len())];
        let (old, new, old_line, new_line) = edit.texts(&changed);
        let offset = old_line + old[old_line..].find(kept).unwrap();
        let (found, stage) = re_anchor(&store(&old), &store(&new), &[], &[], offset);
        let expected = new_line + changed.find(kept).unwrap();
        prop_assert_eq!(found, expected, "{:?} to {:?}", old, new);
        prop_assert!(matches!(stage, Stage::Exact | Stage::Snippet), "{stage:?}");
    }
}
