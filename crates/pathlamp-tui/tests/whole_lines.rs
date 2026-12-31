//! A selection made by lines is taken, to copy and to send, as the whole
//! lines of the source that its rows show (release 5,
//! send-takes-whole-lines; `docs/decisions.md`, P130). What `V` marks
//! stays what `sel.get` says at `range` and `text`; what is taken is at
//! `taken`, when it is something else. In the record view a row is a
//! field's: its whole value is taken. One by characters is taken as
//! marked, and a formatted view keeps to its rows. The send key is in
//! `whole_lines_send.rs`.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use pathlamp_tui::{Event, EventLoop, Size};
use proptest::prelude::*;
use serde_json::{Value, json};

/// Four rows at 40 columns, the second line of [`TEXT`].
const LONG: &str = "one two three four five six seven eight nine ten eleven twelve \
thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty";

fn text() -> String {
    format!("first\n{LONG}\nthird\nfourth\n")
}

/// Selects by rows from the row of layout line `from` to that of `to`,
/// as `V` and the cursor's motions do.
fn rows(view: &mut EventLoop, from: usize, to: usize) {
    ok(view, "sel.clear", json!({}));
    ok(view, "view.column", json!({ "enabled": false }));
    ok(view, "view.cursor", json!({ "index": from }));
    ok(view, "sel.start", json!({ "mode": "line" }));
    ok(view, "view.cursor", json!({ "index": to }));
}

/// What `y` copies of the selection.
fn yanked(view: &mut EventLoop) -> String {
    ok(view, "sel.yank", json!({ "target": "selection" }));
    copied().pop().expect("copied")
}

fn got(view: &mut EventLoop) -> Value {
    ok(view, "sel.get", json!({}))
}

/// The text a send would deliver.
fn send_text(view: &mut EventLoop) -> String {
    let params = json!({ "target": "zellij", "pane": "terminal_4", "dry": true });
    ok(view, "user.send", params)["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn y_on_any_row_of_a_wrapped_line_copies_the_whole_line_once() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    let whole = format!("{LONG}\n");
    for row in [1, 2, 4] {
        rows(&mut view, row, row);
        assert_ne!(selected(&mut view).unwrap(), whole, "row {row} marks a row");
        assert_eq!(yanked(&mut view), whole, "row {row}");
    }
}

#[test]
fn y_on_several_rows_copies_whole_lines_and_none_twice() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    rows(&mut view, 5, 5);
    assert_eq!(
        selected(&mut view).unwrap(),
        "third\n",
        "the long line has four rows"
    );
    rows(&mut view, 1, 3);
    assert_eq!(yanked(&mut view), format!("{LONG}\n"));
    rows(&mut view, 3, 5);
    assert_eq!(yanked(&mut view), format!("{LONG}\nthird\n"));
    rows(&mut view, 5, 3);
    assert_eq!(yanked(&mut view), format!("{LONG}\nthird\n"));
    rows(&mut view, 0, 2);
    assert_eq!(yanked(&mut view), format!("first\n{LONG}\n"));
}

#[test]
fn where_nothing_wraps_what_is_copied_is_what_is_marked() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 200, 20);
    rows(&mut view, 1, 2);
    let marked = selected(&mut view).unwrap();
    assert_eq!(marked, format!("{LONG}\nthird\n"));
    assert!(
        got(&mut view).get("taken").is_none(),
        "nothing else is taken"
    );
    assert_eq!(yanked(&mut view), marked);
}

#[test]
fn chopped_long_lines_are_taken_whole_as_before() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    toggle(&mut view, "view.wrap");
    rows(&mut view, 1, 1);
    assert_eq!(yanked(&mut view), format!("{LONG}\n"));
}

