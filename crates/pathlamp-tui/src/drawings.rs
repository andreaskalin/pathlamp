//! The drawings of a markdown document (`view.draw`): the `mermaid` code
//! blocks the area shows as rows of text, and the formulas it shows as
//! pictures.
//!
//! The core draws them, by jobs (`Session::drawings`), and the layout
//! puts them in their frames, and makes the rooms of the pictures
//! (`LayoutOptions::drawings`). The client asks
//! for those of the document and the width shown after every dispatch and
//! at every resize, and lays the document out again when they are others
//! than it has: the end of a job wakes the loop, and that turn's frame
//! shows the drawing. The view stays on the place it shows
//! ([`crate::held`]), as over every new layout the reader did not ask
//! for.
//!
//! **A frame between two layouts.** Every drawing that comes may lay the
//! document out, and has the next ones started, which may come before the
//! events of the turn are at an end. So a turn takes what has come, and
//! starts what is missing, once ([`Paced`]); what comes after that is for
//! the next turn, which the present of this one asks for. So a key is
//! shown in the next frame however many diagrams there are.
//!
//! A drawing is of one text at one width: a view that shows another text
//! ([`crate::view::follow`]) or has another width
//! ([`DocView::lay_out`]) has none until it has asked again.
//!
//! A search that leads into a block has it shown as its source until it is
//! cleared ([`crate::opened`]): the drawing is kept, and left out of the
//! layout options. [`DocView::is_a_drawing`] says how a block is shown now.
//!
//! The rows of a drawing all lead to the whole code of the block, and no
//! cell of them is a character of it. So what is painted by source
//! offset, the colours of the code and the matches of a search, is not
//! painted on them ([`DocView::is_drawn`]). For the same reason a selection
//! has all of a drawing or nothing ([`DocView::with_drawings`]).

use std::ops::Range;

use pathlamp_core::{Document, Session};
use pathlamp_layout::{BlockId, Drawing, Drawings};
use serde_json::json;

use crate::column::block_at;
use crate::mouse::markup_only;
use crate::view::{DocView, ViewState, line_width, run_width, view_state};

/// What the turn has done for drawings.
#[derive(Default)]
pub(crate) struct Paced {
    /// Drawings that had come were taken, or some were started.
    taken: bool,
    /// The view was refreshed after that: there may be more to take.
    left: bool,
}

impl Paced {
    /// Another command of a request begins, which is as if sent alone.
    pub(crate) fn start(&mut self) {
        self.taken = false;
    }

    /// A frame is presented. Whether something was left for the next.
    pub(crate) fn next(&mut self) -> bool {
        std::mem::take(self).left
    }
}

/// Shows the drawings there are of the document the area shows, and has
/// the core make those that are missing. While the link hints show, the
/// layout waits, as it does for links ([`crate::implicit`]).
pub(crate) fn refresh(session: &mut Session) {
    let is_new_look = crate::formulas::tell(session);
    let view = view_state(session);
    let area = view.area();
    let (Some(_), None) = (view.size(), &area.hints) else {
        return;
    };
    // Markdown shown as it is written shows the diagram's source.
    if area.written {
        return;
    }
    let Some((document, path)) = area.document_shown().zip(area.path.clone()) else {
        return;
    };
    let edition = area.edition();
    // A document that was closed or reloaded meanwhile is not drawn.
    if edition.is_none() || session.edition_of(&path) != edition {
        // So its formulas get no pictures for another ink or cell size.
        if is_new_look {
            let view = view_state(session);
            let mut drawings = view.area().drawings.clone();
            drawings.retain(|_, drawing| !matches!(drawing, Drawing::Picture(_)));
            view.set_drawings(drawings);
        }
        return;
    }
    let view = view_state(session);
    let (glyphs, width) = (view.glyphs, view.area().text_width);
    let measured = view.area().options.width;
    let drawings = if view.paced.taken {
        view.paced.left = true;
        session.known_drawings(&document, width, measured, glyphs)
    } else {
        let on_screen = view.blocks_on_screen();
        let (drawings, taken) = session.drawings(&document, width, measured, glyphs, &on_screen);
        view_state(session).paced.taken = taken;
        drawings
    };
    view_state(session).set_drawings(drawings);
}

