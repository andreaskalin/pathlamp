//! Shared by the tests of a typed line number
//! (one-row-for-a-blank-line, release 5): the ways to a line, and where
//! each leaves the cursor.

#![allow(dead_code)]

use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::column_motions_common::{column_off, column_on, report};
use crate::mouse_select_common::{info, ok, selecting};

/// An ordinary screen and a small one.
pub const SCREENS: [(u16, u16); 2] = [(40, 12), (20, 4)];

/// The ways to a line: a jump, `10G`, and `view.cursor` without and with
/// a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Jump,
    Typed,
    Cursor,
    CursorCol(usize),
}

pub const TYPED: [Way; 4] = [
    Way::Typed,
    Way::Cursor,
    Way::CursorCol(1),
    Way::CursorCol(5),
];

pub fn viewer(text: &str, name: &str, (width, height): (u16, u16)) -> (EventLoop, TempDir) {
    selecting(text, name, width, height)
}

pub fn number(value: &Value) -> usize {
    usize::try_from(value.as_u64().unwrap_or_else(|| panic!("{value}"))).unwrap()
}

pub fn jump(view: &mut EventLoop, line: usize) {
    let path = ok(view, "doc.info", json!({}))["path"].clone();
    ok(view, "nav.goto", json!({ "path": path, "line": line }));
}

pub fn go(view: &mut EventLoop, way: Way, line: usize) {
    match way {
        Way::Jump => jump(view, line),
        Way::Typed => {
            ok(
                view,
                "view.goto",
                json!({ "target": "line", "value": line }),
            );
        }
        Way::Cursor => {
            ok(view, "view.cursor", json!({ "line": line }));
        }
        Way::CursorCol(col) => {
            ok(view, "view.cursor", json!({ "line": line, "col": col }));
        }
    }
}

/// Puts the view on line `from`, the cursor mode on or off, and goes to
/// `line` by `way`.
pub fn brought(view: &mut EventLoop, mode: bool, from: usize, way: Way, line: usize) {
    column_off(view);
    jump(view, from);
    if mode {
        column_on(view);
    }
    go(view, way, line);
}

/// Where the cursor is: its row, and the line that `view.cursor`,
/// `view.info` and `session.info` name. The row is on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub row: usize,
    pub line: usize,
    pub info: usize,
    pub session: usize,
}

pub fn at(view: &mut EventLoop) -> At {
    let cursor = report(view);
    let info = info(view);
    let session = ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone();
    let at = At {
        row: number(&cursor["index"]),
        line: number(&cursor["line"]),
        info: number(&info["cursor"]),
        session: number(&session),
    };
    let (top, rows) = (number(&info["top"]), number(&info["document"]["rows"]));
    assert!(
        (top..top + rows).contains(&at.row),
        "row {} is not among the {rows} from {top}",
        at.row
    );
    at
}
