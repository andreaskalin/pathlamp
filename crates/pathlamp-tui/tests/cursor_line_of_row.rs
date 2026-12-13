//! The status line and `view.info` name the line the cursor was placed
//! at while that line lies inside the cursor's row: after `nav.goto
//! line=4`, the second source line of a joined paragraph, they say 4,
//! not 3, the first line the row holds. A motion that moves the row
//! gives the row's first line again.

mod mouse_common;

use mouse_common::{caps, file, ok};
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;

/// Lines 3 and 4 are one paragraph, drawn as one row at 60 columns, and
/// so are lines 7 and 8.
const JOINED: &str = "# Title\n\nalpha beta gamma\ndelta epsilon zeta\n\nmiddle\n\none two three\nfour five six\n\nlast\n";

fn viewing(text: &str) -> (EventLoop, String, tempfile::TempDir) {
    let (tmp, path) = file("doc.md", text);
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(
        session,
        Client::new_virtual(caps(false)),
        Size {
            width: 60,
            height: 12,
        },
    );
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, path.to_str().unwrap().to_string(), tmp)
}

fn cursor(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["cursor"].as_u64().unwrap()
}

/// The `N/M` the status line shows, as the text before the slash.
fn status_line(view: &mut EventLoop) -> u64 {
    let screen = ok(view, "view.render", json!({}));
    let rows = screen["lines"].as_array().unwrap();
    let last = rows.iter().rev().find_map(|row| {
        let text = row.as_str()?;
        let (before, _) = text.rsplit_once('/')?;
        before.rsplit(' ').next()?.parse::<u64>().ok()
    });
    last.unwrap_or_else(|| panic!("no N/M in {screen}"))
}

fn go(view: &mut EventLoop, path: &str, line: u64) {
    ok(view, "nav.goto", json!({"path": path, "line": line}));
}

#[test]
fn goto_the_second_line_of_a_joined_row_reports_that_line() {
    let (mut view, path, _tmp) = viewing(JOINED);
    go(&mut view, &path, 4);
    assert_eq!(cursor(&mut view), 4);
    assert_eq!(status_line(&mut view), 4);
}

#[test]
fn goto_the_first_line_of_a_joined_row_reports_that_line() {
    let (mut view, path, _tmp) = viewing(JOINED);
    go(&mut view, &path, 8);
    go(&mut view, &path, 3);
    assert_eq!(cursor(&mut view), 3);
    assert_eq!(status_line(&mut view), 3);
}

#[test]
fn a_row_reached_by_a_motion_reports_its_first_line() {
    let (mut view, path, _tmp) = viewing(JOINED);
    go(&mut view, &path, 4);
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 1, "unit": "line"}),
    );
    let down = cursor(&mut view);
    assert_eq!(down, 5, "the next row is the empty line 5");
    ok(
        &mut view,
        "view.scroll",
        json!({"count": -1, "unit": "line"}),
    );
    assert_eq!(cursor(&mut view), 3, "back on the row: its first line");
    assert_eq!(status_line(&mut view), 3);
}

#[test]
fn the_column_cursors_character_names_its_line_in_a_joined_row() {
    let (mut view, _, _tmp) = viewing(JOINED);
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(&mut view, "view.cursor", json!({"line": 4, "col": 7}));
    assert_eq!(cursor(&mut view), 4);
    assert_eq!(status_line(&mut view), 4);
}
