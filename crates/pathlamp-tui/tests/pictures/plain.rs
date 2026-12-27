//! A client that shows no picture writes byte for byte what it wrote before
//! there were any, whether its terminal could show one or not.

use std::fmt::Write;

use pathlamp_term::Caps;
use pathlamp_term::pictures::Placement;
use pathlamp_tui::{Client, Screen};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use crate::common::{picture, picture_caps, plain_caps, whole};

/// The frames of a client: the screen, and whether all of it is wanted.
fn frames() -> Vec<(Screen, bool)> {
    let green = Style::default().fg(Color::Rgb(1, 200, 3));
    let bold = Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED);
    let of = |width, rows: &[(&str, Style)]| {
        let mut buffer = Buffer::empty(Rect::new(0, 0, width, 5));
        for (y, (text, style)) in (0..).zip(rows) {
            buffer.set_string(1, y, text, *style);
        }
        Screen::from(buffer)
    };
    let plain = Style::default();
    let first = of(14, &[("a title", bold), ("some text", plain)]);
    let second = of(
        14,
        &[("a title", bold), ("same text", green), ("漢字 é", plain)],
    );
    let mut linked = second.clone();
    linked.link(1, 1, 4, "https://example.org/a");
    let wide = of(20, &[("a title", bold), ("same text", green)]);
    vec![
        (first.clone(), false),
        (first.clone(), false),
        (second, false),
        (linked.clone(), false),
        (linked.clone(), true),
        (first, false),
        (wide.clone(), false),
        (wide, false),
    ]
}

/// What a client of `caps` writes for [`frames`], each of which shows
/// `placements` moved a row down from the one before.
fn written(caps: Caps, placements: &[Placement]) -> String {
    let mut client = Client::new_virtual(caps);
    let mut written = String::new();
    for (n, (mut screen, full)) in (0..).zip(frames()) {
        for placement in placements {
            let mut placement = placement.clone();
            placement.y += n % 2;
            screen.show_picture(placement);
        }
        let before = client.redraw_count();
        client.present(screen, full).unwrap();
        crate::common::send_all(&mut client);
        writeln!(written, "frame {n}").unwrap();
        for redraw in &client.redraws()[before..] {
            let bytes = String::from_utf8(redraw.bytes.clone()).unwrap();
            writeln!(written, "full {}, rows {:?}", redraw.full, redraw.lines).unwrap();
            for run in bytes.split_inclusive('m') {
                writeln!(written, "  {}", run.escape_debug()).unwrap();
            }
            assert_eq!(redraw.sent, b"");
        }
    }
    written
}

#[test]
fn a_client_without_pictures_writes_byte_for_byte_what_it_wrote() {
    insta::assert_snapshot!(written(plain_caps(), &[]));
}

#[test]
fn a_terminal_that_could_show_pictures_is_sent_the_same_while_there_are_none() {
    assert_eq!(written(picture_caps(), &[]), written(plain_caps(), &[]));
}

/// Not even an empty frame for a picture that moved.
#[test]
fn a_terminal_that_shows_no_pictures_is_sent_the_same_when_there_are_some() {
    let placements = [whole(&picture(4, 2, 500), 2, 2)];
    let expected = written(plain_caps(), &[]);
    assert_eq!(written(plain_caps(), &placements), expected);
    let no_cell_size = Caps {
        cell_size: None,
        ..picture_caps()
    };
    assert_eq!(written(no_cell_size, &placements), expected);
}
