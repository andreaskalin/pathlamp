//! A click that brings the focus back to the viewer's pane does nothing
//! else: a press in the same read as `ESC [ I`, or within 100 ms after it
//! by the loop's clock, and its release.

mod click_ends_common;
mod mouse_common;

use click_ends_common::*;
use mouse_common::{current, focus};
use serde_json::json;

/// The empty line 2 of [`TEXT`].
const EMPTY: Cell = (1, 3);

#[test]
fn a_press_read_with_the_focus_report_leaves_every_selection() {
    for (name, select) in Terminal::selections() {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        select(&mut terminal);
        let before = terminal.marked();

        terminal.read(FOCUS_OUT);
        terminal.pass(LATER);
        terminal.read(&format!("{FOCUS_IN}{}", press(EMPTY)));
        terminal.read(&release(EMPTY));

        assert_eq!(terminal.marked(), before, "{name}");
    }
}

#[test]
fn a_focus_report_press_and_release_in_one_read_leave_the_selection() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.select_lines();
    let before = terminal.marked();

    terminal.read(FOCUS_OUT);
    terminal.pass(LATER);
    terminal.read(&format!("{FOCUS_IN}{}", click_bytes(EMPTY)));

    assert_eq!(terminal.marked(), before);
}

#[test]
fn a_press_100_ms_after_the_focus_came_back_leaves_every_selection() {
    for (name, select) in Terminal::selections() {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        select(&mut terminal);
        let before = terminal.marked();

        terminal.read(FOCUS_OUT);
        terminal.pass(LATER);
        terminal.read(FOCUS_IN);
        terminal.pass(ms(100));
        terminal.click(EMPTY);

        assert_eq!(terminal.marked(), before, "{name}");
    }
}

#[test]
fn the_time_is_that_of_the_press_however_late_the_release() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.select_lines();
    let before = terminal.marked();

    terminal.read(FOCUS_OUT);
    terminal.pass(LATER);
    terminal.read(FOCUS_IN);
    terminal.pass(ms(60));
    terminal.read(&press(EMPTY));
    terminal.pass(ms(2000));
    terminal.read(&release(EMPTY));

    assert_eq!(terminal.marked(), before);
}

#[test]
fn a_press_101_ms_after_the_focus_came_back_is_an_ordinary_click() {
    for (name, select) in Terminal::selections() {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        select(&mut terminal);

        terminal.read(FOCUS_OUT);
        terminal.pass(LATER);
        terminal.read(FOCUS_IN);
        terminal.pass(ms(101));
        terminal.click(EMPTY);

        assert_eq!(terminal.selected(), None, "{name}");
    }
}

#[test]
fn guard_without_a_selection_a_click_101_ms_later_moves_the_cursor() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    let at = terminal.cell("delta");

    terminal.read(FOCUS_IN);
    terminal.pass(ms(101));
    terminal.click(at);

    assert_eq!(terminal.ok("view.cursor", json!({}))["line"], 4);
}

#[test]
fn guard_a_click_after_the_focus_left_and_without_its_return_is_an_ordinary_one() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    let at = terminal.cell("delta");

    terminal.read(FOCUS_OUT);
    terminal.click(at);

    assert_eq!(terminal.ok("view.cursor", json!({}))["line"], 4);
}

#[test]
fn the_click_after_the_one_that_brought_the_focus_ends_the_selection() {
    for (name, select) in Terminal::selections() {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        select(&mut terminal);
        let selected = terminal.selected();

        terminal.read(FOCUS_OUT);
        terminal.pass(LATER);
        terminal.read(&format!("{FOCUS_IN}{}", press(EMPTY)));
        terminal.read(&release(EMPTY));
        assert_eq!(terminal.selected(), selected, "{name}");
        terminal.pass(LATER);
        terminal.click(EMPTY);

        assert_eq!(terminal.selected(), None, "{name}");
    }
}

#[test]
fn every_return_of_the_focus_guards_its_click() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    let (gamma, delta) = (terminal.cell("gamma"), terminal.cell("delta"));
    terminal.left_and_came_back();
    terminal.click(gamma);
    assert_eq!(terminal.ok("view.cursor", json!({}))["line"], 3);
    terminal.pass(LATER);

    terminal.read(FOCUS_OUT);
    terminal.pass(LATER);
    terminal.read(&format!("{FOCUS_IN}{}", click_bytes(delta)));

    assert_eq!(terminal.ok("view.cursor", json!({}))["line"], 3);
}