#[test]
fn a_selection_by_characters_or_by_a_drag_is_copied_as_marked() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    // All of the first row of the long line, by characters.
    rows(&mut view, 1, 1);
    let row = selected(&mut view).unwrap();
    set(&mut view, 6, 6 + row.len());
    assert!(got(&mut view).get("taken").is_none());
    assert_eq!(yanked(&mut view), row);
    ok(&mut view, "view.column", json!({ "enabled": false }));
    drag(&mut view, (2, 2), (8, 3));
    let marked = selected(&mut view).unwrap();
    assert!(!marked.contains(LONG), "{marked}");
    assert!(got(&mut view).get("taken").is_none());
    assert_eq!(yanked(&mut view), marked);
}

#[test]
fn sel_get_says_what_is_marked_and_what_is_taken() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    rows(&mut view, 2, 2);
    let got = got(&mut view);
    assert_ne!(got["range"]["start"]["offset"], json!(6), "{got}");
    assert!(LONG.contains(got["text"].as_str().unwrap()), "{got}");
    let end = 6 + LONG.len() + 1;
    assert_eq!(
        got["taken"],
        json!({
            "range": {
                "start": { "offset": 6, "line": 2, "col": 1 },
                "end": { "offset": end, "line": 3, "col": 1 },
            },
            "text": format!("{LONG}\n"),
        })
    );
}

#[test]
fn user_send_renders_the_whole_line_and_its_number() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    rows(&mut view, 3, 3);
    let sent = send_text(&mut view);
    assert!(sent.contains(&format!("\n\n{LONG}\n\n")), "{sent}");
    assert!(sent.ends_with("doc.txt:2"), "{sent}");
}

#[test]
fn a_crlf_file_and_a_last_line_without_an_end() {
    let file = format!("first\r\n{LONG}\r\n{LONG}");
    let (mut view, _dir) = selecting(&file, "doc.txt", 40, 20);
    rows(&mut view, 2, 2);
    assert_eq!(yanked(&mut view), format!("{LONG}\r\n"));
    rows(&mut view, 6, 6);
    assert_eq!(yanked(&mut view), LONG);
}

#[test]
fn double_width_characters_are_taken_with_their_line() {
    let wide = "日本語の文章です".repeat(8);
    let (mut view, _dir) = selecting(&format!("a\n{wide}\nb\n"), "doc.txt", 40, 20);
    rows(&mut view, 2, 2);
    assert_eq!(yanked(&mut view), format!("{wide}\n"));
}

#[test]
fn a_line_laid_out_in_pieces_is_taken_whole() {
    let line = "word ".repeat(6000);
    let (mut view, _dir) = selecting(&format!("a\n{line}\nb\n"), "doc.txt", 40, 20);
    rows(&mut view, 300, 300);
    assert_eq!(yanked(&mut view), format!("{line}\n"));
}

#[test]
fn a_markdown_item_is_taken_with_its_marker_and_blocks_with_what_is_between() {
    let file = format!("# Title\n\n- {LONG}\n\n{LONG}\n");
    let (mut view, _dir) = selecting(&file, "doc.md", 40, 30);
    rows(&mut view, 0, 0);
    let title = yanked(&mut view);
    assert_eq!(title, "# Title\n");
    // From a row inside the item to one inside the paragraph.
    let item = file.find("- ").unwrap();
    let paragraph = file.rfind(LONG).unwrap();
    ok(&mut view, "view.column", json!({ "enabled": false }));
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "row", "direction": "next" }),
    );
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "row", "direction": "next" }),
    );
    assert_eq!(yanked(&mut view), file[item..item + LONG.len() + 3]);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    ok(&mut view, "view.cursor", json!({ "line": 5 }));
    assert_eq!(yanked(&mut view), file[item..], "to {paragraph}");
}

#[test]
fn a_joined_paragraph_is_taken_with_every_source_line_its_row_shows() {
    let file = "alpha beta\ngamma delta\nepsilon\n";
    let (mut view, _dir) = selecting(file, "doc.md", 16, 20);
    rows(&mut view, 0, 0);
    assert!(
        selected(&mut view).unwrap().contains('\n'),
        "a row of two lines"
    );
    assert_eq!(yanked(&mut view), "alpha beta\ngamma delta\n");
}

