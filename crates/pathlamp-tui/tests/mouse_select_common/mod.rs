//! Shared by the mouse selection tests: a viewer with mouse reporting on
//! and a recording stand-in for `clip.copy`, gestures built from cells,
//! and readers for the selection, the copies and the message line.
//!
//! A drag as the terminal layer delivers it is a run of `Motion` events
//! (one per motion report with the button held, each `from` the press
//! cell `to` the pointer) and, at the release, one `Drag` from the press
//! cell to the release cell, or a `Click` when both are the same cell.
#![allow(dead_code)]

use std::cell::RefCell;
use std::path::Path;

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::mouse_common::read_whole;
pub use crate::mouse_common::*;

/// The cap of one `clip.copy`, as the real command has it.
pub const CAP: usize = 74_994;

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static REFUSE: RefCell<bool> = const { RefCell::new(false) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
    #[serde(default)]
    #[allow(dead_code)]
    truncate: bool,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
    truncated: bool,
}

/// A stand-in for the `clip.copy` of the `pathlamp` crate: records the
/// text, and refuses (1003 `clip.too_large`) above the cap or while
/// [`refuse_copies`] is on.
pub fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            if params.text.len() > CAP || REFUSE.with(|refuse| *refuse.borrow()) {
                return Err(Error::not_permitted(
                    "clip.too_large",
                    "the text is more than one copy takes",
                ));
            }
            COPIED.with(|copied| copied.borrow_mut().push(params.text.clone()));
            Ok(Sent {
                bytes: params.text.len(),
                truncated: false,
            })
        },
    )
}

/// What `clip.copy` was handed since the viewer was made.
pub fn copied() -> Vec<String> {
    COPIED.with(|copied| copied.borrow().clone())
}

/// Makes the stand-in refuse every copy (or stop refusing).
pub fn refuse_copies(on: bool) {
    REFUSE.with(|refuse| *refuse.borrow_mut() = on);
}

/// A viewer on `text` saved as `name`, `width` by `height` cells, mouse
/// reporting on, the recording `clip.copy` registered and `copied()`
/// emptied.
pub fn selecting(text: &str, name: &str, width: u16, height: u16) -> (EventLoop, TempDir) {
    COPIED.with(|copied| copied.borrow_mut().clear());
    REFUSE.with(|refuse| *refuse.borrow_mut() = false);
    let (dir, path) = file(name, text);
    (selecting_path(&path, width, height), dir)
}

pub fn selecting_path(path: &Path, width: u16, height: u16) -> EventLoop {
    COPIED.with(|copied| copied.borrow_mut().clear());
    let mut session = Session::with_extensions(&[pathlamp_tui::register, stand_in_clip_copy]);
    // Else a file a test rewrites and reloads is reloaded once more, when
    // its watcher has heard of it.
    no_watch::unwatched(&mut session);
    let size = Size { width, height };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(true)), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    read_whole(&mut event_loop);
    event_loop.draw().unwrap();
    event_loop
}

/// A viewer wide enough for the message line to hold a message beside
/// the long temporary path.
pub fn selecting_wide(text: &str, name: &str) -> (EventLoop, TempDir) {
    selecting(text, name, 200, 14)
}

/// Sets `tui.copy_on_select`.
pub fn copy_on_select(view: &mut EventLoop, on: bool) {
    ok(
        view,
        "config.set",
        json!({ "name": "tui.copy_on_select", "value": on }),
    );
}

pub fn toggle(view: &mut EventLoop, name: &str) {
    ok(view, "config.toggle", json!({ "name": name }));
}

pub type Cell = (u16, u16);

/// The press of a drag and the motion up to `to`.
pub fn motion(view: &mut EventLoop, from: Cell, to: Cell) {
    mouse(
        view,
        Mouse::Motion {
            button: MouseButton::Left,
            from,
            to,
        },
    );
}

