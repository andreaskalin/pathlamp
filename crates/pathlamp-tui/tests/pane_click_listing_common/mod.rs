//! Shared by the tests of a click in the directory pane: a viewer on a
//! directory of thirty files, the pane's listing as the screen has it, and
//! the places of the pane and the document. The document is that listing too,
//! or a file of the directory.
//!
//! The viewer is 60 columns by 12 rows: 10 rows of the document, and in the
//! pane, below its title, 9 of its listing, rows 3 to 11 of the screen.

use pathlamp_core::Session;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;
use tempfile::TempDir;

pub use crate::mouse_common::*;

/// The entries of the directory, `f00` to `f29`.
pub const FILES: u64 = 30;
/// The rows of the pane's listing.
pub const ROWS: u16 = 9;
/// The screen row, from 1, of the listing's first row.
pub const FIRST: u16 = 3;
/// The column the pane is clicked in.
pub const COL: u16 = 6;
/// The entry of the file [`beside_file`] shows as the document.
pub const FILE: u64 = 15;

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

pub fn name(index: u64) -> String {
    format!("f{index:02}")
}

/// A directory of [`FILES`] files and nothing else.
pub fn listed() -> TempDir {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-pane-click-")
        .tempdir()
        .unwrap();
    for index in 0..FILES {
        std::fs::write(dir.path().join(name(index)), "x\n").unwrap();
    }
    dir
}

/// A viewer started on the directory `dir`, the pane closed, with `margin`
/// lines kept around the cursor.
pub fn on_directory(dir: &TempDir, margin: usize) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), SIZE);
    view.view_mut().set_margin(margin);
    let path = json!({"path": dir.path().to_str().unwrap()});
    ok(&mut view, "dir.open", path);
    view.draw().unwrap();
    view
}

/// Puts what has the focus `down` lines below its first line, and its cursor
/// on line `on`, both from 0; `on` must be far enough inside the screen that
/// the top stays.
pub fn place(view: &mut EventLoop, down: u64, on: u64) {
    ok(view, "view.goto", json!({"target": "top"}));
    // The cursor keeps its margin, so the top may need some steps more.
    for _ in 0..4 {
        let count = down - top(view);
        ok(view, "view.scroll", json!({"unit": "line", "count": count}));
        if top(view) == down {
            break;
        }
    }
    ok(view, "view.cursor", json!({ "index": on }));
    assert_eq!(top(view), down, "placed on {on}");
}

/// The rows of the pane's listing, without the cursor's marker.
pub fn listing(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[usize::from(FIRST - 1)..usize::from(FIRST - 1 + ROWS)]
        .iter()
        .map(|row| {
            let pane: String = row.chars().take_while(|&c| c != '│').collect();
            pane.trim_start_matches('>').trim().to_owned()
        })
        .collect()
}

/// The listing from entry `top` on, as the pane draws it.
pub fn listing_from(top: u64) -> Vec<String> {
    (top..FILES).take(usize::from(ROWS)).map(name).collect()
}

/// The rows of the document area, right of the open pane.
pub fn document(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1]
        .iter()
        .map(|row| row.split_once('│').unwrap().1.to_owned())
        .collect()
}

/// How the focus leaves the pane so that the document shows its listing.
#[derive(Debug, Clone, Copy)]
pub enum Left {
    /// The pane is closed, and opened again without the focus.
    Closed,
    /// The focus moves to the table of contents.
    Contents,
}

/// A viewer with the listing in the pane `pane` lines down, its cursor on
/// entry `on`, and the same listing as the document, not yet moved.
pub fn both(dir: &TempDir, margin: usize, left: Left, pane: u64, on: u64) -> EventLoop {
    let mut view = on_directory(dir, margin);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    place(&mut view, pane, on);
    match left {
        Left::Closed => {
            ok(&mut view, "pane.close", json!({"name": "dir"}));
            ok(
                &mut view,
                "pane.open",
                json!({"name": "dir", "focus": false}),
            );
        }
        Left::Contents => {
            ok(&mut view, "pane.open", json!({"name": "toc"}));
        }
    }
    view
}

/// A viewer with the file of entry [`FILE`], sixty lines of it, as the
/// document, twenty lines down, and the directory in the pane, without the
/// focus, `pane` lines down with its cursor on entry `on`.
pub fn beside_file(dir: &TempDir, margin: usize, pane: u64, on: u64) -> EventLoop {
    let path = dir.path().join(name(FILE));
    let text: String = (0..60).map(|i| format!("line {i}\n")).collect();
    std::fs::write(&path, text).unwrap();
    let mut view = viewing_path(&path, SIZE, true);
    view.view_mut().set_margin(margin);
    place(&mut view, 20, 24);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    place(&mut view, pane, on);
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    view
}
