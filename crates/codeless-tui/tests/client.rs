//! A client turns a ratatui buffer into frame output through
//! `codeless_term::frame`: all of it on a full redraw, only the changed
//! cells otherwise, in runs of one style.

use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::Client;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Ansi256),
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

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn the_first_frame_is_a_full_redraw() {
    let mut client = Client::new_virtual(caps());
    client.present(buffer(&["ab"]), false).unwrap();
    let redraw = &client.redraws()[0];
    assert!(redraw.full);
    assert_eq!(redraw.lines.len(), 2);
    let out = text(&redraw.bytes);
    assert!(out.contains("\x1b[2J"), "{out:?}");
    assert!(out.contains("ab      "), "{out:?}");
}

#[test]
fn an_unchanged_buffer_draws_nothing() {
    let mut client = Client::new_virtual(caps());
    client.present(buffer(&["ab"]), false).unwrap();
    client.present(buffer(&["ab"]), false).unwrap();
    assert_eq!(client.redraws().len(), 1);
}

#[test]
fn a_partial_redraw_writes_only_the_changed_cells() {
    let mut client = Client::new_virtual(caps());
    client.present(buffer(&["abcd", "wxyz"]), false).unwrap();
    client.present(buffer(&["abXY", "wxyz"]), false).unwrap();
    let redraw = &client.redraws()[1];
    assert!(!redraw.full);
    let out = text(&redraw.bytes);
    // Row 1, column 3 (one-based): the two changed cells, in one run.
    assert!(out.contains("\x1b[1;3H"), "{out:?}");
    assert!(out.ends_with("XY\x1b[0m"), "{out:?}");
    assert!(!out.contains("\x1b[2J") && !out.contains("wxyz"), "{out:?}");
}

#[test]
fn a_forced_full_redraw_repaints_an_unchanged_buffer() {
    let mut client = Client::new_virtual(caps());
    client.present(buffer(&["ab"]), false).unwrap();
    client.present(buffer(&["ab"]), true).unwrap();
    assert_eq!(client.redraws().len(), 2);
    assert!(client.redraws()[1].full);
}

#[test]
fn cell_styles_reach_the_frame() {
    let mut buffer = buffer(&[]);
    let bold_red = Style::default().fg(Color::Red).add_modifier(Modifier::BOLD);
    buffer.set_string(0, 0, "R", bold_red);
    let mut client = Client::new_virtual(caps());
    client.present(buffer, false).unwrap();
    let out = text(&client.redraws()[0].bytes);
    assert!(out.contains("\x1b[38;5;1m\x1b[1mR"), "{out:?}");
}

#[test]
fn a_wide_character_and_its_neighbour_form_one_run() {
    let mut client = Client::new_virtual(caps());
    client.present(buffer(&["日x"]), false).unwrap();
    let out = text(&client.redraws()[0].bytes);
    assert!(out.contains("日x"), "{out:?}");
}

#[test]
fn style_at_is_the_shown_cell_style_degraded_to_the_caps() {
    let mut buffer = buffer(&[]);
    let orange = Style::default()
        .fg(Color::Rgb(250, 130, 10))
        .add_modifier(Modifier::BOLD);
    buffer.set_string(0, 0, "H", orange);
    let mut client = Client::new_virtual(caps());
    assert_eq!(client.style_at(0, 0), None);
    client.present(buffer, false).unwrap();
    let expected = codeless_theme::Style {
        fg: Some(codeless_theme::Color::Indexed(208)),
        bold: true,
        ..codeless_theme::Style::default()
    };
    assert_eq!(client.style_at(0, 0), Some(expected));
    assert_eq!(client.style_at(8, 0), None);
}