/// A viewer on the record view of a CSV row whose second field takes
/// several rows at 20 columns.
fn record() -> (EventLoop, tempfile::TempDir) {
    let csv = "k,v,w\na,one two three four five six seven,z\n";
    let (mut view, dir) = selecting(csv, "doc.csv", 20, 20);
    ok(&mut view, "view.cursor", json!({ "line": 2 }));
    ok(&mut view, "view.record", json!({}));
    ok(&mut view, "view.column", json!({ "enabled": true }));
    (view, dir)
}

/// `V` on the record line `down` lines below the first.
fn field_rows(view: &mut EventLoop, down: usize) {
    for _ in 0..down {
        key(view, "j");
    }
    key(view, "V");
}

#[test]
fn a_row_of_the_record_view_is_taken_as_the_whole_value_it_is_on() {
    const VALUE: &str = "one two three four five six seven";
    for down in [1, 2] {
        let (mut view, _dir) = record();
        field_rows(&mut view, down);
        let got = got(&mut view);
        let row = got["text"].as_str().unwrap();
        assert!(VALUE.contains(row) && row != VALUE, "a row: {got}");
        assert_eq!(got["taken"]["text"], VALUE, "{got}");
        assert_eq!(yanked(&mut view), VALUE, "row {down}");
    }
}

#[test]
fn the_fields_marked_are_taken_one_per_line() {
    let (mut view, _dir) = record();
    field_rows(&mut view, 0);
    assert_eq!(selected(&mut view).unwrap(), "a");
    assert!(got(&mut view).get("taken").is_none(), "nothing wraps there");
    key(&mut view, "j");
    assert_eq!(yanked(&mut view), "a\none two three four five six seven");
}

#[test]
fn a_formatted_view_keeps_to_its_rows() {
    let (mut view, _dir) = selecting("{\"a\":1,\"b\":2,\"c\":3}\n", "doc.json", 40, 20);
    ok(&mut view, "view.format", json!({ "enabled": true }));
    rows(&mut view, 2, 2);
    let marked = selected(&mut view).unwrap();
    assert!(!marked.contains("\"a\""), "{marked}");
    assert!(got(&mut view).get("taken").is_none());
    assert_eq!(yanked(&mut view), marked);
}

// A triple click selects a line as `V` does (P48), but the last line end
// is left out of what is taken, so that a command pasted into a shell does
// not run by itself; a double click and a drag are by characters.

/// `count` clicks on `at`, after a pause.
fn clicks(view: &mut EventLoop, at: Cell, count: usize) {
    let clock = view.front_end_mut();
    clock.advance_clock(MULTI_CLICK_INTERVAL * 2);
    for _ in 0..count {
        click(view, at.0, at.1);
    }
}

/// Two clicks on `from`, then a press there that is moved to `to`.
fn triple_drag(view: &mut EventLoop, from: Cell, to: Cell) {
    clicks(view, from, 2);
    drag(view, from, to);
}

/// [`text`] at 40 columns, and the cell of the second row of [`LONG`].
fn clicked() -> (EventLoop, tempfile::TempDir, Cell, String) {
    let (mut view, dir) = selecting(&text(), "doc.txt", 40, 20);
    rows(&mut view, 2, 2);
    let row = selected(&mut view).unwrap();
    ok(&mut view, "sel.clear", json!({}));
    ok(&mut view, "view.column", json!({ "enabled": false }));
    let at = cell_of(&mut view, &row[..8], 2);
    (view, dir, at, row)
}

#[test]
fn a_triple_click_marks_the_row_and_takes_the_whole_line() {
    let (mut view, _dir, at, row) = clicked();
    clicks(&mut view, at, 3);
    assert_eq!(selected(&mut view).unwrap(), row, "marked as before");
    assert_eq!(got(&mut view)["taken"]["text"], LONG);
    assert_eq!(
        got(&mut view)["taken"]["range"]["end"]["offset"],
        json!(6 + LONG.len())
    );
    let sent = send_text(&mut view);
    assert!(sent.contains(&format!("\n\n{LONG}\n\n")), "{sent}");
    assert_eq!(yanked(&mut view), LONG);
}

