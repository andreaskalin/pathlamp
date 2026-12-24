//! Another record that looks like the one the place was in is not that
//! line, changed: the place is on the same line number, and the stage
//! says that only the number told it (typed-place-after-resize,
//! release 2).

use pathlamp_nav::{Stage, re_anchor};
use pathlamp_text::TextStore;

/// `old` and `new`, and the place on `part` of the old: it goes to the
/// start of line `line` (from 0) of the new, by its number alone.
fn by_number(old: &str, new: &str, part: &str, line: usize) {
    let offset = old.find(part).unwrap();
    let start: usize = new.split_inclusive('\n').take(line).map(str::len).sum();
    let place = re_anchor(
        &TextStore::from_bytes(old.as_bytes()),
        &TextStore::from_bytes(new.as_bytes()),
        &[],
        &[],
        offset,
    );
    assert_eq!(place, (start, Stage::Line), "{part}");
}

#[test]
fn a_record_of_a_rotated_log_is_not_the_same_line() {
    let log = |from: usize| -> String {
        let record = |n: usize| {
            format!(
                "{{\"ts\":\"2026-12-24T07:{:02}:{:02}Z\",\"level\":\"info\",\"id\":{},\
                 \"msg\":\"request handled\"}}\n",
                n / 60,
                n % 60,
                n * 7919 % 100_000
            )
        };
        (from..from + 60).map(record).collect()
    };
    by_number(&log(0), &log(500), "\"id\":50461", 19);
}

#[test]
fn another_item_of_a_task_list_is_not_the_same_line() {
    let old = "- [ ] buy milk\n- [ ] call Bob\n- [ ] sleep\n";
    let new = "- [ ] buy milk\n- [ ] eat\n- [ ] sleep\n";
    by_number(old, new, "Bob", 1);
}

#[test]
fn another_statement_is_not_the_same_line() {
    let old = "a();\nlet a = foo();\nb();\n";
    let new = "a();\nlet b = bar();\nb();\n";
    by_number(old, new, "o();", 1);
}