/// The drawings known of `document`, which the area is to show with change
/// marks or without, and the width they are for: another than that of the
/// text shown now, which may have line numbers.
pub(crate) fn known(session: &mut Session, document: &Document, marked: bool) -> (Drawings, usize) {
    crate::formulas::tell(session);
    let view = view_state(session);
    let marks = if marked {
        crate::marks::width(false)
    } else {
        0
    };
    let width = usize::from(view.document_width()).saturating_sub(marks);
    if width == 0 {
        return Default::default();
    }
    let (glyphs, measured) = (view.glyphs, view.area().options.width);
    let drawings = session.known_drawings(document, width, measured, glyphs);
    (drawings, width)
}

/// Whether drawings are to be shown at all (`view.draw`).
pub(crate) fn are_wanted(session: &mut Session) -> bool {
    let set = session.dispatch("config.get", json!({ "name": "view.draw" }));
    set.is_ok_and(|on| on != false)
}

/// The block at `at` in `document`, the one the area shows when `None`, if it
/// is one that is drawn, or will be.
pub(crate) fn drawable_at(
    session: &mut Session,
    document: Option<&Document>,
    at: usize,
) -> Option<BlockId> {
    let shown = view_state(session).area().document_shown();
    let document = document.or(shown.as_deref())?;
    let (id, _) = block_at(document, at)?;
    let drawn =
        pathlamp_core::drawable(document, id).is_some() && !session.cannot_be_drawn(document, id);
    drawn.then(|| id.to_owned())
}

impl ViewState {
    /// The blocks with a row on the screen.
    fn blocks_on_screen(&self) -> Vec<BlockId> {
        let area = self.area();
        let rows = self.doc_rows().unwrap_or(0);
        let lines = area.layout.lines.iter().skip(area.top).take(rows);
        let mut blocks: Vec<BlockId> = lines.map(|line| line.block.clone()).collect();
        blocks.dedup();
        blocks
    }
}

impl DocView {
    /// Whether layout line `index` is a row of a drawing.
    pub(crate) fn is_drawn(&self, index: usize) -> bool {
        let line = self.layout.lines.get(index);
        line.is_some_and(|line| self.is_a_drawing(&line.block) && !markup_only(line))
    }

    /// Whether the block `id` is shown as a drawing now, and not as its
    /// source: the one place that decides.
    pub(crate) fn is_a_drawing(&self, id: &str) -> bool {
        self.options.drawings.contains_key(&id.into())
    }

    /// The columns of the bottom of the frame on layout line `index`, when
    /// it is a drawing's whose block has no closing fence, and where that
    /// block ends: the row then stands for no source, so nothing painted by
    /// source offset finds it.
    pub(crate) fn unfenced_bottom(&self, index: usize) -> Option<(Range<usize>, usize)> {
        let line = self.layout.lines.get(index)?;
        let shows_source = || self.layout.map.units(index).next().is_some();
        if !self.is_a_drawing(&line.block) || shows_source() {
            return None;
        }
        let frame = line.runs.iter().position(|run| run.class == "code.frame")?;
        let left = line.runs[..frame].iter().map(run_width).sum();
        Some((left..line_width(line), line.source.end.offset))
    }

    /// The source of the block shown as a drawing that `at` is in, its
    /// fences included; `None` anywhere else. Asked of the document, not of
    /// the layout, which may not hold the block.
    fn drawing_at(&self, at: usize) -> Option<Range<usize>> {
        if self.options.drawings.is_empty() {
            return None;
        }
        let (id, source) = block_at(self.shown.as_deref()?, at)?;
        (self.is_a_drawing(id) && source.contains(&at)).then_some(source)
    }

    /// `range` with the whole of each drawing it has a part of, as `whole`
    /// makes it of the drawing's source. A drawing between its ends is in it
    /// already, so only those at the ends are looked for. An empty range has
    /// a part of the drawing it is in.
    pub(crate) fn with_drawings(
        &self,
        range: Range<usize>,
        whole: impl Fn(Range<usize>) -> Range<usize>,
    ) -> Range<usize> {
        let last = range.end.saturating_sub(1).max(range.start);
        let touched = [range.start, last].into_iter();
        let touched = touched.filter_map(|at| self.drawing_at(at)).map(whole);
        touched.fold(range, |all, drawing| {
            all.start.min(drawing.start)..all.end.max(drawing.end)
        })
    }
}
