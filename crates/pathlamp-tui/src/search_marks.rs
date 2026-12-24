//! Search highlighting: the matches of the visible lines, drawn
//! reversed.
//!
//! The core finds the matches as source ranges (`search.matches`). After
//! each dispatch [`refresh`] asks for those of the source the visible
//! layout lines show, and keeps them in the view; [`paint`] maps them
//! to cells through the layout's position map, so wrapped lines, tabs
//! and wide characters mark exactly the cells of the matched text, and
//! markup that renders nothing marks nothing. The marks follow the
//! core's: `search.clear` empties them, and after `search.abort` they are
//! of the last accepted search. Between the commands of one request they
//! are not asked for each time; `view.column`, the one command that reads
//! them, asks first ([`refresh_in`]).

use std::ops::Range;

use pathlamp_core::command::{Context, Error};
use pathlamp_core::{Edition, Session, is_put_back};
use pathlamp_layout::Cell;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;
use serde_json::{Value, json};

use crate::view::{ViewState, line_width};

/// Asks the session for the matches in the lines the view shows and
/// keeps them for [`paint`]. None while no document is shown or no
/// search has matches.
pub(crate) fn refresh(session: &mut Session) {
    let Some(params) = session.state_mut::<ViewState>().map(question) else {
        return;
    };
    let found =
        params.map(|params| session.drawing(|session| session.dispatch("search.matches", params)));
    let edition = session.current_edition();
    if let Some(view) = session.state_mut::<ViewState>() {
        view.keep_marks(found, edition);
    }
}

/// [`refresh`] for a command that reads the marks: an error when the
/// command is put back ([`is_put_back`]).
pub(crate) fn refresh_in(context: &mut Context<'_, ViewState>) -> Result<(), Error> {
    let params = question(context.state_mut());
    let found = params.map(|params| context.dispatch("search.matches", params));
    if let Some(Err(error)) = found.as_ref().map(Result::as_ref)
        && is_put_back(error)
    {
        return Err(error.clone());
    }
    let edition = context.state_mut().active().edition();
    context.state_mut().keep_marks(found, edition);
    Ok(())
}

impl ViewState {
    /// Keeps the marks `found` in the document of `edition`. While they are
    /// looked for the ones there are stay, in the same text.
    fn keep_marks(&mut self, found: Option<Result<Value, Error>>, edition: Option<Edition>) {
        let waits = matches!(&found, Some(Err(error)) if is_put_back(error));
        if waits && self.marked == edition {
            return;
        }
        self.marks = found
            .and_then(Result::ok)
            .as_ref()
            .map(ranges)
            .unwrap_or_default();
        self.marked = edition;
    }
}

/// The parameters of `search.matches` for the lines `view` shows; `None`
/// when there are none.
fn question(view: &mut ViewState) -> Option<Value> {
    let (start, end) = visible_source(view)?;
    let range = json!({ "start": { "offset": start }, "end": { "offset": end } });
    Some(json!({ "range": range, "index": false }))
}

/// The source offsets the visible layout lines span.
fn visible_source(view: &ViewState) -> Option<(usize, usize)> {
    let area = view.area();
    if area.record_view().is_some() {
        return None;
    }
    let rows = view.doc_rows().ok()?;
    let lines = area.layout.lines.get(area.top..)?;
    let first = lines.first()?;
    let last = lines.get(rows.saturating_sub(1)).or(lines.last())?;
    Some((first.source.start.offset, last.source.end.offset))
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
    paint_cells(
        view,
        buffer,
        left,
        rows,
        |offset| marked(&view.marks, offset),
        |cell| cell.modifier.insert(Modifier::REVERSED),
    );
}

/// Applies `apply` to each cell of the visible document rows that shows
/// source for which `wanted` holds, where the document starts at column
/// `left` of `buffer`, `rows` rows from row 0. The cells are the ones on
/// screen: a line scrolled sideways keeps its frozen cells in place and
/// a cell scrolled out is not visited.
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
        let width = line_width(line);
        let scrolled = width > avail;
        let frozen = if scrolled {
            area.frozen_width(line).min(avail)
        } else {
            0
        };
        for col in 0..width {
            let cell = Cell { line: index, col };
            let Some(offset) = area.layout.map.to_source(cell) else {
                continue;
            };
            let Some(found) = found(index, offset) else {
                continue;
            };
            let shown = if !scrolled || col < frozen {
                Some(col)
            } else {
                col.checked_sub(area.hscroll).filter(|&c| c >= frozen)
            };
            let Some(x) = shown.and_then(|c| u16::try_from(c).ok()) else {
                continue;
            };
            if let Some(target) = buffer.cell_mut((left + x, y)) {
                apply(target, found);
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
