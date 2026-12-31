//! A release with no press before it, as zellij sends for the click that
//! brings the focus back, changes nothing.

mod click_ends_common;
mod mouse_common;

use click_ends_common::*;
use serde_json::json;

/// The empty line 2 of [`TEXT`].
const EMPTY: Cell = (1, 3);

#[test]
fn guard_a_release_alone_leaves_every_selection() {
    for (name, select) in Terminal::selections() {
        let mut terminal = Terminal::new(TEXT, "doc.txt");
        select(&mut terminal);
        let before = terminal.marked();

        terminal.read(&release(EMPTY));
        assert_eq!(terminal.marked(), before, "{name}, no focus reports");

        terminal.read(FOCUS_OUT);
        terminal.pass(LATER);
        terminal.read(&format!("{FOCUS_IN}{}", release(EMPTY)));
        assert_eq!(terminal.marked(), before, "{name}, with the focus");

        terminal.pass(LATER);
        terminal.read(&release(EMPTY));
        assert_eq!(terminal.marked(), before, "{name}, later");
    }
}

#[test]
fn guard_a_release_alone_moves_no_cursor_and_no_view() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.ok("view.cursor", json!({ "line": 4 }));
    let at = terminal.cell("alpha");
    let before = terminal.marked();

    terminal.read(&release(at));
    terminal.left_and_came_back();
    terminal.read(&release(at));

    assert_eq!(terminal.marked(), before);
}

#[test]
fn guard_a_release_alone_leaves_the_focus_of_the_panes() {
    let text = "# One\n\ntext\n\n## Two\n\nmore\n";
    let mut terminal = Terminal::new(text, "doc.md");
    terminal.ok("pane.toggle", json!({ "name": "toc" }));
    terminal.ok("pane.focus", json!({ "name": "document" }));
    let pane = terminal.cell("Two");
    let before = terminal.marked();

    terminal.read(&release(pane));

    assert_eq!(terminal.marked(), before);
}
