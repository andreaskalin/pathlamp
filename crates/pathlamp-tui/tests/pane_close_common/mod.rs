//! Shared by the tests of the place kept over the directory pane and the
//! help (pane-close-place): a document whose long line wraps, a viewer
//! with the cursor on the fourth row of that line, and one round trip
//! (open, something between, a resize, close) compared with the place
//! before it, or with a viewer that had only the resize.
#![allow(dead_code)]

use pathlamp_tui::EventLoop;
use serde_json::json;

use crate::column_motions_common::*;
use crate::mouse_select_common::*;

pub const WIDTH: u16 = 30;
pub const HEIGHT: u16 = 12;

/// A line of 30 words, `Lw01` to `Lw30` (the tag is the line's), a space
/// after each: six words a row at 30 columns, so five rows, and the
/// fourth row starts with word 19, which starts at character 91.
pub fn long(tag: &str) -> String {
    let words: Vec<String> = (1..=30).map(|n| format!("{tag}w{n:02}")).collect();
    words.join(" ") + "\n"
}

/// The character the cursor is placed at: the first of word 19, the
/// start of the fourth row of the line `L` at 30 columns.
pub const COL: usize = 91;

/// Three long lines above, the long line `L`, and 37 short ones. Markdown
/// has a blank line between the paragraphs.
pub fn text(md: bool) -> String {
    let sep = if md { "\n" } else { "" };
    let mut text = String::new();
    for n in 1..=3 {
        text.push_str(&long(&format!("A{n}")));
        text.push_str(sep);
    }
    text.push_str(&long("L"));
    text.push_str(sep);
    for n in 4..=40 {
        text.push_str(&format!("plain {n}\n{sep}"));
    }
    text
}

/// The source line of `L`.
pub fn line_of_l(md: bool) -> usize {
    if md { 7 } else { 4 }
}

pub fn name(md: bool) -> &'static str {
    if md { "doc.md" } else { "doc.txt" }
}

#[derive(Clone, Copy, Debug)]
pub enum Top {
    /// The screen begins at a line's first row.
    Line,
    /// The screen begins on the fourth row of the line above `L`.
    Middle,
}

/// What the reader sees: where the cursor is, the top and the rows of
/// the document area.
#[derive(Debug, PartialEq)]
pub struct Seen {
    pub index: usize,
    pub line: usize,
    pub col: Option<usize>,
    pub top: usize,
    pub rows: Vec<String>,
}

impl Seen {
    /// The text of the row the cursor is on.
    pub fn cursor_row(&self) -> &str {
        &self.rows[self.index - self.top]
    }

    /// The row of the screen the cursor is on, from 0 at the top of the
    /// document area.
    pub fn screen_row(&self) -> usize {
        self.index - self.top
    }
}

pub fn seen(view: &mut EventLoop) -> Seen {
    let at = report(view);
    let mut rows: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    // Not the status row, nor the breadcrumbs, which name the temporary
    // directory of each viewer.
    rows.pop();
    rows.remove(0);
    Seen {
        index: num(&at, "index"),
        line: num(&at, "line"),
        col: at["col"].as_u64().map(|col| col as usize),
        top: ok(view, "view.info", json!({}))["top"].as_u64().unwrap() as usize,
        rows,
    }
}

/// A viewer with the cursor on the fourth row of the line `L`, the
/// cursor mode on or off, and the top as asked; the premises asserted.
pub fn prepared(md: bool, top: Top, cursor_mode: bool) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(&text(md), name(md), WIDTH, HEIGHT);
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": line_of_l(md) }),
    );
    if let Top::Middle = top {
        ok(
            &mut view,
            "view.scroll",
            json!({ "unit": "line", "count": -2 }),
        );
    }
    column_on(&mut view);
    assert_eq!(place(&mut view, line_of_l(md), COL), (line_of_l(md), COL));
    if !cursor_mode {
        column_off(&mut view);
    }
    let at = seen(&mut view);
    let label = format!("{} {top:?}: {at:?}", name(md));
    assert!(
        at.cursor_row().starts_with("Lw19 Lw20"),
        "the cursor is on the fourth row of the line: {label}"
    );
    assert!(
        at.screen_row() >= 3 && at.rows[at.screen_row() - 3].starts_with("Lw01 Lw02"),
        "the line's first row is three rows above the cursor's: {label}"
    );
    match top {
        Top::Line => {}
        Top::Middle => assert!(
            at.rows[0].starts_with("A3w") && !at.rows[0].contains("w01"),
            "the screen begins in the middle of a wrapped line: {label}"
        ),
    }
    assert_eq!(at.col.is_some(), cursor_mode, "the cursor mode: {label}");
    (view, tmp)
}

pub type Act = fn(&mut EventLoop);

pub fn resize(view: &mut EventLoop, width: u16) {
    ok(
        view,
        "view.resize",
        json!({ "width": width, "height": HEIGHT }),
    );
}