#[test]
fn a_triple_click_after_a_double_click_on_a_row_of_one_word_takes_the_line() {
    let word = "x".repeat(100);
    let (mut view, _dir) = selecting(&format!("{word}\n"), "doc.txt", 40, 20);
    let at = cell_of(&mut view, "xxxx", 2);
    clicks(&mut view, at, 3);
    assert_eq!(yanked(&mut view), word);
}

#[test]
fn a_double_click_and_a_drag_are_taken_as_marked() {
    let (mut view, _dir, at, _) = clicked();
    clicks(&mut view, at, 2);
    assert!(got(&mut view).get("taken").is_none(), "a double click");
    ok(&mut view, "sel.clear", json!({}));
    view.front_end_mut().advance_clock(MULTI_CLICK_INTERVAL * 2);
    drag(&mut view, at, (at.0 + 9, at.1 + 1));
    assert!(got(&mut view).get("taken").is_none(), "a drag");
    // Nor is a drag long after a double click the third click.
    ok(&mut view, "sel.clear", json!({}));
    clicks(&mut view, at, 2);
    view.front_end_mut().advance_clock(MULTI_CLICK_INTERVAL * 2);
    drag(&mut view, at, (at.0 + 9, at.1));
    assert!(got(&mut view).get("taken").is_none(), "a later drag");
}

#[test]
fn a_triple_click_dragged_on_marks_rows_and_takes_whole_lines() {
    let (mut view, _dir, at, row) = clicked();
    let below = (at.0 + 3, at.1 + 3);
    triple_drag(&mut view, at, below);
    let marked = selected(&mut view).unwrap();
    assert!(
        marked.starts_with(&row) && marked.ends_with("third"),
        "{marked:?}"
    );
    assert_eq!(yanked(&mut view), format!("{LONG}\nthird"));
    // Upward too, and a drag after it is by characters again.
    ok(&mut view, "sel.clear", json!({}));
    triple_drag(&mut view, at, (at.0, at.1 - 2));
    assert_eq!(yanked(&mut view), format!("first\n{LONG}"));
    ok(&mut view, "sel.clear", json!({}));
    drag(&mut view, at, below);
    assert!(got(&mut view).get("taken").is_none());
}

#[test]
fn a_triple_click_dragged_on_in_the_cursor_mode_takes_whole_lines() {
    let (mut view, _dir, at, _) = clicked();
    ok(&mut view, "view.column", json!({ "enabled": true }));
    triple_drag(&mut view, at, (at.0, at.1 + 3));
    assert_eq!(yanked(&mut view), format!("{LONG}\nthird"));
}

#[test]
fn a_triple_click_extended_by_a_motion_still_leaves_the_line_end_out() {
    let (mut view, _dir, at, _) = clicked();
    ok(&mut view, "view.column", json!({ "enabled": true }));
    clicks(&mut view, at, 3);
    for _ in 0..3 {
        ok(
            &mut view,
            "view.goto",
            json!({ "target": "row", "direction": "next" }),
        );
    }
    assert_eq!(yanked(&mut view), format!("{LONG}\nthird"));
}

#[test]
fn a_resize_after_a_triple_click_does_not_bring_the_line_end_back() {
    for width in [25, 200] {
        let (mut view, _dir, at, _) = clicked();
        clicks(&mut view, at, 3);
        let size = Size { width, height: 20 };
        view.sender().send(Event::Resize(size)).unwrap();
        view.turn().unwrap();
        assert_eq!(yanked(&mut view), LONG, "{width} columns");
    }
}

#[test]
fn v_on_what_a_triple_click_selected_keeps_the_line_end() {
    let (mut view, _dir, at, _) = clicked();
    clicks(&mut view, at, 3);
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    assert_eq!(yanked(&mut view), format!("{LONG}\n"));
}

