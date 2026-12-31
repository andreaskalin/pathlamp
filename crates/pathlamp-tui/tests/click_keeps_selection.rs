//! Where the viewer cannot tell which click brings the focus back, a click
//! with a selection leaves it: inside tmux, and in a terminal that has
//! told nothing of the focus since the start.

mod click_ends_common;
mod mouse_common;

use click_ends_common::*;
use mouse_common::current;
use serde_json::json;

/// Every selection stays, with the cursor and the view, through a click
/// on another line of a viewer that `new` makes and `focus` has told of
/// the focus, or not.
fn a_click_leaves_every_selection(new: fn(&str, &str) -> Terminal, focus: fn(&mut Terminal)) {
    for (name, select) in Terminal::selections() {
        let mut terminal = new(TEXT, "doc.txt");
        focus(&mut terminal);
        select(&mut terminal);
        let at = terminal.cell("epsilon");
        let before = terminal.marked();

        terminal.click(at);

        assert_eq!(terminal.marked(), before, "{name}");
    }
}

#[test]
fn without_any_focus_report_a_click_leaves_every_selection() {
    a_click_leaves_every_selection(Terminal::new, |_| {});
}

#[test]
fn in_tmux_a_click_leaves_every_selection() {
    a_click_leaves_every_selection(Terminal::in_tmux, |_| {});
}

#[test]
fn in_tmux_with_focus_reports_a_click_leaves_every_selection() {
    a_click_leaves_every_selection(Terminal::in_tmux, Terminal::left_and_came_back);
}

#[test]
fn a_selection_made_by_command_is_left_too() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.ok(
        "sel.set",
        json!({"range": {"start": {"offset": 0}, "end": {"offset": 5}}}),
    );
    let at = terminal.cell("epsilon");
    let before = terminal.marked();

    terminal.click(at);

    assert_eq!(terminal.marked(), before);
}

#[test]
fn a_click_on_a_link_with_a_selection_follows_nothing_and_leaves_it() {
    let text = "[go](other.md) and words\n\nmore words\n";
    let mut terminal = Terminal::new(text, "start.md");
    terminal.ok(
        "sel.set",
        json!({"range": {"start": {"offset": 19}, "end": {"offset": 24}}}),
    );
    let link = terminal.cell("go");
    let before = terminal.marked();

    terminal.click(link);

    assert_eq!(current(&mut terminal.view), "start.md");
    assert_eq!(terminal.marked(), before);
}

#[test]
fn guard_without_a_selection_a_click_moves_the_cursor() {
    for mut terminal in [
        Terminal::new(TEXT, "doc.txt"),
        Terminal::in_tmux(TEXT, "doc.txt"),
    ] {
        let at = terminal.cell("delta");

        terminal.click(at);

        assert_eq!(terminal.ok("view.cursor", json!({}))["line"], 4);
    }
}

#[test]
fn guard_without_a_selection_a_click_follows_a_link() {
    let text = "[go](other.md) and words\n";
    for mut terminal in [
        Terminal::new(text, "start.md"),
        Terminal::in_tmux(text, "start.md"),
    ] {
        let link = terminal.cell("go");

        terminal.click(link);

        assert_eq!(current(&mut terminal.view), "other.md");
    }
}

#[test]
fn guard_a_drag_makes_a_new_selection() {
    for mut terminal in [
        Terminal::new(TEXT, "doc.txt"),
        Terminal::in_tmux(TEXT, "doc.txt"),
    ] {
        terminal.select_lines();

        terminal.select_by_drag();
    }
}

#[test]
fn guard_a_double_and_a_triple_click_make_a_new_selection() {
    for mut terminal in [
        Terminal::new(TEXT, "doc.txt"),
        Terminal::in_tmux(TEXT, "doc.txt"),
    ] {
        terminal.select_lines();
        let at = terminal.cell("epsilon");

        terminal.click(at);
        terminal.pass(ms(50));
        terminal.click(at);
        assert_eq!(terminal.selected().as_deref(), Some("epsilon"));
        terminal.pass(ms(50));
        terminal.click(at);
        assert_eq!(terminal.selected().as_deref(), Some("epsilon five"));
    }
}

#[test]
fn guard_a_double_click_after_the_focus_has_been_back_a_while_selects_the_word() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.select_lines();
    let at = terminal.cell("epsilon");
    terminal.read(FOCUS_OUT);
    terminal.pass(LATER);
    terminal.read(FOCUS_IN);
    terminal.pass(ms(101));

    terminal.click(at);
    terminal.pass(ms(50));
    terminal.click(at);

    assert_eq!(terminal.selected().as_deref(), Some("epsilon"));
}

#[test]
fn guard_a_drag_after_the_focus_has_been_back_a_while_selects() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.select_lines();
    terminal.read(FOCUS_OUT);
    terminal.pass(LATER);
    terminal.read(FOCUS_IN);
    terminal.pass(ms(101));

    terminal.select_by_drag();
}

/// Two headings, and a line to select under the first.
const HEADED: &str = "# One\n\nalpha beta\n\n## Two\n\nmore\n";

/// A click on the entry `needle` of the pane `pane` changes nothing in a
/// viewer that `new` makes, with a selection of the cursor mode or not.
fn a_click_on_a_pane_entry_does_nothing(new: fn(&str, &str) -> Terminal, pane: &str, needle: &str) {
    for command in [false, true] {
        let mut terminal = new(HEADED, "doc.md");
        terminal.ok("pane.toggle", json!({ "name": pane }));
        terminal.ok("pane.focus", json!({ "name": "document" }));
        if command {
            terminal.ok(
                "sel.set",
                json!({"range": {"start": {"offset": 7}, "end": {"offset": 12}}}),
            );
        } else {
            terminal.ok("view.cursor", json!({ "line": 3 }));
            terminal.ok("sel.start", json!({ "mode": "line" }));
        }
        let entry = terminal.cell(needle);
        assert!(entry.0 < 30, "the entry is in the pane: {entry:?}");
        let before = terminal.marked();

        terminal.click(entry);

        assert_eq!(terminal.marked(), before, "{pane}, by command: {command}");
    }
}

#[test]
fn without_focus_reports_a_click_on_a_heading_of_the_outline_does_nothing() {
    a_click_on_a_pane_entry_does_nothing(Terminal::new, "toc", "Two");
}

#[test]
fn in_tmux_a_click_on_a_heading_of_the_outline_does_nothing() {
    a_click_on_a_pane_entry_does_nothing(Terminal::in_tmux, "toc", "Two");
}

#[test]
fn without_focus_reports_a_click_on_a_file_of_the_directory_does_nothing() {
    a_click_on_a_pane_entry_does_nothing(Terminal::new, "dir", "third.md");
}

#[test]
fn in_tmux_a_click_on_a_file_of_the_directory_does_nothing() {
    a_click_on_a_pane_entry_does_nothing(Terminal::in_tmux, "dir", "third.md");
}