/// One round trip. `there` opens the pane or the help, `between` is
/// what the reader does while it is open, the terminal is resized to
/// `width` if given, and `back` closes it. `col` says whether the column
/// is compared (the cursor mode survives).
pub fn round_trip(
    md: bool,
    top: Top,
    cursor_mode: bool,
    width: Option<u16>,
    steps: (Act, Act, Act),
    col: bool,
) {
    let (there, between, back) = steps;
    let label = format!(
        "{} top {top:?} mode {cursor_mode} resize {width:?}",
        name(md)
    );
    let (mut view, _tmp) = prepared(md, top, cursor_mode);
    let before = seen(&mut view);
    there(&mut view);
    between(&mut view);
    if let Some(width) = width {
        resize(&mut view, width);
    }
    back(&mut view);
    let after = seen(&mut view);
    let wanted = match width {
        None => before,
        Some(width) => {
            // The reference: the same resize, no pane and no help.
            let (mut reference, _tmp) = prepared(md, top, cursor_mode);
            resize(&mut reference, width);
            let wanted = seen(&mut reference);
            assert!(
                wanted.cursor_row().contains("Lw19"),
                "the reference keeps the text under the cursor: {label}: {wanted:?}"
            );
            assert_eq!(
                wanted.screen_row(),
                before.screen_row(),
                "the reference keeps the cursor's row of the screen: {label}"
            );
            wanted
        }
    };
    assert_eq!(after.line, wanted.line, "the line: {label}");
    assert_eq!(
        after.index,
        wanted.index,
        "the row the cursor is on ({:?} wanted, {:?} shown): {label}",
        wanted.cursor_row(),
        after.cursor_row()
    );
    assert_eq!(after.top, wanted.top, "the top: {label}");
    assert_eq!(after.rows, wanted.rows, "the screen: {label}");
    if col {
        assert_eq!(after.col, wanted.col, "the column: {label}");
    }
}

pub fn nothing(_: &mut EventLoop) {}

// ---- the directory pane --------------------------------------------------

pub fn open_by_command(view: &mut EventLoop) {
    ok(view, "pane.open", json!({ "name": "dir" }));
}

pub fn close_by_command(view: &mut EventLoop) {
    ok(view, "pane.close", json!({}));
}

pub fn open_without_focus(view: &mut EventLoop) {
    ok(view, "pane.open", json!({ "name": "dir", "focus": false }));
}

pub fn close_named(view: &mut EventLoop) {
    ok(view, "pane.close", json!({ "name": "dir" }));
}

pub fn dash(view: &mut EventLoop) {
    key(view, "-");
}

pub fn dash_escape(view: &mut EventLoop) {
    key(view, "-");
    key(view, "esc");
}

pub fn move_in_the_pane(view: &mut EventLoop) {
    key(view, "j");
}

pub const BY_COMMAND: (Act, Act, Act) = (open_by_command, nothing, close_by_command);
pub const BY_KEYS: (Act, Act, Act) = (dash, nothing, dash);
pub const BY_KEYS_VIA_THE_DOCUMENT: (Act, Act, Act) = (dash_escape, nothing, dash);
pub const WITH_A_MOTION: (Act, Act, Act) = (dash, move_in_the_pane, dash);
pub const WITHOUT_FOCUS: (Act, Act, Act) = (open_without_focus, nothing, close_named);

pub const FIXTURES: [bool; 2] = [false, true];

// ---- the help --------------------------------------------------------------

pub fn f1(view: &mut EventLoop) {
    key(view, "f1");
}

pub fn q(view: &mut EventLoop) {
    key(view, "q");
}

pub fn g_question(view: &mut EventLoop) {
    key(view, "g");
    key(view, "?");
}

pub fn help_by_command(view: &mut EventLoop) {
    ok(view, "help.open", json!({}));
}

pub fn back_by_command(view: &mut EventLoop) {
    ok(view, "nav.back", json!({}));
}

pub fn scroll_the_help(view: &mut EventLoop) {
    key(view, "j");
    key(view, "j");
    key(view, "j");
    key(view, "space");
}

pub fn in_help(view: &mut EventLoop) -> bool {
    ok(view, "doc.info", json!({}))["kind"] == "help"
}

pub const F1_Q: (Act, Act, Act) = (f1, nothing, q);
pub const F1_F1: (Act, Act, Act) = (f1, nothing, f1);
pub const G_QUESTION: (Act, Act, Act) = (g_question, nothing, g_question);
pub const COMMAND_AND_BACK: (Act, Act, Act) = (help_by_command, nothing, back_by_command);
pub const SCROLLED: (Act, Act, Act) = (f1, scroll_the_help, q);

// ---- what must not change ----------------------------------------------------

pub fn path_of(view: &mut EventLoop) -> String {
    ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub fn outline_lines(view: &mut EventLoop) -> Vec<usize> {
    let outline = ok(view, "doc.outline", json!({}));
    outline["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|heading| heading["location"]["pos"]["line"].as_u64().unwrap() as usize)
        .collect()
}

pub const HEADED: &str =
    "# One\n\nfirst words\n\n## Two\n\nsecond words\n\n## Three\n\nthird words\n";

pub fn headed() -> (EventLoop, tempfile::TempDir) {
    selecting(HEADED, "headed.md", WIDTH, HEIGHT)
}
