//! The drawings of a markdown document (`view.draw`): the `mermaid` code
//! blocks the area shows as rows of text, and the formulas and images it shows
//! as pictures.
//!
//! The core draws them, by jobs (`Session::drawings`), and the layout
//! puts them in their frames, and makes the rooms of the pictures
//! (`LayoutOptions::drawings`). The client asks for those of the document
//! and the width shown after every dispatch and at every resize, and lays
//! the document out again when they are others than it has
//! ([`ViewState::show_drawings`]): the end of a job wakes the loop, and
//! that turn's frame shows the drawing. The view stays on the place it
//! shows ([`crate::held`]), as over every new layout the reader did not
//! ask for.
//!
//! **A frame between two layouts.** Every drawing that comes may lay the
//! document out, and has the next ones started, which may come before the
//! events of the turn are at an end. So a turn takes what has come, and
//! starts what is missing, once ([`Paced`]); what comes after that is for
//! the next turn, which the present of this one asks for. So a key is
//! shown in the next frame however many diagrams there are.
//!
//! **What the reader does, and what the drawings do.** A new layout with other
//! drawings has others on the screen, and no reader has moved. The core is told
//! which it is ([`AskedFrom`]), since a diagram that was dropped for want of room
//! waits for the reader.
//!
//! A drawing is of one text at one width: a view that shows another text
//! ([`crate::view::follow`]) or has another width
//! ([`DocView::lay_out`]) has none until it has asked again.
//!
//! A search that leads into a block has it shown as its source until it is
//! cleared ([`crate::opened`]): the drawing is kept, and left out of the
//! layout options. So is a formula that waits, in a block with many
//! ([`crate::waiting`]). [`DocView::is_a_drawing`] says how one is shown now.
//!
//! The rows of a drawing all lead to the whole code of the block, and no
//! cell of them is a character of it. So what is painted by source
//! offset, the colours of the code and the matches of a search, is not
//! painted on them ([`DocView::is_drawn`]). For the same reason a selection
//! has all of a drawing or nothing ([`DocView::with_drawings`]).
//!
//! What is drawn is a block, or a formula on lines of its own or an image alone
//! on its line in a paragraph, whose other rows are text: a [`DrawnId`]
//! says which, and [`place_at`] finds the one at an offset. A row of such a one is known by its
//! `Line::picture`, since its block is the paragraph. Any other formula within
//! text has its picture within its line ([`crate::inline_pictures`]), and
//! its row is one of text: a selection takes it whole, but not the lines it is
//! on.

use std::ops::Range;

use pathlamp_core::{Document, Drawable, Edition, Session};
use pathlamp_layout::{Drawing, Drawings, DrawnId, Line};
use serde_json::json;

use crate::column::block_at;
use crate::held::Anchor;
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

/// Where the reader was when the core was asked for drawings: the text, where
/// the view stood in it, and the columns and rows it had. What a layout with
/// other drawings changes of it is no move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AskedFrom {
    edition: Option<Edition>,
    anchor: Anchor,
    width: usize,
    rows: usize,
}

/// Shows the drawings there are of the document the area shows, and has
/// the core make those that are missing. While the link hints show, the
/// layout waits, as it does for links ([`crate::implicit`]).
pub(crate) fn refresh(session: &mut Session) {
    crate::formulas::tell(session);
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
        // So a formula whose picture is not at hand gets none, and is shown
        // as its source.
        let view = view_state(session);
        let mut drawings = view.area().drawings.clone();
        let is_there = |(id, drawing): (&DrawnId, &Drawing)| {
            !matches!(drawing, Drawing::Picture(_)) || view.picture_of(id).is_some()
        };
        if !drawings.iter().all(is_there) {
            drawings.retain(|id, drawing| is_there((id, drawing)));
        }
        view.set_drawings(drawings);
        return;
    }
    let view = view_state(session);
    let (glyphs, width) = (view.glyphs, view.area().text_width);
    let measured = view.area().options.width;
    let drawings = if view.paced.taken {
        view.paced.left = true;
        session.known_drawings(&document, width, measured, glyphs)
    } else {
        let on_screen = view.drawn_on_screen();
        let from = Some(view.asks_from());
        let has_moved = std::mem::replace(&mut view.asked_from, from) != from;
        let (drawings, taken) =
            session.drawings_at(&document, width, measured, glyphs, &on_screen, has_moved);
        view_state(session).paced.taken = taken;
        drawings
    };
    let under_way = session.drawings_under_way(&document);
    view_state(session).show_drawings(drawings, under_way);
}

