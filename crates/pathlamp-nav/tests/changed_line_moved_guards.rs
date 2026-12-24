//! Guards beside `changed_line_moved.rs`: with lines added or removed
//! above, another line that looks like the one the place was in is not
//! taken for it, and a changed line that kept its number is found as
//! before (changed-line-with-new-number, release 2).

mod changed_line_common;

use changed_line_common::{characters, edit};
use pathlamp_nav::{Stage, re_anchor};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn moved(old: &str, new: &str, offset: usize) -> (usize, Stage) {
    re_anchor(
        &TextStore::from_bytes(old.as_bytes()),
        &TextStore::from_bytes(new.as_bytes()),
        &[],
        &[],
        offset,
    )
}

/// The offset line `line` (from 0) of `text` starts at.
fn start_of(text: &str, line: usize) -> usize {
    text.split_inclusive('\n').take(line).map(str::len).sum()
}

/// The place at `offset` of `old` is told by its old line number alone:
/// the start of line `line` (from 0) of `new`.
fn by_number(old: &str, new: &str, offset: usize, line: usize) {
    assert_eq!(moved(old, new, offset), (start_of(new, line), Stage::Line));
}

#[test]
fn a_record_rotated_out_of_a_log_is_not_another_record() {
    let log = |ids: std::ops::Range<usize>| -> String {
        ids.map(|id| {
            format!(
                "{{\"id\":{id},\"level\":\"info\",\"msg\":\"request {} handled\"}}\n",
                id * 7919 % 1000
            )
        })
        .collect()
    };
    let (old, new) = (log(100..160), log(110..170));
    by_number(&old, &new, old.find("\"id\":105").unwrap() + 20, 5);
}

#[test]
fn a_removed_item_is_not_the_similar_one_beside_it() {
    let old = "- [ ] buy milk\n- [ ] call Bob\n- [ ] call Rob\n- [ ] sleep\n";
    let new = "# Today\n\n- [ ] buy milk\n- [ ] call Rob\n- [ ] sleep\n";
    by_number(old, new, old.find("Bob").unwrap(), 1);
}

#[test]
fn a_removed_brace_is_not_another_brace() {
    let old = "fn a() {\n    one();\n}\nfn b() {\n    two();\n}\n";
    let new = "// x\n// y\nfn a() {\n    one();\nfn b() {\n    two();\n}\n";
    by_number(old, new, old.find('}').unwrap(), 2);
}

/// It goes to the line above it that has text, which moved.
#[test]
fn a_removed_blank_line_is_not_another_blank_line() {
    let old = "one();\n\ntwo();\n\nthree();\n";
    let new = "// x\n// y\none();\ntwo();\n\nthree();\n";
    let (found, stage) = moved(old, new, old.find("\ntwo").unwrap());
    assert_eq!(stage, Stage::Snippet);
    assert!(
        (start_of(new, 2)..=start_of(new, 3)).contains(&found),
        "on `one();` or right after it: {found}"
    );
}

#[test]
fn a_line_replaced_by_another_with_lines_added_above_is_not_the_same_line() {
    let old = "one\ntwo\nthe line that was here\nthree\n";
    let new = "zero\none\ntwo\nsomething else altogether\nthree\n";
    by_number(old, new, old.find("was").unwrap(), 2);
}

/// Line `n` of a text whose lines are all different.
fn step(n: usize) -> String {
    format!("Step {n}: look at tank {}.\n", n * 37 % 101)
}

fn found_on_the_changed_word(old: &str, new: &str) {
    let part = "at tank 100.";
    let offset = old.find(part).unwrap();
    let (found, stage) = moved(old, new, offset);
    assert_eq!(found, new.find(part).unwrap());
    assert!(matches!(stage, Stage::Exact | Stage::Snippet), "{stage:?}");
}

#[test]
fn a_changed_line_with_lines_added_below_is_found_as_before() {
    let old: String = (1..=40).map(step).collect();
    let changed = old.replacen("30: look", "30: stare", 1);
    let new = changed.replacen("Step 35", "more\nand more\nStep 35", 1);
    found_on_the_changed_word(&old, &new);
}

#[test]
fn a_changed_line_with_as_many_lines_added_as_removed_above_is_found_as_before() {
    let old: String = (1..=40).map(step).collect();
    let new = old
        .replacen("30: look", "30: stare", 1)
        .replacen(&step(5), "", 1)
        .replacen("Step 20:", "more\nStep 20:", 1);
    found_on_the_changed_word(&old, &new);
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// The line is gone and one that has nothing of it is where it was:
    /// that one is not taken for it.
    #[test]
    fn a_line_unrelated_to_every_old_one_is_never_found_by_its_text(
        edit in edit(),
        length in 10usize..30,
        mine in any::<prop::sample::Index>(),
    ) {
        let (old, new, old_line, _) = edit.texts(&characters(7000, length));
        let line = edit.old[edit.target].trim_end();
        let offset = old_line + line.char_indices().nth(mine.index(line.chars().count())).unwrap().0;
        let (_, stage) = moved(&old, &new, offset);
        prop_assert_eq!(stage, Stage::Line, "{:?} to {:?}", old, new);
    }
}
