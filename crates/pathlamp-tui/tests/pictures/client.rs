//! What the virtual client writes for a screen with pictures, as the model
//! of a terminal reads it.

use std::time::Duration;

use pathlamp_core::runtime::{Again, FrontEnd};
use pathlamp_term::pictures::Placement;
use pathlamp_tui::Client;

use crate::common::{Reader, expected, picture, picture_caps, screen, send_all, whole};

/// A client and its terminal, on which `placements` are shown.
#[track_caller]
fn showing(placements: &[Placement]) -> (Client, Reader) {
    let mut client = Client::new_virtual(picture_caps());
    client.present(screen("text", placements), true).unwrap();
    send_all(&mut client);
    let mut reader = Reader::new();
    reader.read(&client);
    assert_eq!(reader.terminal.shown(), expected(placements));
    (client, reader)
}

#[test]
fn a_picture_of_the_first_frame_is_sent_after_it_and_shown() {
    let shown = [whole(&picture(6, 3, 9000), 4, 2)];
    let mut client = Client::new_virtual(picture_caps());
    client.present(screen("text", &shown), true).unwrap();
    let mut reader = Reader::new();
    reader.read(&client);
    assert_eq!(reader.terminal.row(0).trim_end(), "text");
    assert!(reader.terminal.is_clean(), "the frame waited for it");
    send_all(&mut client);
    reader.read(&client);
    assert_eq!(reader.terminal.shown(), expected(&shown));
    assert_eq!(client.redraw_count(), 1, "sending is no redraw");
}

/// No cell of the screen is another one.
#[test]
fn a_picture_that_comes_among_blanks_is_shown() {
    let (mut client, mut reader) = showing(&[]);
    let shown = [whole(&picture(6, 3, 9000), 4, 2)];
    client.present(screen("text", &shown), false).unwrap();
    send_all(&mut client);
    reader.read(&client);
    assert_eq!(reader.terminal.shown(), expected(&shown));
}

#[test]
fn a_picture_that_moves_within_blanks_has_moved_in_that_frame() {
    let picture = picture(6, 3, 9000);
    let (mut client, mut reader) = showing(&[whole(&picture, 4, 2)]);
    let redraws = client.redraw_count();
    let moved = [whole(&picture, 4, 3)];
    client.present(screen("text", &moved), false).unwrap();
    reader.read(&client);
    assert_eq!(client.redraw_count(), redraws + 1);
    assert_eq!(reader.terminal.shown(), expected(&moved));
    assert_eq!(reader.terminal.transfers(), 1, "it is there already");
}

#[test]
fn another_part_of_a_picture_at_the_same_place_is_shown_in_that_frame() {
    let mut placement = whole(&picture(6, 3, 9000), 4, 2);
    placement.part.rows = 2;
    let (mut client, mut reader) = showing(&[placement.clone()]);
    placement.part.y = 1;
    let shown = [placement];
    client.present(screen("text", &shown), false).unwrap();
    reader.read(&client);
    assert_eq!(reader.terminal.shown(), expected(&shown));
}

#[test]
fn a_picture_that_goes_and_leaves_blanks_is_gone_in_that_frame() {
    let (mut client, mut reader) = showing(&[whole(&picture(6, 3, 9000), 4, 2)]);
    let redraws = client.redraw_count();
    client.present(screen("text", &[]), false).unwrap();
    reader.read(&client);
    assert_eq!(client.redraw_count(), redraws + 1);
    assert_eq!(reader.terminal.shown(), []);
}

#[test]
fn a_frame_with_the_same_cells_and_pictures_writes_nothing() {
    let shown = [whole(&picture(6, 3, 9000), 4, 2)];
    let (mut client, mut reader) = showing(&shown);
    let redraws = client.redraw_count();
    client.present(screen("text", &shown), false).unwrap();
    assert_eq!(client.between_frames().unwrap(), Again::Idle);
    assert_eq!(reader.read(&client), 0);
    assert_eq!(client.redraw_count(), redraws);
}

