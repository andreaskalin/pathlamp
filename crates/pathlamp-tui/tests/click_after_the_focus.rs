//! Two corners of what a click does to a selection: a click that waits
//! behind a key, and a drag that comes back to the cell it was pressed on.

mod click_ends_common;
mod mouse_common;
mod search_held_common;

use std::time::Instant;

use click_ends_common::{FOCUS_IN, LATER, TEXT, Terminal, motion, press, release};
use pathlamp_core::runtime::{Clock, Mouse, MouseButton};
use pathlamp_term::Caps;
use pathlamp_tui::{Client, Event, VirtualClock};
use search_held_common::{Viewer, caps};
use serde_json::json;

struct SetClock(VirtualClock);

impl Clock for SetClock {
    fn now(&self) -> Instant {
        self.0.now()
    }

    /// The answer of the search worker is on its way.
    fn sleep(&mut self, _: Option<Instant>) {
        std::thread::yield_now();
    }
}

/// `n` waits for the search worker; then the focus comes, a press after
/// `wait` ms, and its release. Returns the line when the worker answered.
fn clicked_behind_a_key(wait: u64) -> u64 {
    let text: String = (1..=60)
        .map(|n| if n % 5 == 0 { "beta\n" } else { "row\n" })
        .collect();
    let mut view = Viewer::held(&text);
    let caps = Caps {
        mouse: true,
        ..caps()
    };
    *view.view.front_end_mut() = Client::new_virtual(caps);
    view.run("view.redraw", json!({}));
    let clock = view.view.front_end().virtual_clock();
    view.view.set_clock(SetClock(clock));
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    assert_eq!(view.line(), 5, "the premise");

    view.close();
    view.key("n");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    let (button, col, row) = (MouseButton::Left, 2, 3);
    view.send(Event::Focus { gained: true });
    view.view
        .front_end_mut()
        .advance_clock(click_ends_common::ms(wait));
    view.send(Event::Mouse(Mouse::Press { button, col, row }));
    view.view.front_end_mut().advance_clock(LATER);
    view.send(Event::Mouse(Mouse::Click { button, col, row }));
    view.release();
    view.line()
}

#[test]
fn a_click_behind_a_key_that_waits_is_judged_by_when_it_came() {
    assert_eq!(clicked_behind_a_key(100), 10, "it brought the focus back");
    assert_eq!(clicked_behind_a_key(101), 2, "it is a click on line 2");
}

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
