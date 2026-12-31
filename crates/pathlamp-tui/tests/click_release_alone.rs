//! A release with no press before it, as zellij sends for the click that
//! brings the focus back, changes nothing; and a focus report forgets a
//! press that is held, whose release went to another pane.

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

/// What the terminal sends between a press and the release the viewer gets
/// after it, a read at a time; `None` lets some time go by.
type Between = (&'static str, &'static [Option<&'static str>]);

/// The reports that come between, each way they can; the release, `{}`, is
/// read with the last report or on its own.
const BETWEEN: [Between; 4] = [
    (
        "out, in, in one read",
        &[Some("\x1b[O"), None, Some("\x1b[I{}")],
    ),
    (
        "out, in, in two reads",
        &[Some("\x1b[O"), None, Some("\x1b[I"), Some("{}")],
    ),
    ("only out", &[Some("\x1b[O"), None, Some("{}")]),
    ("only in", &[Some("\x1b[I"), None, Some("{}")]),
];

/// The viewer is as before after a press on `pressed`, what comes
/// `between` and a release on `released`, with every selection and without.
fn a_report_forgets_the_press(between: Between) {
    let (how, reads) = between;
    let mut selections: Vec<Selection> = vec![("no selection", |_| {})];
    selections.extend(Terminal::selections());
    for (name, select) in selections {
        for to in ["epsilon", "amma"] {
            let mut terminal = Terminal::new(TEXT, "doc.txt");
            select(&mut terminal);
            let pressed = terminal.cell("alpha");
            let released = terminal.cell(to);
            let before = terminal.marked();

            terminal.read(&press(pressed));
            for read in reads {
                match read {
                    Some(bytes) => terminal.read(&bytes.replace("{}", &release(released))),
                    None => terminal.pass(LATER),
                }
            }

            assert_eq!(terminal.marked(), before, "{how}, {name}, to {to}");
        }
    }
}

#[test]
fn the_focus_gone_and_back_forgets_a_held_press() {
    a_report_forgets_the_press(BETWEEN[0]);
    a_report_forgets_the_press(BETWEEN[1]);
}

#[test]
fn the_focus_gone_alone_forgets_a_held_press() {
    a_report_forgets_the_press(BETWEEN[2]);
}

#[test]
fn the_focus_come_alone_forgets_a_held_press() {
    a_report_forgets_the_press(BETWEEN[3]);
}