/// The drawings known of `document`, which the area is to show with change
/// marks or without, and the width they are for: another than that of the
/// text shown now, which may have line numbers.
pub(crate) fn known(session: &mut Session, document: &Document, marked: bool) -> (Drawings, usize) {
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

/// What at `at` in `document` may be shown as a drawing, and its source: a
/// block, or a formula or image in a paragraph. `None` in the text of a paragraph.
pub(crate) fn place_at(document: &Document, at: usize) -> Option<(DrawnId, Range<usize>)> {
    let there = pathlamp_core::drawables(document, at..at + 1);
    there.into_iter().next()
}

/// What is at `at` in `document`, the one the area shows when `None`, if it
/// is drawn, or will be.
pub(crate) fn drawable_at(
    session: &mut Session,
    document: Option<&Document>,
    at: usize,
) -> Option<DrawnId> {
    let shown = view_state(session).area().document_shown();
    let document = document.or(shown.as_deref())?;
    let (id, _) = place_at(document, at)?;
    (!session.cannot_be_drawn(document, id.clone())).then_some(id)
}

impl ViewState {
    /// Where the reader is now.
    pub(crate) fn asks_from(&self) -> AskedFrom {
        let area = self.area();
        AskedFrom {
            edition: area.edition(),
            anchor: area.anchor(),
            width: area.text_width,
            rows: self.doc_rows().unwrap_or(0),
        }
    }

    /// What has a row on the screen: all that may be drawn, and for a row with
    /// nothing of that the place it begins at. A paragraph can be far longer
    /// than the screen, so it is not named as a whole.
    pub(crate) fn drawn_on_screen(&self) -> Vec<DrawnId> {
        let area = self.area();
        let rows = self.doc_rows().unwrap_or(0);
        let Some(document) = area.shown.as_deref() else {
            return Vec::new();
        };
        let mut found: Vec<DrawnId> = Vec::new();
        let lines = area.layout.lines.iter().enumerate();
        for (index, line) in lines.skip(area.top).take(rows) {
            let mut source = line.source.start.offset..line.source.end.offset;
            if source.is_empty() {
                // Only the first line of a table's row has the source of it.
                let units = area.layout.map.units(index).map(|unit| unit.offset);
                source = units.fold(source, |all, at| all.start.min(at)..all.end.max(at + 1));
            }
            let start = source.start;
            let there = pathlamp_core::drawables(document, source).into_iter();
            let mut there = there.map(|(id, _)| id).peekable();
            if there.peek().is_none() {
                let block = block_at(document, start).filter(|(id, _)| *id == line.block);
                found.push(DrawnId {
                    block: line.block.clone(),
                    span: Some(block.map_or(0, |(_, source)| start - source.start)),
                });
            }
            found.extend(there);
        }
        found.dedup();
        found
    }
}

impl DocView {
    /// Whether layout line `index` is a row of a drawing.
    pub(crate) fn is_drawn(&self, index: usize) -> bool {
        let line = self.layout.lines.get(index);
        line.is_some_and(|line| self.is_of_a_drawing(line) && !markup_only(line))
    }

    /// The source of what layout line `index` is a row of a drawing of, and no
    /// more: the first row of a formula's room may have what is written before
    /// the formula as well. `None` for any other row.
    pub(crate) fn drawn_source(&self, index: usize) -> Option<Range<usize>> {
        let line = self.layout.lines.get(index)?;
        if line.picture.is_some() {
            return self.layout.map.sources(index, 0..usize::MAX).next();
        }
        let source = line.source.start.offset..line.source.end.offset;
        self.is_drawn(index).then_some(source)
    }

    /// Whether `line` is of a drawing, its frame included.
    pub(crate) fn is_of_a_drawing(&self, line: &Line) -> bool {
        line.picture.is_some() || self.is_a_drawing(&line.block.as_str().into())
    }

    /// Whether `id` is shown as a drawing now, and not as its source: the one
    /// place that decides, but for a formula within text whose picture has no
    /// place ([`DocView::has_no_place`]).
    fn is_a_drawing(&self, id: &DrawnId) -> bool {
        self.options.drawings.contains_key(id)
    }

    /// Whether `id`, whose source begins at `start`, is a formula within text
    /// whose picture has no place in the layout, so that it is its source.
    fn has_no_place(&self, id: &DrawnId, start: usize) -> bool {
        id.span.is_some() && self.is_a_drawing(id) && !self.is_laid_out_as_picture(id, start)
    }

    /// Whether `id` is a formula within a line of text, drawn or not: no row is
    /// its own.
    pub(crate) fn is_within_a_line(&self, id: &DrawnId) -> bool {
        let shown = self.shown.as_deref();
        shown.is_some_and(|document| pathlamp_core::is_within_a_line(document, id))
    }

    /// What the cursor is on, if it can be drawn, whether it is so now or not:
    /// in a paragraph the formula or image that has the text the cursor is on.
    pub(crate) fn drawable_at_cursor(&self) -> Option<(DrawnId, Drawable)> {
        let (document, line) = (self.shown.as_deref()?, self.layout.lines.get(self.cursor)?);
        let as_drawable = |id: DrawnId| {
            let of = pathlamp_core::drawable(document, id.clone())?;
            Some((id, of))
        };
        if let Some(picture) = &line.picture {
            return as_drawable(picture.of.clone());
        }
        as_drawable(line.block.as_str().into()).or_else(|| {
            // A row can begin with source that is drawn nowhere (a link
            // definition): the first character it draws from there says.
            let at = self.text_at_cursor()?;
            let drawn = self.places(self.cursor).map(|unit| unit.offset);
            let shown = drawn.filter(|&offset| offset >= at).min();
            let (id, _) = place_at(document, shown.unwrap_or(at))?;
            as_drawable(id)
        })
    }

    /// The columns of the bottom of the frame on layout line `index`, when
    /// it is a drawing's whose block has no closing fence, and where that
    /// block ends: the row then stands for no source, so nothing painted by
    /// source offset finds it.
    pub(crate) fn unfenced_bottom(&self, index: usize) -> Option<(Range<usize>, usize)> {
        let line = self.layout.lines.get(index)?;
        let shows_source = || self.layout.map.units(index).next().is_some();
        if !self.is_of_a_drawing(line) || shows_source() {
            return None;
        }
        let frame = line.runs.iter().position(|run| run.class == "code.frame")?;
        let left = line.runs.iter().take(frame).map(run_width).sum();
        Some((left..line_width(line), line.source.end.offset))
    }

    /// What is shown as a drawing that `at` is in, and its source, its fences or
    /// marks included; `None` anywhere else. Asked of the document, not of
    /// the layout, which may not hold the block.
    fn drawing_at(&self, at: usize) -> Option<(DrawnId, Range<usize>)> {
        if self.options.drawings.is_empty() {
            return None;
        }
        let (id, source) = place_at(self.shown.as_deref()?, at)?;
        let is_shown = self.is_a_drawing(&id) && !self.has_no_place(&id, source.start);
        (is_shown && source.contains(&at)).then_some((id, source))
    }

    /// `range` with the whole of each drawing it has a part of, as `whole`
    /// makes it of the drawing's source and whether that is a formula within a
    /// line, whose rows show the text beside it. A drawing between the ends of
    /// the range is in it already, so only those at the ends are looked for.
    /// An empty range has a part of the drawing it is in.
    pub(crate) fn with_drawings(
        &self,
        range: Range<usize>,
        whole: impl Fn(Range<usize>, bool) -> Range<usize>,
    ) -> Range<usize> {
        let last = range.end.saturating_sub(1).max(range.start);
        let touched = [range.start, last].into_iter();
        let touched = touched.filter_map(|at| self.drawing_at(at));
        let touched = touched.map(|(id, source)| whole(source, self.is_within_a_line(&id)));
        touched.fold(range, |all, drawing| {
            all.start.min(drawing.start)..all.end.max(drawing.end)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Size;

    /// A session that shows `text` on a small screen.
    fn shown(text: &str) -> Session {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        let (width, height) = (40, 12);
        view_state(&mut session).attach(Size { width, height });
        run(&mut session, "doc.open", json!({ "path": path }));
        session
    }

    fn run(session: &mut Session, method: &str, params: serde_json::Value) {
        session.dispatch(method, params).unwrap();
        crate::view::follow(session);
    }

    /// The core draws all that is on the screen at once and keeps it whatever
    /// it takes, so of a long paragraph it is told the part that is seen.
    #[test]
    fn of_a_long_paragraph_the_formulas_on_the_screen_are_told_and_no_others() {
        let lines: String = (0..500).map(|n| format!("line {n}\n$$x_{n}$$\n")).collect();
        let text = format!("{lines}\n$$alone$$\n\nend\n");
        let mut session = shown(&text);
        let told = |session: &mut Session| view_state(session).drawn_on_screen();
        let formulas = |found: Vec<DrawnId>| -> Vec<String> {
            let spans = found.into_iter().filter(|id| id.block == "b1");
            let at = spans.map(|id| &text[id.span.unwrap()..]);
            let tex = at.filter_map(|rest| rest.strip_prefix("$$")?.split("$$").next());
            tex.map(str::to_owned).collect()
        };
        let first = formulas(told(&mut session));
        assert_eq!(first[..3], ["x_0", "x_1", "x_2"]);
        assert!(first.len() < 30, "{first:?}");
        let line = json!({"target": "line", "value": 501});
        run(&mut session, "view.goto", line);
        let middle = formulas(told(&mut session));
        assert!(middle.contains(&"x_250".to_owned()), "{middle:?}");
        assert!(middle.len() < 30, "{middle:?}");
        run(&mut session, "view.goto", json!({"target": "bottom"}));
        let last = told(&mut session);
        assert!(last.contains(&"b2".into()), "{last:?}");
        assert!(formulas(last).len() < 30);
    }

    /// The core makes the formulas nearest to these first, so on rows without
    /// one it is told where in the paragraph they are.
    #[test]
    fn of_a_part_of_a_paragraph_without_formulas_the_place_is_told() {
        let formulas = |from: usize| -> String {
            let lines = (from..from + 100).map(|n| format!("line\n$$x_{n}$$\n"));
            lines.collect()
        };
        let words = "so many words\n".repeat(300);
        let text = format!("{}{words}{}", formulas(0), formulas(100));
        let mut session = shown(&text);
        run(
            &mut session,
            "view.goto",
            json!({"target": "line", "value": 350}),
        );
        let view = view_state(&mut session);
        let (area, told) = (view.area(), view.drawn_on_screen());
        let first = &area.layout.lines[area.top].source;
        assert!(first.start.line > 250, "the premise");
        let last = &area.layout.lines[area.top + 9].source;
        assert!(last.end.line < 450, "the premise");
        let there = first.start.offset..=last.end.offset;
        assert!(told.len() >= 10, "{told:?}");
        for id in &told {
            let at = id.span.expect("a place, and not all of the paragraph");
            assert!(there.contains(&at), "{id:?} is not in {there:?}");
        }
    }

    #[test]
    fn a_row_that_draws_two_formulas_is_the_first_ones_also_after_a_definition() {
        for lead in ["", "[a]: b\n"] {
            let text = format!("{lead}$$x$$\nbelow\n$$y$$\n");
            let mut session = shown(&text);
            run(
                &mut session,
                "config.set",
                json!({"name": "view.draw", "value": false}),
            );
            let area = view_state(&mut session).area();
            let (id, _) = area.drawable_at_cursor().unwrap();
            let first = text.find("$$x").unwrap() - lead.len();
            assert_eq!(id.span, Some(lead.len() + first), "{text:?}");
        }
    }

    /// The place the cursor is at is found by its offset alone, so a row, one
    /// without text too, is never at an offset of another block's formula.
    #[test]
    fn the_formula_at_the_cursor_is_in_the_block_of_its_row() {
        let mut found = 0;
        for text in [
            "a\n$$x$$\nb\n\n$$y$$\nc\n",
            "> ```\n> a\n$$x$$\nb\n",
            "> ```\n$$x$$\nb\n",
            "- ```\n  a\n\n$$x$$\nb\n",
            "```\na\n```\n$$x$$\nb\n",
            "| a |\n|---|\n| b |\n\n$$x$$\nb\n",
            "# a\n$$x$$\nb\n---\n$$y$$\nb\n\n***\n$$z$$\nc\n",
            "- $$x$$\n  b\n- - $$y$$\n    c\n\n  $$z$$\n  d\n",
            "- [ ] $$x$$\n  b\n- [x] a\n  $$y$$\n",
            "> $$x$$\n> b\n>\n> > $$y$$\n> > c\n\n$$z$$\nd\n",
            "[a]: b\n$$x$$\nc[^1]\n\n[^1]: $$y$$\n    d\n",
            "<!-- a -->\n$$x$$\nb\n\n<p>\n\n$$y$$\nc\n",
        ] {
            let mut session = shown(text);
            for column in [false, true] {
                run(&mut session, "view.column", json!({"enabled": column}));
                let rows = view_state(&mut session).area().layout.lines.len();
                for row in 0..rows {
                    let area = view_state(&mut session).area_mut();
                    area.cursor = row;
                    let of = area.layout.lines[row].block.clone();
                    if let Some((id, _)) = area.drawable_at_cursor() {
                        assert_eq!(id.block, of, "row {row}, {column}: {text:?}");
                        found += 1;
                    }
                }
            }
        }
        assert!(found > 20, "{found}");
    }
}
