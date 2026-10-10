//! A screen's links: which cells `Screen::link` marks and
//! `Screen::link_at` finds, also when the screen's area does not start
//! at the origin.

use codeless_tui::Screen;
use ratatui::layout::Rect;

const URI: &str = "https://example.com/a";

/// Every cell of `area` and around it that has a link.
fn linked(screen: &Screen, area: Rect) -> Vec<(u16, u16)> {
    let mut found = Vec::new();
    for y in 0..area.bottom() + 2 {
        for x in 0..area.right() + 2 {
            if screen.link_at(x, y).is_some() {
                found.push((x, y));
            }
        }
    }
    found
}

#[test]
fn a_link_marks_its_cells_and_no_other() {
    let area = Rect::new(0, 0, 6, 3);
    let mut screen = Screen::empty(area);
    assert!(linked(&screen, area).is_empty());
    screen.link(1, 2, 3, URI);
    assert_eq!(linked(&screen, area), [(1, 2), (2, 2), (3, 2)]);
    assert_eq!(screen.link_at(2, 2), Some(URI));
}

#[test]
fn a_screen_away_from_the_origin_has_its_links_where_they_were_put() {
    let area = Rect::new(2, 3, 4, 2);
    let mut screen = Screen::empty(area);
    screen.link(3, 4, 2, URI);
    assert_eq!(linked(&screen, area), [(3, 4), (4, 4)]);
    // The first and the last cell of the area.
    screen.link(2, 3, 1, "https://example.com/first");
    screen.link(5, 4, 1, "https://example.com/last");
    assert_eq!(screen.link_at(2, 3), Some("https://example.com/first"));
    assert_eq!(screen.link_at(5, 4), Some("https://example.com/last"));
    assert_eq!(linked(&screen, area).len(), 4);
}

#[test]
fn a_link_reaching_outside_the_screen_marks_only_the_cells_inside() {
    let area = Rect::new(2, 3, 4, 2);
    let mut screen = Screen::empty(area);
    // From left of the area to right of it, on its second row: it does
    // not run on into the first row or past the last cell.
    screen.link(0, 4, 10, URI);
    assert_eq!(linked(&screen, area), [(2, 4), (3, 4), (4, 4), (5, 4)]);
    // Rows above and below the area.
    screen.link(2, 2, 4, URI);
    screen.link(2, 5, 4, URI);
    assert_eq!(linked(&screen, area).len(), 4);
}
