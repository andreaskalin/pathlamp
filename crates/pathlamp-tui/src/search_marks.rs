//! Search highlighting: the matches on the screen, drawn reversed.
//!
//! The core finds the matches as source ranges (`search.matches`). After
//! each dispatch [`refresh`] asks for those of the source the cells drawn
//! show, and keeps them in the view: a line that is not wrapped can be a
//! megabyte of which the screen has a few columns. [`paint`] maps them
//! to cells through the layout's position map, so wrapped lines, tabs
//! and wide characters mark exactly the cells of the matched text, and
//! markup that renders nothing marks nothing. An empty line that is found
//! has no cell of its text: its row has one marked, where the column cursor
//! would be ([`crate::view::DocView::empty_col`]). The marks follow the
//! core's: `search.clear` empties them, and after `search.abort` they are
//! of the last accepted search. Between the commands of one request they
//! are not asked for each time: no command reads them, and `view.column`
//! asks for the one match it begins on ([`crate::column`]).

use std::ops::Range;

use pathlamp_core::command::Error;
use pathlamp_core::{Edition, Session, is_put_back};
use pathlamp_layout::Cell;
use pathlamp_text::TextStore;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;
use serde_json::{Value, json};

use crate::view::ViewState;

/// Asks the session for the matches in the source the view shows and
/// keeps them for [`paint`]. None while no document is shown or no
/// search has matches; without a search nothing is asked. A view that
/// waits for a match in a reloaded text ([`crate::search_mode::waits`])
/// keeps those of the text it shows.
pub(crate) fn refresh(session: &mut Session) {
    if crate::search_mode::waits(session) {
        return;
    }
    let searched = session.may_have_matches();
    let Some(view) = session.state_mut::<ViewState>() else {
        return;
    };
    let shown = if searched {
        shown_source(view)
    } else {
        Vec::new()
    };
    let ask = |shown: &Range<usize>| json!({ "start": { "offset": shown.start }, "end": { "offset": shown.end } });
    let found = (!shown.is_empty()).then(|| {
        let ranges: Vec<Value> = shown.iter().map(ask).collect();
        let params = json!({ "ranges": ranges, "index": false });
        session.drawing(|session| session.dispatch("search.matches", params))
    });
    let edition = session.current_edition();
    let document = session.current_plain();
    let marked = document.zip(edition).map(|(document, edition)| Marked {
        path: document.path.clone(),
        edition,
        text: document.text.clone(),
    });
    if let Some(view) = session.state_mut::<ViewState>() {
        view.keep_marks(found, marked);
    }
}

/// The text the marks of a view are places in.
pub(crate) struct Marked {
    path: String,
    edition: Edition,
    text: TextStore,
}

impl ViewState {
    /// Keeps the marks `found` in the document of `edition`. While they are
    /// looked for the ones there are stay, in the same text and in one
    /// that has only had more added to it.
    fn keep_marks(&mut self, found: Option<Result<Value, Error>>, now: Option<Marked>) {
        let waits = matches!(&found, Some(Err(error)) if is_put_back(error));
        if waits && let (Some(of), Some(now)) = (&mut self.marked, &now) {
            if of.edition == now.edition {
                return;
            }
            if of.path == now.path && now.text.extends(&of.text) {
                // Compared once for each new text, not at every turn.
                of.edition = now.edition;
                of.text = now.text.clone();
                return;
            }
        }
        self.marks = found
            .and_then(Result::ok)
            .as_ref()
            .map(ranges)
            .unwrap_or_default();
        self.marked = now;
    }
}

/// The source ranges the document cells on the screen show, in order and
/// apart: those of the visible columns of each row, and of the columns
/// that stay in place, and the line end of an empty line.
fn shown_source(view: &ViewState) -> Vec<Range<usize>> {
    // The matches of a listing in the directory pane are places in it, not
    // in the document of the area.
    if view.area().record_view().is_some() || view.dir_shown() {
        return Vec::new();
    }
    area_source(view)
}

/// [`shown_source`] of the document in the area, whichever the session's is.
pub(crate) fn area_source(view: &ViewState) -> Vec<Range<usize>> {
    let area = view.area();
    let rows = view.doc_rows().unwrap_or(0);
    let avail = usize::from(view.document_width()).saturating_sub(area.gutter);
    let lines = area.layout.lines.iter().enumerate();
    let mut shown: Vec<Range<usize>> = lines
        .skip(area.top)
        .take(rows)
        .flat_map(|(index, line)| {
            let columns = area.shown_columns(line, avail).into_iter();
            let drawn = columns.flat_map(move |cols| area.layout.map.sources(index, cols));
            drawn.chain(area.empty_line(index).map(|at| at..at + 1))
        })
        .filter(|source| !source.is_empty())
        .collect();
    shown.sort_unstable_by_key(|source| source.start);
    shown.dedup_by(|next, last| {
        let joined = next.start <= last.end;
        if joined {
            last.end = last.end.max(next.end);
        }
        joined
    });
    shown
}

