//! A wide table inside a list, a quote or an alert, scrolled sideways,
//! keeps the container's prefix and its whole first column with its bar
//! in place; the other columns scroll beside them, to the table's end.
//!
//! The oracle: a scrolled table is laid out at its natural widths
//! whatever the width, so in a container whose prefix is `p` cells wide
//! it looks, at every offset, like the same table outside a container
//! on a screen `p` cells narrower, after the prefix.
//!
//! The viewer is 40 columns by 20 rows: the breadcrumbs bar, 18 rows of
//! document and the status line.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::json;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 20;

/// Every cell of the first column is as wide as the column, so that each
/// cell cut from it takes text with it.
const TABLE: [&str; 4] = [
    "| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |",
    "|---|---|---|---|---|",
    "| row1-aaaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |",
    "| row2-aaaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |",
];

/// A container: the text before the table, what each of the table's
/// source lines is indented with (the first one apart), and what is
/// drawn before the table's rows (the header apart).
struct Container {
    before: &'static str,
    indent: [&'static str; 2],
    prefix: [&'static str; 2],
}

impl Container {
    fn document(&self) -> String {
        let lines: Vec<String> = TABLE
            .iter()
            .enumerate()
            .map(|(i, line)| format!("{}{line}", self.indent[usize::from(i > 0)]))
            .collect();
        format!("{}{}\n", self.before, lines.join("\n"))
    }
}

const fn after(before: &'static str, indent: &'static str, prefix: &'static str) -> Container {
    Container {
        before,
        indent: [indent, indent],
        prefix: [prefix, prefix],
    }
}

const PLAIN: Container = after("", "", "");
const LIST: Container = after("- item\n\n", "  ", "  ");
const LIST_FIRST_BLOCK: Container = Container {
    before: "",
    indent: ["- ", "  "],
    prefix: ["• ", "  "],
};
const NESTED: Container = after("- a\n\n  - b\n\n", "    ", "    ");
const NUMBERED: Container = after("1. item\n\n", "   ", "   ");
const QUOTE: Container = after("", "> ", "│ ");
const ALERT: Container = after("> [!NOTE]\n", "> ", "│ ");
const LIST_IN_QUOTE: Container = after("> - item\n>\n", ">   ", "│   ");
const QUOTE_IN_LIST: Container = after("- item\n\n", "  > ", "  │ ");

fn viewer(text: &str, width: u16) -> (EventLoop, tempfile::TempDir) {
    viewing(text, width, HEIGHT)
}

fn scroll(view: &mut EventLoop, offset: u64) -> u64 {
    ok(view, "view.hscroll", json!({ "offset": offset }))["offset"]
        .as_u64()
        .unwrap()
}

/// The index on the screen of the table's header row.
fn header_row(view: &mut EventLoop) -> usize {
    screen(view)
        .iter()
        .position(|line| line.contains("name-"))
        .expect("the header is on the screen")
}

/// The header, the divider and the two body rows, from row `header`.
fn table_rows(view: &mut EventLoop, header: usize) -> Vec<String> {
    screen(view)[header..header + 4].to_vec()
}

/// At offsets from 0 to past the end, the table in `container` is the
/// prefix and then the table alone on a screen that much narrower, and
/// the scroll stops at the same offset.
fn scrolls_beside_its_prefix(container: &Container) {
    let cells = u16::try_from(container.prefix[1].chars().count()).unwrap();
    let (mut inside, _a) = viewer(&container.document(), WIDTH);
    let (mut alone, _b) = viewer(&PLAIN.document(), WIDTH - cells);
    let (at_inside, at_alone) = (header_row(&mut inside), header_row(&mut alone));
    for offset in [0, 1, 8, 20, 33, 100_000] {
        let want_offset = scroll(&mut alone, offset);
        let got_offset = scroll(&mut inside, offset);
        let want: Vec<String> = table_rows(&mut alone, at_alone)
            .iter()
            .enumerate()
            .map(|(i, row)| format!("{}{row}", container.prefix[usize::from(i > 0)]))
            .collect();
        let got = table_rows(&mut inside, at_inside);
        assert_eq!(got, want, "scrolled to {offset}");
        assert_eq!(got_offset, want_offset, "scrolled to {offset}");
    }
}

#[test]
fn a_table_in_a_list_item_keeps_the_indent_and_its_first_column() {
    let (mut view, _tmp) = viewer(&LIST.document(), WIDTH);
    let header = header_row(&mut view);
    scroll(&mut view, 20);
    let rows = table_rows(&mut view, header);
    assert_eq!(rows[0], "   name-aaaaaaaa │l-cccccccccc │ col-ddd");
    assert!(rows[2].starts_with("   row1-aaaaaaaa │"), "{}", rows[2]);
    assert!(rows[3].starts_with("   row2-aaaaaaaa │"), "{}", rows[3]);
    scrolls_beside_its_prefix(&LIST);
}

#[test]
fn a_table_that_is_a_list_item_s_first_block_keeps_the_marker_and_its_first_column() {
    scrolls_beside_its_prefix(&LIST_FIRST_BLOCK);
}

#[test]
fn a_table_in_a_nested_list_keeps_the_indent_and_its_first_column() {
    scrolls_beside_its_prefix(&NESTED);
}

#[test]
fn a_table_in_a_numbered_list_keeps_the_indent_and_its_first_column() {
    scrolls_beside_its_prefix(&NUMBERED);
}

#[test]
fn a_table_in_a_quote_keeps_the_bar_and_its_first_column() {
    scrolls_beside_its_prefix(&QUOTE);
}

#[test]
fn a_table_in_an_alert_keeps_the_bar_and_its_first_column() {
    scrolls_beside_its_prefix(&ALERT);
}

#[test]
fn a_table_in_a_list_in_a_quote_keeps_both_and_its_first_column() {
    scrolls_beside_its_prefix(&LIST_IN_QUOTE);
}

#[test]
fn a_table_in_a_quote_in_a_list_keeps_both_and_its_first_column() {
    scrolls_beside_its_prefix(&QUOTE_IN_LIST);
}

// ----- what else goes by the frozen cells

/// The 1-based cell of `needle`'s last character on the screen.
fn last_cell_of(view: &mut EventLoop, needle: &str) -> (u16, u16) {
    cell_of(view, needle, needle.chars().count() - 1)
}

fn offset_of(text: &str, needle: &str, skip: usize) -> usize {
    text.find(needle).unwrap() + skip
}

/// The columns of screen row `row` (from 0) drawn reversed.
fn reversed(view: &mut EventLoop, row: u16) -> Vec<u16> {
    view.draw().unwrap();
    (0..WIDTH)
        .filter(|&x| view.front_end().style_at(x, row).unwrap().reverse)
        .collect()
}

#[test]
fn a_click_on_the_end_of_the_first_column_is_on_what_it_shows() {
    let text = NESTED.document();
    let (mut view, _tmp) = viewer(&text, WIDTH);
    let cells: Vec<((u16, u16), usize)> = ["name-aaaaaaaa", "row1-aaaaaaaa", "row2-aaaaaaaa"]
        .iter()
        .map(|cell| (last_cell_of(&mut view, cell), offset_of(&text, cell, 12)))
        .collect();
    scroll(&mut view, 20);
    for ((x, y), offset) in cells {
        assert_eq!(source_offset(view.view_mut(), x, y), Some(offset), "{y}");
    }
}

#[test]
fn the_column_cursor_at_the_end_of_the_first_column_stays_on_it() {
    let text = NESTED.document();
    let (mut view, _tmp) = viewer(&text, WIDTH);
    let (x, y) = last_cell_of(&mut view, "row1-aaaaaaaa");
    let line = text.lines().position(|l| l.contains("row1-")).unwrap();
    let source = text.lines().nth(line).unwrap();
    let col = source.find("row1-").unwrap() + 13;
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(
        &mut view,
        "view.cursor",
        json!({"line": line + 1, "col": col}),
    );
    let before = reversed(&mut view, y - 1);
    assert_eq!(before, [x - 1], "the cursor is on the last character");
    scroll(&mut view, 20);
    assert_eq!(reversed(&mut view, y - 1), before);
}

#[test]
fn a_search_match_in_the_first_column_stays_marked_whole_when_scrolled() {
    let (mut view, _tmp) = viewer(&NESTED.document(), WIDTH);
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "row1-aaaaaaaa"}),
    );
    key(&mut view, "enter");
    let (x, y) = cell_of(&mut view, "row1-aaaaaaaa", 0);
    let match_cells: Vec<u16> = (x - 1..x + 12).collect();
    assert_eq!(reversed(&mut view, y - 1), match_cells);
    scroll(&mut view, 20);
    assert_eq!(reversed(&mut view, y - 1), match_cells);
}

