//! A drag that comes back to the cell it was pressed on leaves no
//! selection, and one whose release went elsewhere is over.

mod click_ends_common;
mod mouse_common;

use click_ends_common::*;

#[test]
fn guard_a_drag_that_comes_back_to_its_press_leaves_no_selection_anywhere() {
    for (name, mut terminal, focus) in [
        ("no reports", Terminal::new(TEXT, "doc.txt"), ""),
        ("tmux", Terminal::in_tmux(TEXT, "doc.txt"), ""),
        ("the focus", Terminal::new(TEXT, "doc.txt"), FOCUS_IN),
    ] {
        let from = terminal.cell("three");
        let to = terminal.cell("delta");
        terminal.read(&format!("{focus}{}", press(from)));
        terminal.read(&motion(to));
        terminal.read(&motion(from));
        assert_eq!(terminal.selected().as_deref(), Some("h"), "{name}");
        terminal.read(&release(from));

        assert_eq!(terminal.selected(), None, "{name}");
    }
}

/// The release of a drag went elsewhere: a click on the cell it was
/// pressed on is a click, and in tmux leaves the selection.
#[test]
fn a_click_where_a_forgotten_drag_was_pressed_is_no_end_of_it() {
    let mut terminal = Terminal::in_tmux(TEXT, "doc.txt");
    let from = terminal.cell("three");
    let to = terminal.cell("delta");
    terminal.read(&press(from));
    terminal.read(&motion(to));
    terminal.left_and_came_back();
    let before = terminal.marked();

    terminal.click(from);

    assert_eq!(terminal.marked(), before);
}