#[test]
fn a_triple_click_in_a_crlf_file_leaves_both_bytes_of_the_line_end_out() {
    let file = format!("first\r\n{LONG}\r\nthird\r\n");
    let (mut view, _dir) = selecting(&file, "doc.txt", 40, 20);
    let at = cell_of(&mut view, "one two", 2);
    clicks(&mut view, at, 3);
    assert_eq!(yanked(&mut view), LONG);
}

#[test]
fn a_triple_click_copies_the_whole_line_when_a_release_copies() {
    let (mut view, _dir, at, row) = clicked();
    copy_on_select(&mut view, true);
    clicks(&mut view, at, 3);
    assert_eq!(copied().last().unwrap(), LONG);
    assert_eq!(selected(&mut view).unwrap(), row, "it stays marked");
    assert_eq!(got(&mut view)["taken"]["text"], LONG);
}

#[test]
fn sel_set_by_lines_marks_the_range_and_takes_its_lines() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    let range = json!({ "start": { "offset": 10 }, "end": { "offset": 14 } });
    ok(
        &mut view,
        "sel.set",
        json!({ "range": range, "mode": "line" }),
    );
    assert_eq!(selected(&mut view).unwrap(), LONG[4..8]);
    assert_eq!(yanked(&mut view), LONG);
    ok(&mut view, "sel.set", json!({ "range": range }));
    assert_eq!(yanked(&mut view), LONG[4..8]);
}

#[test]
fn v_over_the_frame_of_a_code_block_takes_the_lines_of_the_source_between() {
    let file = "Intro.\n\n```rust\nfn main() {}\n```\n\nAfter.\n";
    let (mut view, _dir) = selecting(file, "doc.md", 40, 20);
    let shown = screen(&mut view);
    let top = shown.iter().position(|row| row.starts_with('┌')).unwrap() - 1;
    // From the line above the block to the frame's top, and to the code.
    rows(&mut view, 0, top);
    assert_eq!(yanked(&mut view), "Intro.\n\n```rust\n");
    rows(&mut view, top + 1, 0);
    assert_eq!(yanked(&mut view), "Intro.\n\n```rust\nfn main() {}\n");
}

#[test]
fn v_over_a_blank_row_of_the_layout_takes_no_line_for_it() {
    let file = "# One\ntext\n# Two\n";
    let (mut view, _dir) = selecting(file, "doc.md", 40, 20);
    let shown = screen(&mut view);
    let text = shown.iter().position(|row| row == "text").unwrap() - 1;
    let spacer = text + 1;
    assert_eq!(shown[spacer + 1], "", "{shown:?}");
    rows(&mut view, spacer, spacer);
    assert!(
        dispatch(&mut view, "sel.get", json!({})).is_err(),
        "a spacer alone selects nothing"
    );
    rows(&mut view, text, spacer);
    assert_eq!(yanked(&mut view), "text\n");
}

#[test]
fn v_on_a_row_of_a_results_list_takes_its_whole_line() {
    let file = format!("first\n{LONG}\nthird\n");
    let (mut view, _dir) = selecting(&file, "doc.txt", 40, 20);
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": "seven" }),
    );
    let listed = ok(&mut view, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let whole = listed.lines().find(|line| line.contains(LONG)).unwrap();
    let shown = screen(&mut view);
    let second = shown.iter().position(|row| row.contains("seven")).unwrap() - 1;
    rows(&mut view, second, second);
    let marked = selected(&mut view).unwrap();
    assert!(marked.len() < LONG.len(), "a row: {marked:?}");
    assert_eq!(yanked(&mut view).trim_end(), whole);
}