/// While it is sent, too: the frame does not begin it anew.
#[test]
fn a_frame_with_the_same_pictures_writes_nothing_while_they_are_sent() {
    let shown = [whole(&picture(6, 3, 300_000), 4, 2)];
    let mut client = Client::new_virtual(picture_caps());
    client.present(screen("text", &shown), true).unwrap();
    assert_eq!(client.between_frames().unwrap(), Again::Now);
    let mut reader = Reader::new();
    reader.read(&client);
    client.present(screen("text", &shown), false).unwrap();
    assert_eq!(reader.read(&client), 0);
    send_all(&mut client);
    reader.read(&client);
    assert_eq!(reader.terminal.shown(), expected(&shown));
    assert_eq!(reader.terminal.transfers(), 1);
}

/// Every frame has to say which pictures it shows, or they are taken away.
#[test]
fn a_frame_that_changes_only_text_leaves_the_pictures_alone() {
    let shown = [whole(&picture(6, 3, 9000), 4, 2)];
    let (mut client, mut reader) = showing(&shown);
    let commands = reader.terminal.commands().len();
    client.present(screen("other", &shown), false).unwrap();
    send_all(&mut client);
    reader.read(&client);
    assert_eq!(reader.terminal.row(0).trim_end(), "other");
    assert_eq!(reader.terminal.shown(), expected(&shown));
    assert_eq!(reader.terminal.commands().len(), commands);
}

#[test]
fn after_a_full_redraw_the_pictures_are_there_again() {
    let shown = [whole(&picture(6, 3, 9000), 4, 2)];
    let (mut client, mut reader) = showing(&shown);
    client.present(screen("text", &shown), true).unwrap();
    send_all(&mut client);
    reader.read(&client);
    assert_eq!(reader.terminal.shown(), expected(&shown));
}

#[test]
fn a_large_picture_is_sent_a_piece_at_a_time_and_the_client_says_that_more_waits() {
    let shown = [whole(&picture(6, 3, 300_000), 4, 2)];
    let mut client = Client::new_virtual(picture_caps());
    client.present(screen("text", &shown), true).unwrap();
    let mut reader = Reader::new();
    reader.read(&client);
    for _ in 0..4 {
        assert_eq!(client.between_frames().unwrap(), Again::Now);
        let read = reader.read(&client);
        assert!((1..=64 * 1024).contains(&read), "{read} bytes at a time");
        assert!(reader.terminal.is_in_a_transfer());
    }
    send_all(&mut client);
    reader.read(&client);
    assert_eq!(reader.terminal.shown(), expected(&shown));
}

/// A text written in the frame that is shown again 100 ms later, for kitty:
/// at that time the client wants to be called, and never after it.
#[test]
fn once_the_picture_is_shown_the_client_wants_one_more_call_and_then_none() {
    let shown = [whole(&picture(6, 3, 9000), 4, 2)];
    let mut client = Client::new_virtual(picture_caps());
    client.present(screen("text", &shown), true).unwrap();
    let clock = client.virtual_clock();
    let due = clock.now() + Duration::from_millis(100);
    assert_eq!(client.between_frames().unwrap(), Again::At(due));
    let mut reader = Reader::new();
    reader.read(&client);
    clock.advance(Duration::from_millis(99));
    assert_eq!(client.between_frames().unwrap(), Again::At(due));
    assert_eq!(reader.read(&client), 0);
    clock.advance(Duration::from_millis(1));
    assert_eq!(client.between_frames().unwrap(), Again::Idle);
    assert!(reader.read(&client) > 0);
    clock.advance(Duration::from_secs(3600));
    assert_eq!(client.between_frames().unwrap(), Again::Idle);
    assert_eq!(reader.read(&client), 0);
}

#[test]
fn a_client_that_was_never_given_a_picture_has_nothing_to_send() {
    let mut client = Client::new_virtual(picture_caps());
    assert_eq!(client.between_frames().unwrap(), Again::Idle);
    client.present(screen("text", &[]), true).unwrap();
    assert_eq!(client.between_frames().unwrap(), Again::Idle);
    assert_eq!(client.redraws()[0].sent, b"");
}
