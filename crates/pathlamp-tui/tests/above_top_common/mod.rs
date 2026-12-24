//! Shared by the tests of a reload that moves the cursor's character
//! above the top of the screen (reload-character-above-top, release 2).
//!
//! The fixture is four short paragraphs and then one of `keep`, `gone`
//! and [`LINE`]; the reload takes `gone` away. The view is scrolled past
//! the end before the cursor is placed, so that the cursor's row is the
//! top of the screen.
#![allow(dead_code)]

use crate::column_motions_common::*;
use crate::mouse_select_common::*;
use crate::reload_while_typing_common::reload;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

/// The line the cursor is in; `zeta` begins at character 16.
pub const LINE: &str = "abcd efgh ijkl zeta mnop qrst uvwx yzab cdef ghij";
pub const ZETA: usize = 16;

/// Three lines to take away.
pub const GONE: [&str; 3] = ["one two three", "four five six", "seven"];

fn text(keep: &[&str], gone: &[&str]) -> String {
    let mut text: String = (1..=4).map(|n| format!("p{n}\n\n")).collect();
    for line in keep.iter().chain(gone).chain(&[LINE, "last words"]) {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\ntail\n\ntail\n\ntail\n");
    text
}

/// The cursor on character `col` of the line that is [`LINE`], a reload
/// without the `gone` lines above it, with a selection begun at the cursor
/// if `selecting_too`. Returns the viewer and the line the cursor is to be
/// on.
pub struct Case<'a> {
    pub name: &'a str,
    pub size: (u16, u16),
    pub keep: &'a [&'a str],
    pub gone: &'a [&'a str],
    pub line: &'a str,
    pub col: usize,
    pub selection: bool,
}

/// Whether the cursor's row is on a screen `height` rows high (one for
/// the breadcrumbs and one for the status).
pub fn on_screen(view: &mut EventLoop, height: u16) -> bool {
    let row = num(&report(view), "index") as u64;
    let top = top(view);
    (top..top + u64::from(height) - 2).contains(&row)
}

/// Runs `case` and returns where the cursor is wanted and where it is,
/// both as (line, column, on the screen).
pub fn run(case: &Case) -> ((usize, usize, bool), (usize, usize, bool)) {
    let whole = |gone: &[&str]| text(case.keep, gone).replace(LINE, case.line);
    let (mut view, _tmp): (EventLoop, TempDir) =
        selecting(&whole(case.gone), case.name, case.size.0, case.size.1);
    column_on(&mut view);
    if case.name != "a.md" {
        let wrap = json!({ "name": "view.wrap", "value": true });
        ok(&mut view, "config.set", wrap);
    }
    let line = 9 + case.keep.len() + case.gone.len();
    let past = json!({ "unit": "line", "count": 60 });
    ok(&mut view, "view.scroll", past);
    assert_eq!(place(&mut view, line, case.col), (line, case.col));
    if case.selection {
        ok(&mut view, "sel.start", json!({ "mode": "char" }));
    }
    reload(&mut view, &whole(&[]));
    let (at_line, at_col) = here(&mut view);
    let shown = on_screen(&mut view, case.size.1);
    (
        (line - case.gone.len(), case.col, true),
        (at_line, at_col, shown),
    )
}

/// [`run`] on the story's screen of 25 by 7, the cursor in `zeta`.
pub fn zeta(name: &str, keep: &[&str], selection: bool) {
    let (wanted, got) = run(&Case {
        name,
        size: (25, 7),
        keep,
        gone: &GONE,
        line: LINE,
        col: ZETA,
        selection,
    });
    assert_eq!(got, wanted, "(line, column, on the screen)");
}
