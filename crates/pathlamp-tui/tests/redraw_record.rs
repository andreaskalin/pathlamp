//! The virtual client's record of its redraws is bounded: it keeps the
//! most recent `REDRAW_RECORD_BOUND` of them and counts all.

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, REDRAW_RECORD_BOUND, Screen, Size, Viewing};
use proptest::prelude::*;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde_json::json;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A one-row screen showing `n`, so that each `n` is a redraw of its own.
fn screen(n: usize) -> Screen {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 12, 1));
    buffer.set_string(0, 0, format!("{n:>12}"), Style::default());
    Screen::from(buffer)
}

fn present_all(client: &mut Client, range: std::ops::Range<usize>) {
    for n in range {
        client.present(screen(n), false).unwrap();
    }
}

fn bytes(client: &Client) -> Vec<Vec<u8>> {
    client.redraws().iter().map(|r| r.bytes.clone()).collect()
}

#[test]
fn a_client_that_redrew_far_more_often_than_the_bound_keeps_only_the_latest() {
    let total = REDRAW_RECORD_BOUND * 3 + 7;
    let mut client = Client::new_virtual(caps());
    present_all(&mut client, 0..total);

    assert_eq!(client.redraw_count(), total);
    assert_eq!(client.redraws().len(), REDRAW_RECORD_BOUND);

    // The kept redraws are the last ones: the final screen's bytes end the record.
    let mut single = Client::new_virtual(caps());
    present_all(&mut single, total - 2..total);
    assert_eq!(
        client.redraws().last().unwrap(),
        single.redraws().last().unwrap()
    );
}

#[test]
fn a_client_that_has_not_redrawn_has_an_empty_record_and_a_count_of_0() {
    let client = Client::new_virtual(caps());
    assert_eq!(client.redraw_count(), 0);
    assert!(client.redraws().is_empty());
}

#[test]
fn a_frame_without_changes_is_not_a_redraw() {
    let mut client = Client::new_virtual(caps());
    client.present(screen(1), false).unwrap();
    client.present(screen(1), false).unwrap();
    assert_eq!(client.redraw_count(), 1);
    assert_eq!(client.redraws().len(), 1);
}

proptest! {
    /// For any number of redraws, the record is the last
    /// `min(n, bound)` of them in order, and the count is `n`.
    #[test]
    fn the_record_is_the_last_min_n_bound_redraws_in_order(
        n in 0..(REDRAW_RECORD_BOUND * 3),
    ) {
        let mut client = Client::new_virtual(caps());
        present_all(&mut client, 0..n);
        prop_assert_eq!(client.redraw_count(), n);

        // The redraws as an unbounded run of n would have made them,
        // each in a client that has drawn only the screen before it.
        let kept = n.min(REDRAW_RECORD_BOUND);
        prop_assert_eq!(client.redraws().len(), kept);
        let expected: Vec<Vec<u8>> = (n - kept..n)
            .map(|k| {
                let mut one = Client::new_virtual(caps());
                if k > 0 {
                    one.present(screen(k - 1), false).unwrap();
                }
                one.present(screen(k), false).unwrap();
                one.redraws().last().unwrap().bytes.clone()
            })
            .collect();
        prop_assert_eq!(bytes(&client), expected);
    }
}

/// What `serve --headless` does for each `view.goto` it is sent: the
/// command through the event loop, and a redraw of the virtual client.
/// Unbounded, the record cost about 0.9 kB per redraw, 190 MB in the
/// process after 200 000 of them.
#[test]
fn a_headless_session_driven_by_many_view_gotos_keeps_only_the_bound() {
    const GOTOS: usize = 5_000;
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-record-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join("doc.txt");
    let text: String = (1..=300).map(|n| format!("line {n}\n")).collect();
    std::fs::write(&path, text).unwrap();

    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 80,
        height: 24,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    for n in 0..GOTOS {
        event_loop
            .sender()
            .send(Event::Command {
                method: "view.goto".into(),
                params: json!({"target": "line", "value": 1 + n % 250}),
                reply: None,
            })
            .unwrap();
        event_loop.turn().unwrap();
    }
    let client = event_loop.front_end();
    assert!(
        client.redraw_count() > GOTOS / 2,
        "{}",
        client.redraw_count()
    );
    assert_eq!(client.redraws().len(), REDRAW_RECORD_BOUND);
}
