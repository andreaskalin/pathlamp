//! A step to the next or previous heading or block with nowhere to go
//! moves neither the cursor nor the top (release 2,
//! heading-step-at-last-line), also from a later row of a line that
//! takes several. `view.goto` says "at the last one it does nothing"
//! (`docs/commands.md`).
//!
//! The viewer is 30 columns by 10 rows: the breadcrumbs bar, 8 rows of
//! document and the status line. The status line is left out of every
//! comparison.

mod mouse_common;

use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 30,
    height: 10,
};

/// The rows of document the screen holds.
const DOCUMENT: u64 = 8;

fn words(n: usize) -> String {
    "word ".repeat(n)
}

/// A viewer on `text` as `name`, formatted or as written.
fn open(name: &str, text: &str, format: bool) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewing_file(name, text, SIZE, false);
    ok(
        &mut view,
        "config.set",
        json!({"name": "format.auto", "value": "never"}),
    );
    if format {
        ok(&mut view, "view.format", json!({"enabled": true}));
    }
    wait_for_outline(&mut view);
    (view, tmp)
}

/// A code file's definitions arrive by a job.
fn wait_for_outline(view: &mut EventLoop) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while ok(view, "doc.outline", json!({}))["complete"] != true {
        assert!(Instant::now() < deadline, "the outline never completed");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn cursor_at(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

fn cursor_row(view: &mut EventLoop) -> u64 {
    cursor_at(view)["index"].as_u64().unwrap()
}

#[derive(Debug, PartialEq)]
struct Place {
    top: u64,
    cursor: Value,
    rows: Vec<String>,
}

fn place(view: &mut EventLoop) -> Place {
    let mut rows = screen(view);
    rows.pop();
    Place {
        top: top(view),
        cursor: cursor_at(view),
        rows,
    }
}

/// The document's last layout row.
fn last_row(view: &mut EventLoop) -> u64 {
    ok(view, "view.goto", json!({"target": "line"}));
    cursor_row(view)
}

/// The first layout row of source line `line`.
fn row_of_line(view: &mut EventLoop, line: usize) -> u64 {
    ok(view, "view.goto", json!({"target": "line", "value": line}));
    cursor_row(view)
}

/// Puts the cursor on layout row `row`, from the top.
fn go_to_row(view: &mut EventLoop, row: u64) {
    ok(view, "view.goto", json!({"target": "top"}));
    ok(view, "view.scroll", json!({"unit": "line", "count": row}));
    assert_eq!(cursor_row(view), row, "the premise: on row {row}");
}

fn goto(view: &mut EventLoop, target: &str, direction: &str, count: i64) {
    ok(
        view,
        "view.goto",
        json!({"target": target, "direction": direction, "count": count}),
    );
}

/// From every row of `rows` the step leaves the place as it is.
fn stays(
    view: &mut EventLoop,
    rows: std::ops::RangeInclusive<u64>,
    target: &str,
    direction: &str,
    count: i64,
) {
    for row in rows {
        go_to_row(view, row);
        let before = place(view);
        goto(view, target, direction, count);
        assert_eq!(
            place(view),
            before,
            "{target} {direction} {count} from row {row}"
        );
    }
}

/// Code: a long comment, two definitions, a long comment.
fn code() -> String {
    format!(
        "// {}\nfn one() {{}}\n\nfn two() {{}}\n// {}\n",
        words(20),
        words(20)
    )
}

/// JSON whose first and last values take several rows.
fn json_long_ends() -> String {
    format!("{{\"a\":\"{}\",\"z\":\"{}\"}}\n", words(20), words(20))
}

/// Twenty keys on one line.
fn json_keys() -> String {
    let items: Vec<String> = (0..20).map(|n| format!("\"k{n}\":{n}")).collect();
    format!("{{{}}}\n", items.join(","))
}

/// Text and JSON Lines have no headings at all.
fn plain() -> String {
    format!("{}\n\nmiddle\n{}\n", words(20), words(30))
}

fn jsonl() -> String {
    (0..3)
        .map(|n| format!("{{\"n{n}\":{n},\"b\":\"{}\"}}\n", words(15)))
        .collect()
}

fn several_rows(first: u64, last: u64) {
    assert!(last > first + 1, "the premise: rows {first}..={last}");
}

#[test]
fn a_next_heading_after_the_last_definition_of_code_stays() {
    let (mut view, _tmp) = open("a.rs", &code(), false);
    let (from, last) = (row_of_line(&mut view, 5), last_row(&mut view));
    several_rows(from, last);
    stays(&mut view, from..=last, "heading", "next", 1);
}

#[test]
fn a_previous_heading_before_the_first_definition_of_code_stays() {
    let (mut view, _tmp) = open("a.rs", &code(), false);
    let second = row_of_line(&mut view, 2);
    several_rows(0, second - 1);
    stays(&mut view, 0..=second - 1, "heading", "prev", 1);
}

#[test]
fn a_heading_step_in_text_stays_on_every_row() {
    let (mut view, _tmp) = open("a.txt", &plain(), false);
    let last = last_row(&mut view);
    stays(&mut view, 0..=last, "heading", "next", 1);
    stays(&mut view, 0..=last, "heading", "prev", 1);
}

#[test]
fn a_next_heading_at_the_last_key_of_formatted_json_stays() {
    let (mut view, _tmp) = open("a.json", &json_keys(), true);
    let last = last_row(&mut view);
    // The last key's row and the closing brace's.
    stays(&mut view, last - 1..=last, "heading", "next", 1);
}

#[test]
fn a_next_heading_in_a_long_last_value_of_formatted_json_stays() {
    let (mut view, _tmp) = open("a.json", &json_long_ends(), true);
    let last = last_row(&mut view);
    // The last key's first row is where its step from above goes.
    go_to_row(&mut view, 1);
    goto(&mut view, "heading", "next", 1);
    let key = cursor_row(&mut view);
    several_rows(key, last);
    stays(&mut view, key..=last, "heading", "next", 1);
}

#[test]
fn a_previous_heading_in_a_long_first_value_of_formatted_json_stays() {
    let (mut view, _tmp) = open("a.json", &json_long_ends(), true);
    go_to_row(&mut view, 0);
    goto(&mut view, "heading", "next", 1);
    let second = cursor_row(&mut view);
    // Row 0 is the brace; the first key's rows follow it.
    several_rows(1, second - 1);
    stays(&mut view, 0..=second - 1, "heading", "prev", 1);
}

#[test]
fn a_next_heading_on_a_later_row_of_one_line_of_json_stays() {
    let (mut view, _tmp) = open("a.json", &json_keys(), false);
    let last = last_row(&mut view);
    several_rows(0, last);
    stays(&mut view, last..=last, "heading", "next", 1);

    let (mut view, _tmp) = open("a.json", &json_long_ends(), false);
    let last = last_row(&mut view);
    // Above the last key's row there is a next heading, on the same line.
    go_to_row(&mut view, 0);
    goto(&mut view, "heading", "next", 1);
    let key = cursor_row(&mut view);
    several_rows(key, last);
    stays(&mut view, key..=last, "heading", "next", 1);
}

#[test]
fn a_heading_step_in_json_lines_stays_on_every_row() {
    for format in [false, true] {
        let (mut view, _tmp) = open("a.jsonl", &jsonl(), format);
        let last = last_row(&mut view);
        stays(&mut view, 0..=last, "heading", "next", 1);
        stays(&mut view, 0..=last, "heading", "prev", 1);
    }
}

#[test]
fn a_heading_step_of_more_than_one_or_of_none_with_nowhere_to_go_stays() {
    let (mut view, _tmp) = open("a.rs", &code(), false);
    let (from, last) = (row_of_line(&mut view, 5), last_row(&mut view));
    let second = row_of_line(&mut view, 2);
    stays(&mut view, from..=last, "heading", "next", 100);
    stays(&mut view, 0..=second - 1, "heading", "prev", 100);
    stays(&mut view, from..=last, "heading", "next", 0);
    stays(&mut view, from..=last, "heading", "prev", 0);
}

/// The cursor mode's column stays too.
#[test]
fn a_step_with_nowhere_to_go_leaves_the_column_cursor_where_it_is() {
    let (mut view, _tmp) = open("a.rs", &code(), false);
    let last = last_row(&mut view);
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(&mut view, "view.cursor", json!({"line": 5, "col": 70}));
    assert!(cursor_row(&mut view) > last - 3, "the premise: a later row");
    let before = place(&mut view);
    goto(&mut view, "heading", "next", 1);
    assert_eq!(place(&mut view), before);
}

/// `j` in the contents pane is `view.goto target=heading`.
#[test]
fn j_in_the_contents_pane_at_the_last_entry_stays() {
    let (mut view, _tmp) = open("a.rs", &code(), false);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    let last = last_row(&mut view);
    ok(&mut view, "pane.focus", json!({"name": "toc"}));
    assert_eq!(focus(&mut view), "toc");
    let before = place(&mut view);
    assert_eq!(cursor_row(&mut view), last);
    key(&mut view, "j");
    assert_eq!(place(&mut view), before);
}

/// Definitions with comments of any length around them; with `code` off,
/// the same lines as text, which has no headings.
fn any_text(lines: &[(bool, usize)]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(n, &(definition, len))| {
            if definition {
                format!("fn f{n}() {{}} // {}\n", words(len))
            } else {
                format!("// {}\n", words(len))
            }
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// A step goes the way asked for, or not at all: the next one never
    /// lands above, the previous one never below, and where the cursor
    /// stays the screen does.
    #[test]
    fn a_step_goes_the_way_asked_or_nowhere(
        lines in prop::collection::vec((any::<bool>(), 0usize..25), 1..6),
        code in any::<bool>(),
        row in any::<prop::sample::Index>(),
        heading in any::<bool>(),
        next in any::<bool>(),
        count in 1i64..5,
    ) {
        let name = if code { "a.rs" } else { "a.txt" };
        let (mut view, _tmp) = open(name, &any_text(&lines), false);
        let last = last_row(&mut view);
        let row = row.index(usize::try_from(last).unwrap() + 1) as u64;
        go_to_row(&mut view, row);
        let before = place(&mut view);
        let target = if heading { "heading" } else { "block" };
        let direction = if next { "next" } else { "prev" };
        goto(&mut view, target, direction, count);
        let after = cursor_row(&mut view);
        if after == row {
            prop_assert_eq!(place(&mut view), before);
        } else {
            prop_assert_eq!(after > row, next, "{} from {} to {}", direction, row, after);
        }
    }
}

// Guards: right already.

#[test]
fn a_block_step_with_nowhere_to_go_stays() {
    for (name, text, format) in [
        ("a.rs", code(), false),
        ("a.txt", plain(), false),
        ("a.json", json_long_ends(), true),
        ("a.json", json_long_ends(), false),
        ("a.jsonl", jsonl(), false),
    ] {
        let lines = text.lines().count();
        let (mut view, _tmp) = open(name, &text, format);
        let last = last_row(&mut view);
        // Formatted, the last block of one line of JSON is its last row.
        let from = if format {
            last
        } else {
            row_of_line(&mut view, lines)
        };
        stays(&mut view, from..=last, "block", "next", 1);
        stays(&mut view, from..=last, "block", "next", 100);
        stays(&mut view, 0..=0, "block", "prev", 1);
    }
}

#[test]
fn a_step_with_nowhere_to_go_in_markdown_stays() {
    let text = format!("{}\n\n# One\n\n{}\n", words(20), words(30));
    let (mut view, _tmp) = open("a.md", &text, false);
    let (from, last) = (row_of_line(&mut view, 5), last_row(&mut view));
    several_rows(from, last);
    for target in ["heading", "block"] {
        stays(&mut view, from..=last, target, "next", 1);
        stays(&mut view, from..=last, target, "next", 100);
        stays(&mut view, 0..=0, target, "prev", 1);
    }
    let heading = row_of_line(&mut view, 3);
    stays(&mut view, 0..=heading - 1, "heading", "prev", 1);
}

/// A count larger than what is left goes as far as there is.
#[test]
fn a_count_past_the_end_goes_to_the_last_one() {
    for direction in ["next", "prev"] {
        let (mut view, _tmp) = open("a.rs", &code(), false);
        let last = last_row(&mut view);
        let from = if direction == "next" { 0 } else { last };
        go_to_row(&mut view, from);
        goto(&mut view, "heading", direction, 100);
        let line = if direction == "next" { 4 } else { 2 };
        assert_eq!(cursor_at(&mut view)["line"], json!(line), "{direction}");
    }
}

/// The story's second case, met by list-cursor-by-entry: `j` after `end`
/// on a name longer than the screen, in a wrapped directory.
#[test]
fn j_after_end_in_a_wrapped_directory_keeps_the_cursor_on_the_screen() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "x\n").unwrap();
    std::fs::write(dir.path().join("z".repeat(200)), "x\n").unwrap();
    for pane in [false, true] {
        let shown = if pane {
            dir.path().join("a.txt")
        } else {
            dir.path().to_path_buf()
        };
        let mut view = viewing_path(&shown, SIZE, false);
        if pane {
            ok(&mut view, "pane.toggle", json!({"name": "dir"}));
            ok(&mut view, "pane.focus", json!({"name": "dir"}));
        }
        ok(&mut view, "view.wrap", json!({}));
        for press in ["end", "j", "j"] {
            key(&mut view, press);
            let (from, row) = (top(&mut view), cursor_row(&mut view));
            assert!(
                (from..from + DOCUMENT).contains(&row),
                "pane {pane}, {press}: row {row}, top {from}"
            );
        }
    }
}