fn ranges(found: &Value) -> Vec<Range<usize>> {
    let offset = |m: &Value, end: &str| usize::try_from(m["range"][end]["offset"].as_u64()?).ok();
    found["matches"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| Some(offset(m, "start")?..offset(m, "end")?))
        .collect()
}

/// Draws the marks over the document rows already in `buffer`: the
/// document starts at column `left`, `rows` rows from row 0.
pub(crate) fn paint(view: &ViewState, buffer: &mut Buffer, left: u16, rows: u16) {
    if view.marks.is_empty() {
        return;
    }
    let area = view.area();
    // A match in a diagram's code is in no cell of its drawing.
    // Its frame stands for the fences, which are not to be seen either.
    // One in the source of a picture within a line is in none of its cells.
    let is_drawn = |index: usize, offset| {
        area.is_of_a_drawing(&area.layout.lines[index]) || area.is_in_a_picture(index, offset)
    };
    // On a reversed row of a listing a mark is underlined besides: its
    // reverse alone would not be seen.
    let reversed = crate::cursor::reversed_entry(view);
    let found = |index, offset| {
        let found = marked(&view.marks, offset) && !is_drawn(index, offset);
        found.then_some(Some(index) == reversed)
    };
    paint_source(view, buffer, left, rows, found, |cell, on_reversed| {
        cell.modifier.insert(Modifier::REVERSED);
        if on_reversed {
            cell.modifier.insert(Modifier::UNDERLINED);
        }
    });
    let lines = area.top..area.layout.lines.len();
    for index in lines.take(usize::from(rows)) {
        let found = area.empty_line(index);
        if found.is_some_and(|at| is_match(&view.marks, at))
            && let Some(cell) = area.empty_cell(buffer, left, rows, index)
        {
            cell.modifier.insert(Modifier::REVERSED);
        }
    }
}

/// Applies `apply` to each cell of the visible document rows that shows
/// source for which `wanted` holds, where the document starts at column
/// `left` of `buffer`, `rows` rows from row 0. The cells are the ones on
/// screen: a line scrolled sideways keeps its frozen cells in place and
/// a cell scrolled out is not visited, and neither is one of a picture
/// ([`crate::rooms`]). One of a picture within a line is underlined instead.
pub(crate) fn paint_cells(
    view: &ViewState,
    buffer: &mut Buffer,
    left: u16,
    rows: u16,
    wanted: impl Fn(usize) -> bool,
    apply: impl Fn(&mut ratatui::buffer::Cell),
) {
    paint_source(
        view,
        buffer,
        left,
        rows,
        |_, offset| wanted(offset).then_some(()),
        |cell, ()| apply(cell),
    );
}

/// [`paint_cells`] for a painter that needs more than the cell: `found`
/// is asked about the layout line and the source offset a cell shows,
/// and what it finds is handed to `apply` with the cell.
pub(crate) fn paint_source<T>(
    view: &ViewState,
    buffer: &mut Buffer,
    left: u16,
    rows: u16,
    found: impl Fn(usize, usize) -> Option<T>,
    apply: impl Fn(&mut ratatui::buffer::Cell, T),
) {
    let area = view.area();
    if area.record_view().is_some() {
        return;
    }
    let avail = usize::from(buffer.area.width.saturating_sub(left));
    let lines = area.layout.lines.iter().enumerate().skip(area.top);
    for (y, (index, line)) in (0..rows).zip(lines) {
        let columns = area.shown_columns(line, avail).into_iter().flatten();
        for (col, x) in columns.zip(left..) {
            let cell = Cell { line: index, col };
            let Some(offset) = area.layout.map.to_source(cell) else {
                continue;
            };
            if let Some(found) = found(index, offset)
                && let Some(target) = buffer.cell_mut((x, y))
                && !crate::rooms::is_marked(target)
            {
                if crate::rooms::is_in_line(target) {
                    target.modifier.insert(Modifier::UNDERLINED);
                } else {
                    apply(target, found);
                }
            }
        }
    }
}

/// Whether `offset` is inside one of `marks`, which are in source
/// order and do not overlap.
fn marked(marks: &[Range<usize>], offset: usize) -> bool {
    let after = marks.partition_point(|m| m.start <= offset);
    after > 0 && offset < marks[after - 1].end
}

/// Whether one of `marks`, in source order, is the match of no character at
/// `offset`.
fn is_match(marks: &[Range<usize>], offset: usize) -> bool {
    let first = marks.partition_point(|m| m.start < offset);
    marks.get(first) == Some(&(offset..offset))
}
