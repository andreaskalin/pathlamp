//! A client and the links of a screen: a cell is drawn again when its
//! link changed though its text and style did not, so the terminal never
//! keeps a hyperlink the screen no longer has; and a client whose
//! terminal has no hyperlinks draws a screen exactly as it draws the
//! screen's buffer, links or not.

use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Screen};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

fn caps(osc8: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            osc8: Some(osc8),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn buffer(lines: &[&str]) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 8, 2));
    for (y, line) in (0..).zip(lines) {
        buffer.set_string(0, y, line, Style::default());
    }
    buffer
}

/// `lines` with each `(x, y, width, uri)` a link.
fn screen(lines: &[&str], links: &[(u16, u16, u16, &str)]) -> Screen {
    let mut screen = Screen::from(buffer(lines));
    for (x, y, width, uri) in links {
        screen.link(*x, *y, *width, uri);
    }
    screen
}

fn redraws(client: &Client) -> Vec<String> {
    client
        .redraws()
        .iter()
        .map(|redraw| String::from_utf8(redraw.bytes.clone()).unwrap())
        .collect()
}

const ONE: &str = "https://example.com/one";
const TWO: &str = "https://example.com/two";

#[test]
fn a_cell_whose_link_changed_is_drawn_again_though_its_text_did_not() {
    let mut client = Client::new_virtual(caps(true));
    client
        .present(screen(&["ab cd", "wxyz"], &[(0, 0, 2, ONE)]), false)
        .unwrap();
    client
        .present(screen(&["ab cd", "wxyz"], &[(0, 0, 2, TWO)]), false)
        .unwrap();
    let all = redraws(&client);
    assert_eq!(all.len(), 2);
    assert!(!client.redraws()[1].full);
    assert_eq!(
        client.redraws()[1]
            .lines
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [0]
    );
    assert!(
        all[1].contains(&format!("\x1b]8;;{TWO}\x1b\\ab\x1b]8;;\x1b\\")),
        "{:?}",
        all[1]
    );
    assert!(
        !all[1].contains("cd") && !all[1].contains("wxyz"),
        "{:?}",
        all[1]
    );
}

#[test]
fn a_cell_that_lost_its_link_is_drawn_again_as_plain_text() {
    let mut client = Client::new_virtual(caps(true));
    client
        .present(screen(&["ab cd"], &[(0, 0, 2, ONE)]), false)
        .unwrap();
    client.present(buffer(&["ab cd"]), false).unwrap();
    let all = redraws(&client);
    assert_eq!(all.len(), 2);
    assert!(all[1].contains("ab"), "{:?}", all[1]);
    assert!(!all[1].contains("\x1b]8"), "{:?}", all[1]);
    assert!(!all[1].contains("cd"), "{:?}", all[1]);
}

#[test]
fn a_cell_that_gained_a_link_is_drawn_again_with_other_changes_in_row_order() {
    let mut client = Client::new_virtual(caps(true));
    client.present(buffer(&["ab cd", "wxyz"]), false).unwrap();
    client
        .present(screen(&["ab cD", "wxyz"], &[(1, 1, 2, ONE)]), false)
        .unwrap();
    let second = &redraws(&client)[1];
    let changed = second.find('D').expect("the changed cell");
    let link = second.find("\x1b]8;;").expect("the new hyperlink");
    assert!(changed < link, "{second:?}");
    assert!(
        second.contains(&format!("\x1b]8;;{ONE}\x1b\\xy\x1b]8;;\x1b\\")),
        "{second:?}"
    );
}

#[test]
fn an_unchanged_screen_with_links_draws_nothing() {
    let mut client = Client::new_virtual(caps(true));
    for _ in 0..2 {
        client
            .present(screen(&["ab cd"], &[(0, 0, 2, ONE)]), false)
            .unwrap();
    }
    assert_eq!(client.redraws().len(), 1);
}

#[test]
fn adjacent_links_of_one_style_are_a_hyperlink_each() {
    let mut client = Client::new_virtual(caps(true));
    client
        .present(screen(&["abcd"], &[(0, 0, 2, ONE), (2, 0, 2, TWO)]), false)
        .unwrap();
    let first = &redraws(&client)[0];
    assert!(first.contains(&format!("\x1b]8;;{ONE}\x1b\\ab\x1b]8;;\x1b\\")));
    assert!(first.contains(&format!("\x1b]8;;{TWO}\x1b\\cd\x1b]8;;\x1b\\")));
}

#[test]
fn without_osc8_a_screen_with_links_is_drawn_exactly_as_its_buffer() {
    let mut linked = Client::new_virtual(caps(false));
    let mut plain = Client::new_virtual(caps(false));
    // A full redraw, with two links side by side in one style.
    linked
        .present(
            screen(&["abcd ef"], &[(0, 0, 2, ONE), (2, 0, 2, TWO)]),
            false,
        )
        .unwrap();
    plain.present(buffer(&["abcd ef"]), false).unwrap();
    // A partial one: a changed cell beside a link, a link that changed
    // and one that went.
    linked
        .present(screen(&["abcd eF"], &[(0, 0, 2, TWO)]), false)
        .unwrap();
    plain.present(buffer(&["abcd eF"]), false).unwrap();
    // Nothing but links changed: nothing is drawn.
    linked
        .present(screen(&["abcd eF"], &[(0, 0, 4, ONE)]), false)
        .unwrap();
    plain.present(buffer(&["abcd eF"]), false).unwrap();
    assert_eq!(linked.redraws(), plain.redraws());
    assert_eq!(linked.redraws().len(), 2);
}
