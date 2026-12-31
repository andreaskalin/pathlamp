//! Shared by the tests of copying a drawing (markdown 6, mermaid-copy): a
//! viewer whose copies are recorded, where the diagrams are in a text, and
//! which rows of their frames are painted as selected.
//!
//! A test program that uses it has `draw_common`, `mouse_common` (which is
//! in the former) and `mouse_select_common` at its root.
#![allow(dead_code)]

use std::ops::Range;

use pathlamp_theme::Underline;
use pathlamp_tui::{EventLoop, Size, Viewing};
use serde_json::json;

use crate::draw_common::*;
use crate::mouse_select_common::{copied, doc_text, highlighted, sel_range, stand_in_clip_copy};

/// A viewer on `text` with a mouse, whose copies [`copied`] has; its
/// drawings may still be under way.
pub fn copying_with(text: &str, setup: Setup) -> Viewer {
    let setup = Setup {
        caps: caps(true),
        ..setup
    };
    viewer_with(text, setup, &[pathlamp_tui::register, stand_in_clip_copy])
}

/// [`copying_with`] at the default size, everything drawn.
pub fn copying(text: &str) -> Viewer {
    let mut v = copying_with(text, Setup::default());
    settle(&mut v.view);
    v
}

/// A diagram as [`fenced`] writes it, without its last line end: what a
/// block's source is.
pub fn block(source: &str) -> String {
    fenced(source).trim_end().to_owned()
}

/// Two diagrams and a line of text before, between and after:
///
/// ```text
/// 1 above one     3-6 AB     8 between two     10-13 CD     15 below three
/// ```
pub fn two() -> String {
    format!(
        "above one\n\n{}\nbetween two\n\n{}\nbelow three\n",
        fenced(AB),
        fenced(CD)
    )
}

/// The lines of `text` with their offsets, line ends included.
fn lines(text: &str) -> Vec<(usize, &str)> {
    let mut at = 0;
    text.split_inclusive('\n')
        .map(|line| {
            at += line.len();
            (at - line.len(), line)
        })
        .collect()
}

/// The source of each `mermaid` block and each formula of `text`, from its
/// opening fence or marks to the end of its closing ones or of the text,
/// whatever it is in.
pub fn blocks(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut open: Option<(usize, &str)> = None;
    for (at, line) in lines(text) {
        match open {
            None => {
                found.extend(within_line(line).map(|r| at + r.start..at + r.end));
                let begins = [
                    ("```mermaid", "```"),
                    ("~~~mermaid", "~~~"),
                    ("```math", "```"),
                    ("~~~math", "~~~"),
                    ("$$", "$$"),
                ];
                let begins = begins.into_iter();
                let mut fence = begins.filter_map(|(opens, f)| Some((line.find(opens)?, f)));
                open = fence.next().map(|(col, fence)| (at + col, fence));
                // A formula on one line ends there.
                if let Some((start, "$$")) = open
                    && line[start - at + 2..].trim_end().ends_with("$$")
                {
                    found.push(start..at + line.trim_end().len());
                    open = None;
                }
            }
            Some((start, fence)) => {
                let line_of_fence = line.trim_start_matches(['>', ' ']).trim_end();
                if line_of_fence == fence || fence == "$$" && line_of_fence.ends_with(fence) {
                    found.push(start..at + line.trim_end().len());
                    open = None;
                }
            }
        }
    }
    found.extend(open.map(|(start, _)| start..text.trim_end().len()));
    found
}

/// The formulas in `line` between single dollar signs, their marks included.
fn within_line(line: &str) -> impl Iterator<Item = Range<usize>> {
    let single =
        |&(at, _): &(usize, &str)| !line[..at].ends_with('$') && !line[at + 1..].starts_with('$');
    let marks: Vec<usize> = line
        .match_indices('$')
        .filter(single)
        .map(|m| m.0)
        .collect();
    let pairs = marks.as_chunks::<2>().0.iter();
    let pairs: Vec<_> = pairs.map(|[start, end]| *start..end + 1).collect();
    pairs.into_iter()
}

/// `range` out to whole lines of `text`, the last line's end included.
pub fn whole_lines(text: &str, range: Range<usize>) -> Range<usize> {
    let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[range.end..].find('\n');
    start..end.map_or(text.len(), |at| range.end + at + 1)
}

/// How a row of a frame is painted. A side border and the blank beside a
/// drawing's row are not looked at: they show nothing of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Painted {
    All,
    Nothing,
    Partly,
}

/// A frame on the screen: the cell of its top left corner, 1-based, its
/// width, and its rows.
#[derive(Debug)]
pub struct Frame {
    pub col: u16,
    pub row: u16,
    pub width: u16,
    pub rows: Vec<Painted>,
}