/// The release of a drag: the gesture the terminal layer delivers when
/// the button goes up at `to` after a press at `from`.
pub fn release(view: &mut EventLoop, from: Cell, to: Cell) {
    if from == to {
        click(view, from.0, from.1);
    } else {
        mouse(
            view,
            Mouse::Drag {
                button: MouseButton::Left,
                from,
                to,
            },
        );
    }
}

/// A whole drag as the terminal delivers it: motion reports at the
/// cells of a straight path from `from` to `to` (column first, then
/// row), then the release.
pub fn drag(view: &mut EventLoop, from: Cell, to: Cell) {
    let mut at = from;
    while at != to {
        if at.0 != to.0 {
            at.0 = if at.0 < to.0 { at.0 + 1 } else { at.0 - 1 };
        } else {
            at.1 = if at.1 < to.1 { at.1 + 1 } else { at.1 - 1 };
        }
        if at != to {
            motion(view, from, at);
        }
    }
    release(view, from, to);
}

/// A drag with no motion report between the press and the release.
pub fn drag_jump(view: &mut EventLoop, from: Cell, to: Cell) {
    release(view, from, to);
}

/// The text of the selection, or `None` when there is none.
pub fn selected(view: &mut EventLoop) -> Option<String> {
    dispatch(view, "sel.get", json!({}))
        .ok()
        .map(|got| got["text"].as_str().unwrap().to_owned())
}

/// The selection's source offsets, or `None`.
pub fn sel_range(view: &mut EventLoop) -> Option<(usize, usize)> {
    let got = dispatch(view, "sel.get", json!({})).ok()?;
    Some((
        usize::try_from(got["range"]["start"]["offset"].as_u64().unwrap()).unwrap(),
        usize::try_from(got["range"]["end"]["offset"].as_u64().unwrap()).unwrap(),
    ))
}

/// What `doc.text` returns for the byte range of the open document.
pub fn doc_text(view: &mut EventLoop, start: usize, end: usize) -> String {
    let path = ok(view, "session.info", json!({}))["location"]["path"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        view,
        "doc.text",
        json!({"path": path, "range": {"start": {"offset": start}, "end": {"offset": end}}}),
    )["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub fn set(view: &mut EventLoop, start: usize, end: usize) {
    ok(
        view,
        "sel.set",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    );
}

/// The cell `(col, row)` (1-based) is drawn in the selection style.
pub fn highlighted(view: &EventLoop, cell: Cell) -> bool {
    view.front_end()
        .style_at(cell.0 - 1, cell.1 - 1)
        .is_some_and(|style| style.reverse)
}

/// Every highlighted cell of the document rows of a `width` by `height`
/// screen, row by row, as 1-based cells. The breadcrumbs row and the
/// status row are left out: they are drawn reversed whatever is selected.
pub fn highlight(view: &EventLoop, width: u16, height: u16) -> Vec<Cell> {
    let mut cells = Vec::new();
    for y in 1..height.saturating_sub(1) {
        for x in 0..width {
            if highlighted(view, (x + 1, y + 1)) {
                cells.push((x + 1, y + 1));
            }
        }
    }
    cells
}

pub fn raw_value(view: &mut EventLoop, method: &str) -> Value {
    ok(view, method, json!({}))
}

/// Whether nothing is reversed but the one cell of the cursor line on a row
/// that draws no text.
pub fn only_the_cursor_line(view: &mut EventLoop, width: u16, height: u16) -> bool {
    let cursor = ok(view, "view.cursor", json!({}));
    let top = ok(view, "view.info", json!({}))["top"].as_u64().unwrap();
    let row = cursor["index"].as_u64().unwrap() - top + 2;
    let text = screen(view).swap_remove(usize::try_from(row - 1).unwrap());
    let blank = text.trim_matches(['│', ' ']).is_empty();
    match highlight(view, width, height)[..] {
        [] => true,
        [(_, y)] => blank && u64::from(y) == row,
        _ => false,
    }
}
