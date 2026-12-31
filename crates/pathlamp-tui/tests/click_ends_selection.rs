//! A click while something is selected ends the selection, in the cursor
//! mode and outside it, once the terminal has told of the focus and the
//! viewer is not inside tmux.

mod click_ends_common;
mod mouse_common;

use click_ends_common::*;
use mouse_common::{click_with, current};
use pathlamp_core::runtime::MouseButton;
use serde_json::json;

#[test]
fn a_click_on_another_line_ends_every_selection() {
    for (name, select) in Terminal::selections() {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        terminal.left_and_came_back();
        select(&mut terminal);
        let at = terminal.cell("epsilon");

        terminal.click(at);

        assert_eq!(terminal.selected(), None, "{name}");
    }
}

#[test]
fn a_click_on_what_is_selected_ends_the_selection() {
    for (name, select) in Terminal::selections() {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        terminal.left_and_came_back();
        select(&mut terminal);
        let at = terminal.cell("amma");

        terminal.click(at);

        assert_eq!(terminal.selected(), None, "{name}");
    }
}

#[test]
fn a_focus_out_alone_is_a_focus_report_too() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.read(FOCUS_OUT);
    terminal.select_lines();
    let at = terminal.cell("epsilon");

    terminal.click(at);

    assert_eq!(terminal.selected(), None);
}

#[test]
fn a_click_on_the_status_row_ends_a_selection_of_the_cursor_mode() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.left_and_came_back();
    terminal.select_characters();

    terminal.click((2, 12));

    assert_eq!(terminal.selected(), None);
}

#[test]
fn a_click_on_a_link_ends_a_selection_of_the_cursor_mode_and_follows_nothing() {
    let text = "[go](other.md) and words\n\nmore words\n";
    let mut terminal = Terminal::new(text, "start.md");
    terminal.left_and_came_back();
    terminal.ok("view.cursor", json!({ "line": 3 }));
    terminal.ok("sel.start", json!({ "mode": "line" }));
    let link = terminal.cell("go");

    terminal.click(link);

    assert_eq!(terminal.selected(), None);
    assert_eq!(current(&mut terminal.view), "start.md");
}

#[test]
fn guard_a_click_of_another_button_leaves_the_selection() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.left_and_came_back();
    terminal.select_lines();
    let (col, row) = terminal.cell("epsilon");
    let before = terminal.marked();

    click_with(&mut terminal.view, MouseButton::Right, col, row);

    assert_eq!(terminal.marked(), before);
}

#[test]
fn in_the_cursor_mode_the_click_puts_the_cursor_where_it_was_made() {
    for (name, select) in [
        ("V", Terminal::select_lines as fn(&mut Terminal)),
        ("v", Terminal::select_characters),
    ] {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        terminal.left_and_came_back();
        select(&mut terminal);
        let at = terminal.cell("epsilon");

        terminal.click(at);

        assert_eq!(terminal.selected(), None, "{name}");
        let cursor = terminal.ok("view.cursor", json!({}));
        assert_eq!(
            (&cursor["line"], &cursor["col"]),
            (&json!(5), &json!(2)),
            "{name}: the mode stays on, at the clicked cell"
        );
    }
}

#[test]
fn guard_outside_the_cursor_mode_the_click_only_ends_the_selection() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.left_and_came_back();
    terminal.ok(
        "sel.set",
        json!({"range": {"start": {"offset": 0}, "end": {"offset": 5}}}),
    );
    let at = terminal.cell("epsilon");
    let cursor = terminal.ok("view.cursor", json!({}));

    terminal.click(at);

    assert_eq!(terminal.selected(), None);
    assert_eq!(terminal.ok("view.cursor", json!({})), cursor);
}