#[test]
fn without_a_selection_it_moves_no_cursor() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    let at = terminal.cell("delta");
    let before = terminal.marked();

    terminal.read(&format!("{FOCUS_IN}{}", press(at)));
    terminal.read(&release(at));

    assert_eq!(terminal.marked(), before);
}

#[test]
fn in_the_cursor_mode_it_moves_no_column_cursor() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.ok("view.column", json!({ "enabled": true }));
    let at = terminal.cell("delta");
    let before = terminal.marked();

    terminal.read(&format!("{FOCUS_IN}{}", click_bytes(at)));

    assert_eq!(terminal.marked(), before);
}

#[test]
fn in_tmux_it_moves_no_cursor() {
    let mut terminal = Terminal::in_tmux(TEXT, "doc.txt");
    let at = terminal.cell("delta");
    let before = terminal.marked();

    terminal.read(&format!("{FOCUS_IN}{}", press(at)));
    terminal.read(&release(at));

    assert_eq!(terminal.marked(), before);
}

#[test]
fn it_follows_no_link() {
    let text = "[go](other.md) and words\n\nmore words\n";
    let mut terminal = Terminal::new(text, "start.md");
    let link = terminal.cell("go");
    let before = terminal.marked();

    terminal.read(&format!("{FOCUS_IN}{}", press(link)));
    terminal.read(&release(link));

    assert_eq!(current(&mut terminal.view), "start.md");
    assert_eq!(terminal.marked(), before);
}

#[test]
fn it_focuses_no_pane_and_moves_no_cursor_there() {
    let text = "# One\n\ntext\n\n## Two\n\nmore\n";
    let mut terminal = Terminal::new(text, "doc.md");
    terminal.ok("pane.toggle", json!({ "name": "toc" }));
    terminal.ok("pane.focus", json!({ "name": "document" }));
    let entry = terminal.cell("Two");
    let before = terminal.marked();

    terminal.read(&format!("{FOCUS_IN}{}", press(entry)));
    terminal.read(&release(entry));

    assert_eq!(focus(&mut terminal.view), "document");
    assert_eq!(terminal.marked(), before);
}

/// `three` to `delta` dragged by a press read with the focus report.
#[test]
fn guard_a_press_that_brings_the_focus_back_and_is_dragged_selects() {
    for moved in [true, false] {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        terminal.select_lines();
        let from = mouse_common::cell_of(&mut terminal.view, "three", 0);
        let to = mouse_common::cell_of(&mut terminal.view, "delta", 4);
        terminal.read(FOCUS_OUT);
        terminal.pass(LATER);

        terminal.read(&format!("{FOCUS_IN}{}", press(from)));
        if moved {
            terminal.read(&motion(to));
        }
        terminal.read(&release(to));

        assert_eq!(
            terminal.selected().as_deref(),
            Some("three\ndelta"),
            "moved: {moved}"
        );
    }
}

#[test]
fn guard_a_drag_pressed_within_100_ms_of_the_focus_selects() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.read(FOCUS_OUT);
    terminal.pass(LATER);
    terminal.read(FOCUS_IN);
    terminal.pass(ms(50));

    terminal.select_by_drag();
}

#[test]
fn the_click_that_brings_the_focus_back_is_not_the_first_of_a_double_click() {
    for select in [false, true] {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        if select {
            terminal.select_lines();
        }
        let at = terminal.cell("epsilon");
        terminal.read(FOCUS_OUT);
        terminal.pass(LATER);
        terminal.read(&format!("{FOCUS_IN}{}", press(at)));
        terminal.read(&release(at));

        terminal.pass(ms(150));
        terminal.click(at);
        assert_eq!(terminal.selected(), None, "selected before: {select}");

        terminal.pass(ms(50));
        terminal.click(at);
        assert_eq!(
            terminal.selected().as_deref(),
            Some("epsilon"),
            "selected before: {select}"
        );
    }
}