// ----- code in a task item

const FRAME_CHARS: [char; 6] = ['┌', '│', '└', '┐', '┘', '─'];

/// Where the frame's rows start and end on the screen, past the first
/// `skip` cells (a quote's bar): the top, the body and the bottom.
fn frame_edges(rows: &[String], skip: usize) -> Vec<(usize, usize)> {
    rows.iter()
        .filter(|row| {
            row.chars()
                .skip(skip)
                .any(|c| c != '│' && FRAME_CHARS.contains(&c))
                || row.contains("code")
        })
        .map(|row| {
            let chars: Vec<char> = row.chars().collect();
            let edge = |c: &char| FRAME_CHARS.contains(c);
            let start = skip + chars[skip..].iter().position(edge).unwrap();
            let end = chars.iter().rposition(edge).unwrap();
            (start, end)
        })
        .collect()
}

fn the_frame_is_aligned(text: &str, skip: usize, lead: &str) {
    let (mut view, _tmp) = viewer(text, WIDTH);
    let rows = screen(&mut view);
    let document = &rows[1..rows.len() - 1];
    let edges = frame_edges(document, skip);
    assert_eq!(edges.len(), 3, "top, code and bottom: {document:#?}");
    assert!(
        edges.iter().all(|edge| *edge == edges[0]),
        "the rows start and end at one column: {document:#?}"
    );
    assert!(
        document.iter().any(|row| row.contains(lead)),
        "the marker and the checkbox are drawn: {document:#?}"
    );
}