impl Frame {
    /// The row of the bottom border.
    pub fn bottom(&self) -> u16 {
        self.row + u16::try_from(self.rows.len()).unwrap() - 1
    }

    pub fn is(&self, painted: Painted) -> bool {
        self.rows.iter().all(|row| *row == painted)
    }
}

/// How the cells of one row of a frame are painted, whose text is `text`
/// from the frame's left border, at the cell `at`, to its right one.
fn painted(view: &EventLoop, at: (u16, u16), text: &[char]) -> Painted {
    let on = |i: usize| highlighted(view, (at.0 + u16::try_from(i).unwrap(), at.1));
    let border = text[0] != '│';
    let shows = |i: usize| border || (i > 1 && i + 2 < text.len() && (text[i] != ' ' || i == 2));
    let shown: Vec<bool> = (0..text.len()).filter(|&i| shows(i)).map(on).collect();
    if shown.iter().all(|on| *on) {
        Painted::All
    } else if (0..text.len()).any(on) {
        Painted::Partly
    } else {
        Painted::Nothing
    }
}

/// What each cell of a row of the screen shows, a blank for the second cell
/// of a wide character.
fn cells(row: &str) -> Vec<char> {
    let mut cells = Vec::new();
    for c in row.chars() {
        cells.push(c);
        let width = pathlamp_text::width_of(c.encode_utf8(&mut [0; 4]), Default::default());
        cells.extend((1..width).map(|_| ' '));
    }
    cells
}

/// The room of each picture on the screen as a frame: its two blank columns
/// and what is between them. A row is painted if both its edges are, as far
/// as they are on the screen; that the cells of the picture are not is
/// [`pictures_on`]'s to check. One within a line has no edges and is painted
/// if its cells are underlined.
fn painted_rooms(view: &mut EventLoop) -> Vec<Frame> {
    let width = view.view_mut().size().unwrap().width;
    let rooms = pictures_on(view).into_iter();
    rooms
        .map(|picture| {
            let (x, y) = picture.at;
            let [left, _, cols, rows] = picture.part;
            if picture.tex.starts_with('$') {
                let style = view.front_end().style_at(x, y).unwrap();
                let on = style.underline != Underline::None;
                return Frame {
                    col: x + 1,
                    row: y + 1,
                    width: cols,
                    rows: vec![if on { Painted::All } else { Painted::Nothing }],
                };
            }
            let edges = [
                x.checked_sub(1).filter(|_| left == 0),
                Some(x + cols).filter(|x| *x < width),
            ];
            let painted = |y: u16| {
                let edges = edges.iter().flatten();
                let on: Vec<bool> = edges.map(|x| highlighted(view, (x + 1, y + 1))).collect();
                match on.iter().filter(|on| **on).count() {
                    0 => Painted::Nothing,
                    n if n == on.len() => Painted::All,
                    _ => Painted::Partly,
                }
            };
            Frame {
                col: x,
                row: y + 1,
                width: cols + 2,
                rows: (y..y + rows).map(painted).collect(),
            }
        })
        .collect()
}

/// The frames of diagrams that are whole on the screen and the rooms of the
/// pictures, from the top.
pub fn painted_frames(view: &mut EventLoop) -> Vec<Frame> {
    let label: Vec<char> = "┌ mermaid ".chars().collect();
    let rows: Vec<Vec<char>> = screen(view).iter().map(|row| cells(row)).collect();
    let mut found: Vec<Frame> = Vec::new();
    let mut open: Option<Frame> = None;
    for (y, row) in rows.iter().enumerate().take(rows.len() - 1).skip(1) {
        let y = u16::try_from(y + 1).unwrap();
        if open.is_none()
            && let Some(col) = row.windows(label.len()).position(|at| at == label)
        {
            open = Some(Frame {
                col: u16::try_from(col + 1).unwrap(),
                row: y,
                width: u16::try_from(row.len() - col).unwrap(),
                rows: Vec::new(),
            });
        }
        if let Some(mut frame) = open.take() {
            let from = usize::from(frame.col) - 1;
            let text = &row[from..from + usize::from(frame.width)];
            frame.rows.push(painted(view, (frame.col, y), text));
            if text[0] == '└' {
                found.push(frame);
            } else {
                open = Some(frame);
            }
        }
    }
    found.extend(painted_rooms(view));
    found.sort_by_key(|frame| (frame.row, frame.col));
    found
}