#[test]
fn v_on_a_row_of_a_table_row_whose_cells_wrap_takes_its_source_line() {
    let row = format!("| a | {LONG} |");
    let file = format!("| k | v |\n|---|---|\n{row}\n| b | c |\n");
    let (mut view, _dir) = selecting(&file, "doc.md", 40, 20);
    let shown = screen(&mut view);
    let second = shown.iter().position(|row| row.contains("seven")).unwrap() - 1;
    rows(&mut view, second, second);
    let marked = selected(&mut view).unwrap();
    assert!(marked.len() < LONG.len(), "a row: {marked:?}");
    assert_eq!(yanked(&mut view), format!("{row}\n"));
}

#[test]
fn a_resize_between_marking_and_copying_takes_the_whole_line_still() {
    for width in [25, 200] {
        let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
        rows(&mut view, 3, 3);
        let size = Size { width, height: 20 };
        view.sender().send(Event::Resize(size)).unwrap();
        view.turn().unwrap();
        assert_eq!(yanked(&mut view), format!("{LONG}\n"), "{width} columns");
    }
}

#[test]
fn v_after_sel_set_by_lines_takes_the_characters_marked() {
    let (mut view, _dir) = selecting(&text(), "doc.txt", 40, 20);
    let range = json!({ "start": { "offset": 10 }, "end": { "offset": 14 } });
    ok(
        &mut view,
        "sel.set",
        json!({ "range": range, "mode": "line" }),
    );
    ok(&mut view, "sel.start", json!({ "mode": "char" }));
    assert!(got(&mut view).get("taken").is_none());
    assert_eq!(yanked(&mut view), LONG[4..8]);
}

/// A line of words, some of double width, some long enough to wrap.
fn line() -> impl Strategy<Value = String> {
    let word = prop_oneof![
        "[a-z]{1,9}",
        Just("日本".to_owned()),
        Just("**b**".to_owned()),
        Just("é\t".to_owned()),
    ];
    let marker = prop::sample::select(&["", "", "- ", "> ", "# ", "|"][..]);
    (marker, prop::collection::vec(word, 0..14))
        .prop_map(|(marker, words)| format!("{marker}{}", words.join(" ")))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn what_is_taken_is_a_run_of_whole_lines_that_holds_what_is_marked(
        lines in prop::collection::vec(line(), 1..8),
        crlf in any::<bool>(),
        ended in any::<bool>(),
        markdown in any::<bool>(),
        width in 8..60u16,
        from in 0..40usize,
        to in 0..40usize,
    ) {
        let end = if crlf { "\r\n" } else { "\n" };
        let mut file = lines.join(end);
        if ended {
            file.push_str(end);
        }
        let name = if markdown { "doc.md" } else { "doc.txt" };
        let (mut view, _dir) = selecting(&file, name, width, 12);
        if dispatch(&mut view, "view.cursor", json!({ "index": from })).is_err()
            || dispatch(&mut view, "sel.start", json!({ "mode": "line" })).is_err()
        {
            return Ok(());
        }
        let _ = dispatch(&mut view, "view.cursor", json!({ "index": to }));
        let Ok(got) = dispatch(&mut view, "sel.get", json!({})) else {
            return Ok(());
        };
        let taken = got.get("taken").unwrap_or(&got).clone();
        let offset = |of: &Value, at: &str| {
            usize::try_from(of["range"][at]["offset"].as_u64().unwrap()).unwrap()
        };
        let (start, stop) = (offset(&taken, "start"), offset(&taken, "end"));
        let bytes = file.as_bytes();
        prop_assert!(start == 0 || bytes[start - 1] == b'\n', "{got}");
        prop_assert!(stop == file.len() || bytes[stop - 1] == b'\n', "{got}");
        prop_assert!(start <= offset(&got, "start") && offset(&got, "end") <= stop, "{got}");
        // No line is taken that nothing marked is on.
        prop_assert!(!file[start..offset(&got, "start")].contains('\n'), "{got}");
        let after = &file[offset(&got, "end")..stop];
        prop_assert!(!after.trim_end_matches(['\r', '\n']).contains('\n'), "{got}");
        prop_assert_eq!(taken["text"].as_str().unwrap(), &file[start..stop]);
        prop_assert_eq!(yanked(&mut view), &file[start..stop]);
    }
}