#[test]
fn a_code_frame_in_a_task_item_starts_at_one_column() {
    the_frame_is_aligned("- [ ]\n  ```\n  code\n  ```\n", 0, "• ☐");
}

#[test]
fn a_code_frame_in_a_numbered_done_task_starts_at_one_column() {
    the_frame_is_aligned("1. [x]\n   ```\n   code\n   ```\n", 0, "1. ☑");
}

#[test]
fn a_code_frame_in_a_task_item_in_a_quote_starts_at_one_column() {
    the_frame_is_aligned("> - [ ]\n>   ```\n>   code\n>   ```\n", 2, "• ☐");
}

#[test]
fn a_numbered_code_frame_in_a_task_item_keeps_its_gutter_when_scrolled() {
    let code: String = ('a'..='z').chain('A'..='Z').chain('0'..='9').collect();
    let text = format!("- [ ]\n  ```\n  {code}\n  ```\n");
    let (mut view, _tmp) = viewer(&text, WIDTH);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.code_line_numbers"}),
    );
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    let (x, y) = cell_of(&mut view, "abcdef", 0);
    let (gutter, y) = (usize::from(x - 1), usize::from(y - 1));
    let before = screen(&mut view)[y].clone();
    scroll(&mut view, 10);
    let after = screen(&mut view)[y].clone();
    let frozen = |row: &str| row.chars().take(gutter).collect::<String>();
    assert_eq!(frozen(&after), frozen(&before), "{after}");
    let rest: String = after.chars().skip(gutter).collect();
    assert!(
        rest.starts_with(&code[10..20]),
        "the code scrolls beside the gutter: {after}"
    );
}

// ----- guards

#[test]
fn a_table_outside_a_container_keeps_its_first_column_and_reaches_its_end() {
    let (mut view, _tmp) = viewer(&PLAIN.document(), WIDTH);
    let header = header_row(&mut view);
    scroll(&mut view, 20);
    let rows = table_rows(&mut view, header);
    assert_eq!(rows[0], " name-aaaaaaaa │l-cccccccccc │ col-ddddd");
    assert_eq!(rows[2], " row1-aaaaaaaa │-ccccccccccc │ d1-dddddd");
    let end = scroll(&mut view, 100_000);
    let rows = table_rows(&mut view, header);
    assert!(rows[2].ends_with("│ e1-eeeeeeeeeee"), "{}", rows[2]);
    assert_eq!(scroll(&mut view, end + 1), end);
}

#[test]
fn in_a_container_the_scroll_reaches_the_table_s_end_and_no_further() {
    for container in [
        LIST,
        LIST_FIRST_BLOCK,
        NESTED,
        NUMBERED,
        QUOTE,
        ALERT,
        LIST_IN_QUOTE,
        QUOTE_IN_LIST,
    ] {
        let (mut view, _tmp) = viewer(&container.document(), WIDTH);
        let header = header_row(&mut view);
        let end = scroll(&mut view, 100_000);
        let rows = table_rows(&mut view, header);
        for (row, cell) in [(0, "col-eeeeeeeeee"), (2, "e1-eeeeeeeeeee")] {
            assert!(rows[row].trim_end().ends_with(cell), "{rows:#?}");
        }
        assert_eq!(scroll(&mut view, end + 1), end, "{rows:#?}");
    }
}

#[test]
fn right_of_the_first_column_a_click_and_a_mark_are_on_what_is_shown() {
    let text = NESTED.document();
    let (mut view, _tmp) = viewer(&text, WIDTH);
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "c1-cc"}),
    );
    key(&mut view, "enter");
    scroll(&mut view, 16);
    let (x, y) = cell_of(&mut view, "c1-cc", 0);
    assert_eq!(
        source_offset(view.view_mut(), x, y),
        Some(offset_of(&text, "c1-cc", 0))
    );
    let match_cells: Vec<u16> = (x - 1..x + 4).collect();
    assert_eq!(reversed(&mut view, y - 1), match_cells);
}