/// Checks what is selected in `text`, all of whose diagrams are drawn and
/// on the screen: `range`, its text that of the file, and of each frame
/// every row painted if the range covers the block, else none.
#[track_caller]
pub fn assert_selected(v: &mut Viewer, text: &str, range: Range<usize>, what: &str) {
    let got = sel_range(&mut v.view).map(|(start, end)| start..end);
    assert_eq!(
        got.clone().map(|r| &text[r]),
        Some(&text[range.clone()]),
        "{what}"
    );
    assert_eq!(got, Some(range), "{what}");
    assert_agrees(v, text, what);
}

/// Checks that the text and the painted rows of the selection there is are
/// those of its range, which takes each diagram whole or not at all. The
/// range.
///
/// The cursor is painted as a selected cell is, and an end on markup that is
/// not drawn has it on what follows: its row of a frame that is not selected
/// is not looked at.
#[track_caller]
pub fn assert_agrees(v: &mut Viewer, text: &str, what: &str) -> Range<usize> {
    let got = ok(&mut v.view, "sel.get", json!({}));
    let (start, end) = sel_range(&mut v.view).unwrap();
    let shown = doc_text(&mut v.view, start, end);
    assert_eq!(got["text"], shown.as_str(), "{what}");
    let frames = painted_frames(&mut v.view);
    let blocks = blocks(text);
    let cursor = row(v) - top(&mut v.view) + 2;
    assert_eq!(frames.len(), blocks.len(), "{what}: not all are drawn");
    for (frame, block) in frames.iter().zip(blocks) {
        let whole = start <= block.start && block.end <= end;
        let none = end <= block.start || block.end <= start;
        assert!(
            whole || none,
            "{what}: {start}..{end} has a part of {block:?}"
        );
        let as_selected = if whole {
            frame.is(Painted::All)
        } else {
            let rows = (u64::from(frame.row)..).zip(&frame.rows);
            let mut others = rows.filter(|(y, _)| *y != cursor);
            others.all(|(_, row)| *row == Painted::Nothing)
        };
        assert!(
            as_selected,
            "{what}: {start}..{end} and {block:?}: {frame:?}"
        );
    }
    start..end
}

/// Copies the selection, and checks that it is what `sel.get` said.
#[track_caller]
pub fn assert_copies_it(v: &mut Viewer, what: &str) {
    let selected = ok(&mut v.view, "sel.get", json!({}));
    // Of a selection by lines, the whole lines.
    let got = selected.get("taken").unwrap_or(&selected)["text"].clone();
    ok(&mut v.view, "sel.yank", json!({"target": "selection"}));
    assert_eq!(copied().last().map(String::as_str), got.as_str(), "{what}");
}

/// The cursor mode's cursor on `(line, col)`.
pub fn put(v: &mut Viewer, (line, col): (usize, usize)) {
    ok(&mut v.view, "view.column", json!({"enabled": true}));
    ok(
        &mut v.view,
        "view.cursor",
        json!({"line": line, "col": col}),
    );
}

/// A new selection by `mode` from `anchor` to `free`, made with the cursor
/// in the cursor mode.
pub fn select(v: &mut Viewer, mode: &str, anchor: (usize, usize), free: (usize, usize)) {
    ok(&mut v.view, "sel.clear", json!({}));
    put(v, anchor);
    ok(&mut v.view, "sel.start", json!({"mode": mode}));
    put(v, free);
}

/// The layout line the cursor is on.
pub fn row(v: &mut Viewer) -> u64 {
    ok(&mut v.view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

/// One row down in the cursor mode. Whether there was one.
pub fn down(v: &mut Viewer) -> bool {
    let before = row(v);
    ok(
        &mut v.view,
        "view.goto",
        json!({"target": "row", "direction": "next"}),
    );
    row(v) != before
}

/// The rows of the frame `n` the cursor can stand on, as layout lines, with
/// the view at its top: all but the borders of a frame that is in nothing.
pub fn rows_to_stand_on(v: &mut Viewer, n: usize) -> Range<u64> {
    let frame = painted_frames(&mut v.view).remove(n);
    // The first line of the document is on the second row of the screen.
    let (first, last) = (u64::from(frame.row) - 2, u64::from(frame.bottom()) - 2);
    if frame.col == 1 {
        first + 1..last
    } else {
        first..last + 1
    }
}

/// [`copying_with`] of `text` and `pictures`, `width` by `height`, everything
/// drawn.
pub fn pictured(text: &str, (width, height): (u16, u16), pictures: &Pictures) -> Viewer {
    let setup = Setup {
        size: Size { width, height },
        pictures: Some(pictures.clone()),
        ..Setup::default()
    };
    let mut v = copying_with(text, setup);
    settle(&mut v.view);
    v
}
