//! The terminal client tells the front end when a reply to a query has
//! changed the terminal's background, so that the view switches theme.
//! A frame presented in between also reads the process's capabilities:
//! that must not swallow the change. Its own test binary, since the
//! capabilities are the process's.

use std::time::Duration;

use codeless_term::query;
use codeless_term::{Background, CapsReport, Overrides, detect};
use codeless_tui::Client;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

fn report(background: Background) -> CapsReport {
    detect(
        &|_| None,
        &Overrides {
            background: Some(background),
            ..Overrides::default()
        },
    )
}

#[test]
fn a_frame_presented_after_the_reply_does_not_swallow_the_background_change() {
    let mut client = Client::terminal(report(Background::Dark).caps);
    query::skip(report(Background::Dark));
    assert_eq!(client.background_change(), None);
    // The reply lands after the front end looked for a change, while
    // the frame is being made: the frame reads the light background.
    query::arm(report(Background::Light), Vec::new(), Duration::ZERO);
    client
        .present(Buffer::empty(Rect::new(0, 0, 8, 2)), false)
        .unwrap();
    assert_eq!(client.background_change(), Some(Background::Light));
    assert_eq!(client.background_change(), None, "reported once");
}
