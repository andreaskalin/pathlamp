//! What of the drawings that are known is laid out: the one place that decides.
//!
//! A top-level block is laid out whole, and its formulas and images come a
//! hundred at a time. So in one with more than [`FEW`] of them those that come
//! while they are not on the screen *wait*: they are known
//! ([`DocView::drawings`]) but not laid out (`LayoutOptions::drawings`), and are
//! shown as their source. All that wait in a block come
//!
//! * when one of them is on the screen;
//! * when they are as many as those that the block has laid out, and [`FEW`] at
//!   least;
//! * when no more drawings are under way for the document;
//! * when the block is laid out for any other reason.
//!
//! Nothing else waits: no diagram, no formula or image in a block with fewer,
//! and none that is laid out and has another picture now, or none any more.
//!
//! **What is kept.** The drawings laid out are those known but for the ones that
//! wait and the ones of open blocks ([`crate::opened`]), and [`Waiting`] has
//! both by their ids. So what changes is found from the drawings that changed,
//! in one walk ([`crate::window::changes`]), and the map of those laid out is
//! changed in place; while nothing waits and nothing is open it is the very map
//! of those known. What is to be laid out otherwise is gathered in a [`Due`],
//! which all that lay the area out for drawings go through: the drawings that
//! come ([`ViewState::show_drawings`]) and the searches
//! ([`crate::opened`]). A layout of the whole text ([`DocView::lay_out`]) has
//! all that wait, and what is found next for another width waits for nothing.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use pathlamp_core::{Document, Drawable};
use pathlamp_layout::{BlockId, Drawing, Drawings, DrawnId};

use crate::opened::Opened;
use crate::view::{DocView, ViewState};
use crate::window::{Kept, changes};

/// So many formulas and images in a top-level block never wait, and fewer that wait are no
/// reason to lay it out.
const FEW: usize = 200;

/// The fewest bytes that a formula is written with: `$x$`.
const SHORTEST: usize = 3;

/// The drawings known that are not laid out.
#[derive(Debug, Default)]
pub(crate) struct Waiting {
    /// Those that wait, by their top-level block. None is empty.
    blocks: BTreeMap<BlockId, BTreeSet<DrawnId>>,
    /// Those of the open blocks, as the layout has them.
    open: BTreeSet<DrawnId>,
    /// Whether a top-level block of the document has more than [`FEW`] formulas
    /// and images, for those that were asked about. Another text begins with none
    /// ([`DocView::take_drawings`]).
    long: HashMap<BlockId, bool>,
    /// Whether the text was laid out for another width, for which no drawing is
    /// known yet: those that are known next are laid out.
    is_new_width: bool,
    /// How often some that waited were laid out for another reason than that
    /// drawings came: the rows are others then.
    brought: u64,
}

impl Waiting {
    /// Whether a drawing of an open block is known, and left out for that.
    pub(crate) fn leaves_open_out(&self) -> bool {
        !self.open.is_empty()
    }

    /// Whether some wait in the top-level block of `id`.
    pub(crate) fn has_beside(&self, id: &DrawnId) -> bool {
        self.blocks.contains_key(top(id))
    }

    /// Whether some wait beside a formula that the layout has open and that is
    /// not among the `opened` any more: they come when it is drawn again.
    pub(crate) fn has_beside_closed(&self, opened: &Opened) -> bool {
        let mut open = self.open.iter();
        !self.blocks.is_empty() && open.any(|id| !opened.has(id) && self.has_beside(id))
    }

    /// Tells the rows there are now from those before some that waited were laid
    /// out for another reason than that drawings came.
    pub(crate) fn brought(&self) -> u64 {
        self.brought
    }

    /// `id` is not to wait, if it does.
    fn forget(&mut self, id: &DrawnId) {
        if let Some(ids) = self.blocks.get_mut(top(id)) {
            ids.remove(id);
            if ids.is_empty() {
                self.blocks.remove(top(id));
            }
        }
    }

    /// Has all that wait in the top-level blocks for which `comes` be `due`.
    /// Whether there were any.
    fn bring(
        &mut self,
        due: &mut Due,
        comes: impl Fn(&BlockId, &BTreeSet<DrawnId>, &Due) -> bool,
    ) -> bool {
        let come = self.blocks.iter();
        let come = come.filter(|(block, ids)| comes(block, ids, due));
        let come: Vec<BlockId> = come.map(|(block, _)| block.clone()).collect();
        for block in &come {
            let ids = self.blocks.remove(block).unwrap_or_default();
            due.blocks.insert(block.clone());
            due.ids.extend(ids);
        }
        !come.is_empty()
    }
}

/// What is to be laid out otherwise than it is.
#[derive(Debug, Default)]
struct Due {
    ids: Vec<DrawnId>,
    /// The top-level blocks of these.
    blocks: HashSet<BlockId>,
}

impl Due {
    fn add(&mut self, id: DrawnId) {
        if !self.blocks.contains(top(&id)) {
            self.blocks.insert(top(&id).to_owned());
        }
        self.ids.push(id);
    }
}

/// The top-level block that `id` is in.
fn top(id: &DrawnId) -> &str {
    id.block.split('.').next().unwrap_or_default()
}

/// Whether the top-level block `id` of `document` has more than [`FEW`]
/// formulas and images. A block too short for that is not looked into.
fn is_long(document: &Document, id: &str, known: &mut HashMap<BlockId, bool>) -> bool {
    // The id of a block is its path: `b3` is the third.
    let nth = id.strip_prefix('b').and_then(|nth| nth.parse().ok());
    let block = nth.and_then(|nth: usize| document.blocks.get(nth.checked_sub(1)?));
    let Some(block) = block.filter(|block| block.id == id) else {
        return false;
    };
    let source = block.source.start.offset..block.source.end.offset;
    if source.len() <= FEW * SHORTEST {
        return false;
    }
    if let Some(known) = known.get(id) {
        return *known;
    }
    let is_picture = |id: &DrawnId| {
        id.span.is_some()
            || pathlamp_core::drawable(document, id.clone()) == Some(Drawable::Formula)
    };
    let there = pathlamp_core::drawables(document, source).into_iter();
    let pictures = there.filter(|(id, _)| is_picture(id));
    let is_long = pictures.take(FEW + 1).count() > FEW;
    known.insert(id.to_owned(), is_long);
    is_long
}

/// Whether so many as `waiting` are enough to lay the top-level block `id` out
/// for, of which `laid_out` has the drawings. No more of these are looked at
/// than wait.
fn are_enough(waiting: usize, id: &str, laid_out: &Drawings) -> bool {
    if waiting < FEW {
        return false;
    }
    let there = laid_out.range(DrawnId::from(id)..);
    let there = there.take_while(|(of, _)| top(of) == id);
    let pictures = there.filter(|(_, drawing)| matches!(drawing, Drawing::Picture(_)));
    pictures.take(waiting + 1).count() <= waiting
}

impl DocView {
    /// Has `drawings` as the ones there are, for a text `width` columns wide,
    /// before that is laid out: all but those of the open blocks are.
    pub(crate) fn take_drawings(&mut self, drawings: Drawings, width: usize) {
        self.options.drawings = self.opened.closed(&drawings);
        let open = self.opened.ids().filter(|id| drawings.contains_key(id));
        self.waiting = Waiting {
            open: open.cloned().collect(),
            brought: self.waiting.brought,
            ..Waiting::default()
        };
        self.drawings = drawings;
        self.drawn_for = width;
    }

    /// The text is laid out for another width than the drawings are for.
    pub(crate) fn drop_drawings(&mut self) {
        self.drawings.clear();
        self.options.drawings.clear();
        self.waiting = Waiting {
            is_new_width: true,
            brought: self.waiting.brought,
            ..Waiting::default()
        };
    }

    /// Has all that wait laid out, before all of the text is.
    pub(crate) fn bring_all(&mut self) {
        self.bring_for_text(|_| true);
    }

    /// Has those laid out that wait in the top-level blocks that `new`, the
    /// document `old` that is shown with other links, has otherwise.
    pub(crate) fn bring_relinked(&mut self, old: &Document, new: &Document) {
        let block = |of: &Document, id: &str| of.blocks.iter().position(|block| block.id == id);
        self.bring_for_text(|id| {
            let at = block(old, id);
            at.is_none_or(|at| Some(&old.blocks[at]) != new.blocks.get(at))
        });
    }

    fn bring_for_text(&mut self, comes: impl Fn(&str) -> bool) {
        let mut due = Due::default();
        if self.waiting.bring(&mut due, |block, _, _| comes(block)) {
            self.waiting.brought += 1;
            self.set_laid_out(due.ids);
        }
    }

    /// The drawings `ids` are laid out from now on, but for those that are not
    /// known any more or are of an open block.
    fn set_laid_out(&mut self, ids: Vec<DrawnId>) {
        if self.waiting.blocks.is_empty() && self.waiting.open.is_empty() {
            self.options.drawings = self.drawings.clone();
            return;
        }
        if ids.is_empty() {
            return;
        }
        let laid_out = &mut *self.options.drawings;
        for id in ids {
            let drawing = self.drawings.get(&id);
            match drawing.filter(|_| !self.waiting.open.contains(&id)) {
                Some(drawing) => laid_out.insert(id, drawing.clone()),
                None => laid_out.remove(&id),
            };
        }
    }

    /// What is due since blocks were opened or closed. One that is opened while
    /// it waits is its source already.
    fn due_for_open(&mut self) -> Due {
        let mut due = Due::default();
        let known = |id: &&DrawnId| self.drawings.contains_key(id);
        let open: BTreeSet<DrawnId> = self.opened.ids().filter(known).cloned().collect();
        if open == self.waiting.open {
            return due;
        }
        let was = std::mem::replace(&mut self.waiting.open, open);
        for id in was.symmetric_difference(&self.waiting.open) {
            // One that was open is known still, or it is laid out nowhere.
            let is_closed = was.contains(id) && self.drawings.contains_key(id);
            if is_closed || self.options.drawings.contains_key(id) {
                due.add(id.clone());
            }
        }
        for id in self.waiting.open.clone() {
            self.waiting.forget(&id);
        }
        due
    }

    /// Has `now` as the drawings known. Those that wait from now on do not until
    /// they are enough, and what else is another is `due`. Whether a drawing of
    /// an open block is another.
    fn take_known(&mut self, now: Drawings, due: &mut Due) -> bool {
        let is_new_width = std::mem::take(&mut self.waiting.is_new_width);
        let had = std::mem::replace(&mut self.drawings, now);
        if had.is_same(&self.drawings) {
            return false;
        }
        let mut is_open_other = false;
        // The formulas of a block follow each other.
        let mut last: Option<(BlockId, bool)> = None;
        let mut more: BTreeSet<BlockId> = BTreeSet::new();
        for (id, before, after) in changes(&had, &self.drawings) {
            if self.opened.has(id) {
                is_open_other = true;
                if after.is_some() {
                    self.waiting.open.insert(id.clone());
                } else {
                    self.waiting.open.remove(id);
                }
                continue;
            }
            if before.is_some() {
                if self.options.drawings.contains_key(id) {
                    due.add(id.clone());
                } else if after.is_none() {
                    self.waiting.forget(id);
                }
                continue;
            }
            let is_picture = matches!(after, Some(Drawing::Picture(_)));
            if is_new_width || !is_picture {
                due.add(id.clone());
                continue;
            }
            if last.as_ref().is_none_or(|(block, _)| block != top(id)) {
                let document = self.shown.as_deref();
                let long = &mut self.waiting.long;
                let is_long = document.is_some_and(|document| is_long(document, top(id), long));
                if is_long {
                    more.insert(top(id).to_owned());
                }
                last = Some((top(id).to_owned(), is_long));
            }
            match &last {
                Some((block, true)) => {
                    let ids = self.waiting.blocks.entry(block.clone());
                    ids.or_default().insert(id.clone());
                }
                _ => due.add(id.clone()),
            }
        }
        // What is laid out may be `had`, which is then not copied to be changed.
        drop(had);
        let laid_out = &self.options.drawings;
        self.waiting.bring(due, |block, ids, _| {
            more.contains(block) && are_enough(ids.len(), block, laid_out)
        });
        is_open_other
    }

    /// Has what is `due` laid out from now on. Returns the height pass to keep
    /// for that layout: only the blocks of these are measured again.
    fn take_due(&mut self, due: Due) -> Option<Kept> {
        self.set_laid_out(due.ids);
        self.kept_but(&due.blocks)
    }
}

impl ViewState {
    /// Has `drawings` as the ones there are, made for the width the area has
    /// now, and none to come.
    pub(crate) fn set_drawings(&mut self, drawings: Drawings) {
        self.show_drawings(drawings, false);
    }

    /// Has `drawings` as the ones there are, made for the width the area has
    /// now, of which more come if they are `under_way`, and lays the area out
    /// when it is to have others, on the place it showed; the focused link
    /// stays. Only the blocks with another drawing are measured again. A block
    /// that is open ([`crate::opened`]) stays its source.
    pub(crate) fn show_drawings(&mut self, drawings: Drawings, under_way: bool) {
        let area = self.area_mut();
        area.drawn_for = area.text_width;
        if area.drawings.is_same(&drawings) && area.waiting.blocks.is_empty() {
            area.waiting.is_new_width = false;
            return;
        }
        let mut due = area.due_for_open();
        if area.take_known(drawings, &mut due) {
            self.forget_origin_rows();
        }
        // Each layout may bring others on the screen, but each has all that wait
        // in a block, and none begins to wait here: there are no more layouts
        // than blocks with some that wait, and the first.
        loop {
            let on_screen = if self.area().waiting.blocks.is_empty() || !under_way {
                Vec::new()
            } else {
                self.drawn_on_screen()
            };
            let waiting = &mut self.area_mut().waiting;
            waiting.bring(&mut due, |block, ids, due| {
                let is_seen = || on_screen.iter().any(|id| ids.contains(id));
                !under_way || due.blocks.contains(block) || is_seen()
            });
            if due.ids.is_empty() {
                break;
            }
            self.lay_out_due(std::mem::take(&mut due));
        }
        // Made again as they were, they are the ones laid out from now on: the
        // same at the next frame, which then compares none.
        self.area_mut().set_laid_out(Vec::new());
    }

    /// Lays the area out with what is `due`, which is no move of the reader
    /// ([`crate::drawings::AskedFrom`]).
    fn lay_out_due(&mut self, due: Due) {
        let has_moved = self.asked_from != Some(self.asks_from());
        let focus = self.area().focus.clone();
        let began = self.origin_rows();
        let held = self.places_to_keep();
        let kept = self.area_mut().take_due(due);
        self.relayout_keeping(kept);
        self.recount_origin(began);
        self.show_again(held);
        self.area_mut().focus = focus;
        if !has_moved {
            self.asked_from = Some(self.asks_from());
        }
    }

    /// Lays the area out with the blocks that are open now as their source
    /// and the others drawn; whether that is another layout. Only the blocks
    /// that change are measured, and all that wait in them come. The place is
    /// the caller's.
    pub(crate) fn lay_out_opened(&mut self) -> bool {
        let width = self.size().map(|_| self.document_width());
        let area = self.area_mut();
        let mut due = area.due_for_open();
        if due.ids.is_empty() {
            return false;
        }
        let waiting = &mut area.waiting;
        if waiting.bring(&mut due, |block, _, due| due.blocks.contains(block)) {
            waiting.brought += 1;
        }
        let kept = area.take_due(due);
        area.lay_out_keeping(width, kept);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use pathlamp_core::Session;
    use pathlamp_layout::PictureSize;
    use proptest::prelude::*;
    use serde_json::{Value, json};

    use super::*;
    use crate::Size;
    use crate::view::view_state;

    /// The formulas `numbers`, each on a row of its own as a picture and on two
    /// as its source.
    fn lines(numbers: Range<usize>) -> String {
        let more = "+a".repeat(20);
        numbers
            .map(|n| format!("so $x_{{{n}}}{more}$ is\\\n"))
            .collect()
    }

    const SIZE: PictureSize = PictureSize { cols: 3, rows: 1 };

    /// A session that shows `text` on a small screen. Its formulas have pictures,
    /// so that a search opens them, but the view knows none.
    fn shown(text: &str) -> Session {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        session.set_pictures_in_lines(|_| Some(SIZE));
        let (width, height) = (40, 12);
        view_state(&mut session).attach(Size { width, height });
        run(&mut session, "doc.open", json!({ "path": path }));
        view_state(&mut session).show_drawings(Drawings::new(), true);
        session
    }

    fn run(session: &mut Session, method: &str, params: Value) {
        // A search begins at the place shown.
        crate::front_end::report_view(session);
        if let Err(error) = session.dispatch(method, params) {
            // Without a search there is none to go on with.
            assert!(method.starts_with("search."), "{method}: {error:?}");
            assert_ne!(error.code(), -32602, "{method}: {error:?}");
        }
        crate::opened::clear(session);
        crate::view::follow(session);
        crate::view::follow_config(session);
    }

    /// Pictures of the formulas of the document shown whose places in it
    /// `have` one.
    fn pictures(session: &mut Session, have: impl Fn(usize) -> bool) -> Drawings {
        let document = view_state(session).area().document_shown().unwrap();
        let all = pathlamp_core::drawables(&document, 0..usize::MAX).into_iter();
        let all = all.enumerate().filter(|(n, _)| have(*n));
        all.map(|(_, (id, _))| (id, Drawing::Picture(SIZE)))
            .collect()
    }

    /// The lines of the text at the top of the screen and at the cursor, and
    /// whether that is on a character.
    fn place_of(session: &mut Session) -> (usize, Option<usize>, bool) {
        let area = view_state(session).area();
        let top = area.layout.lines[area.top].source.start.line;
        (top, area.cursor_source_line(), area.column.is_some())
    }

    /// How many are laid out, and how many wait. Each that is known is one of
    /// these or of an open block, and of one only.
    fn count(session: &mut Session) -> (usize, usize) {
        let area = view_state(session).area();
        let (known, laid_out) = (&area.drawings, &area.options.drawings);
        let is_known = |id: &&DrawnId| known.contains_key(*id);
        let open: BTreeSet<&DrawnId> = area.opened.ids().filter(is_known).collect();
        assert_eq!(area.waiting.open.iter().collect::<BTreeSet<_>>(), open);
        for (block, ids) in &area.waiting.blocks {
            assert!(!ids.is_empty(), "{block}");
            for id in ids {
                assert!(top(id) == block && is_known(&id), "{id:?}");
                assert!(!laid_out.contains_key(id) && !open.contains(id), "{id:?}");
            }
        }
        let waiting = area.waiting.blocks.values().map(BTreeSet::len).sum();
        let laid_out = laid_out.len();
        assert_eq!(laid_out + waiting + open.len(), known.len());
        (laid_out, waiting)
    }

    /// So the next frame compares none, and holds one map and not two.
    #[test]
    fn the_drawings_laid_out_are_the_very_ones_known_once_none_waits() {
        let mut session = shown(&format!("{}\n{}", "a\\\n".repeat(30), lines(0..300)));
        let known = pictures(&mut session, |n| n < 150);
        let view = view_state(&mut session);
        view.show_drawings(known.clone(), true);
        view.show_drawings(known.clone(), true);
        assert_eq!(count(&mut session), (0, 150), "the premise");
        let view = view_state(&mut session);
        view.show_drawings(known.clone(), false);
        assert!(view.area().options.drawings.is_same(&known));
        assert!(view.area().waiting.blocks.is_empty());
    }

    /// Of a paragraph that is long only by both together.
    #[test]
    fn images_wait_as_formulas_do_and_come_with_them_with_the_place_kept() {
        let both: String = (0..110)
            .map(|n| format!("so $x_{{{n}}}$ is\\\n![a](i{n}.png)\\\n"))
            .collect();
        let text = format!("{}{both}end\n", "words\\\n".repeat(30));
        for (goes_there, under_way) in [(true, true), (false, false)] {
            let mut session = shown(&text);
            let known = pictures(&mut session, |n| n < 150);
            let show = |session: &mut Session, under_way| {
                view_state(session).show_drawings(known.clone(), under_way);
            };
            show(&mut session, true);
            assert_eq!(count(&mut session), (0, 150), "the premise");
            let area = view_state(&mut session).area();
            let document = area.document_shown().unwrap();
            let waiting = area.waiting.blocks.values().flatten();
            let of = waiting.map(|id| pathlamp_core::drawable(&document, id.clone()));
            let images = of.filter(|of| *of == Some(Drawable::Image)).count();
            assert_eq!(images, 75, "every other one is an image");
            // The line of an image, or of the words above them all.
            let line = if goes_there { 90 } else { 12 };
            run(
                &mut session,
                "view.goto",
                json!({"target": "line", "value": line}),
            );
            let before = place_of(&mut session);
            show(&mut session, under_way);
            assert_eq!(count(&mut session), (150, 0), "{goes_there}");
            assert_eq!(place_of(&mut session), before, "{goes_there}");
        }
    }

    #[test]
    fn a_block_is_long_by_its_formulas_and_not_by_its_diagrams() {
        let of = |formulas: usize, diagrams: usize| {
            let formulas = "- $$\n  x\n  $$\n".repeat(formulas);
            let diagrams = "- ```mermaid\n  flowchart TD\n  ```\n".repeat(diagrams);
            let mut session = shown(&format!("a\n\n{formulas}{diagrams}\n"));
            let document = view_state(&mut session).area().document_shown().unwrap();
            let mut known = HashMap::new();
            let asked = ["b2", "b1", "b3", "b0", "c", "b2.1"];
            let asked = asked.map(|id| is_long(&document, id, &mut known));
            assert_eq!(asked[1..], [false; 5]);
            asked[0]
        };
        assert!(!of(FEW, 5));
        assert!(!of(FEW - 1, 5));
        assert!(of(FEW + 1, 0));
        assert!(of(FEW + 1, 5));
    }

    /// Of the blocks beside it none counts, also where the ids begin alike.
    #[test]
    fn those_that_wait_are_enough_when_they_are_as_many_as_the_block_has() {
        let of = |blocks: &[(&str, usize)]| -> Drawings {
            let ids = blocks.iter().flat_map(|(block, count)| {
                (0..*count).map(move |n| DrawnId {
                    block: format!("{block}.{}", n % 3),
                    span: Some(n),
                })
            });
            ids.map(|id| (id, Drawing::Picture(SIZE))).collect()
        };
        let laid_out = of(&[("b1", 300), ("b10", 900), ("b2", 900)]);
        assert!(!are_enough(299, "b1", &laid_out));
        assert!(are_enough(300, "b1", &laid_out));
        assert!(!are_enough(FEW - 1, "b3", &laid_out));
        assert!(are_enough(FEW, "b3", &laid_out));
    }

    /// The formula that is opened lays the paragraph out with those above it
    /// that wait, whose rows are fewer then.
    #[test]
    fn a_search_on_the_screen_keeps_it_when_formulas_above_come() {
        for column in [false, true] {
            let mut session = shown(&lines(0..400));
            let line = |line: usize| json!({"target": "line", "value": line});
            run(&mut session, "view.goto", line(301));
            run(&mut session, "view.column", json!({ "enabled": column }));
            let known = pictures(&mut session, |n| n >= 290);
            view_state(&mut session).show_drawings(known, true);
            let known = pictures(&mut session, |n| !(100..290).contains(&n));
            view_state(&mut session).show_drawings(known, true);
            assert_eq!(count(&mut session), (110, 100), "the premise");
            let top = |session: &mut Session| {
                let area = view_state(session).area();
                area.layout.lines[area.top].source.start.line
            };
            let before = top(&mut session);
            let find = json!({"pattern": format!("x_{{{}}}", before + 2), "mode": "plain"});
            run(&mut session, "search.start", find);
            assert_eq!(count(&mut session), (209, 0), "{column}");
            assert_eq!(top(&mut session), before, "{column}");
        }
    }

    /// The rows above are fewer once those that wait have come with the first
    /// match: the row the search began on is counted again.
    #[test]
    fn a_search_goes_back_to_where_it_began_after_it_has_brought_formulas_above() {
        let update = |n: &str| ("search.update", json!({"pattern": format!("x_{{{n}}}")}));
        let ends = [update("304"), update("none"), ("search.abort", json!({}))];
        for (method, params) in ends {
            let mut session = shown(&lines(0..400));
            let place = json!({"target": "line", "value": 301});
            run(&mut session, "view.goto", place);
            let known = pictures(&mut session, |n| n >= 290);
            view_state(&mut session).show_drawings(known, true);
            let known = pictures(&mut session, |n| !(100..290).contains(&n));
            view_state(&mut session).show_drawings(known, true);
            let top = |session: &mut Session| {
                let area = view_state(session).area();
                area.layout.lines[area.top].source.start.line
            };
            let began = top(&mut session);
            let start = json!({"pattern": "so", "mode": "plain"});
            run(&mut session, "search.start", start);
            assert_eq!(count(&mut session).1, 100, "the premise");
            for n in ["303", "302"] {
                let (method, params) = update(n);
                run(&mut session, method, params);
                assert_eq!(
                    (count(&mut session).1, top(&mut session)),
                    (0, began),
                    "{n}"
                );
            }
            run(&mut session, method, params.clone());
            assert_eq!(top(&mut session), began, "{method} {params}");
        }
    }

    /// The letters before led far away: the view stands where the search began
    /// before the formulas above that come, though the row of that is known.
    #[test]
    fn a_search_goes_back_to_where_it_began_and_brings_formulas_above() {
        let mut session = shown(&format!(
            "{}\n{}far away\n",
            lines(0..400),
            "w\n\n".repeat(60)
        ));
        let place = json!({"target": "line", "value": 301});
        run(&mut session, "view.goto", place);
        let known = pictures(&mut session, |n| n >= 290);
        view_state(&mut session).show_drawings(known, true);
        let known = pictures(&mut session, |n| !(100..290).contains(&n));
        view_state(&mut session).show_drawings(known, true);
        let (began, ..) = place_of(&mut session);
        let find = json!({"pattern": "far", "mode": "plain"});
        run(&mut session, "search.start", find);
        assert_ne!(place_of(&mut session).0, began, "the premise");
        assert_eq!(count(&mut session).1, 100, "the premise");
        let find = json!({ "pattern": format!("x_{{{}}}", began + 2) });
        run(&mut session, "search.update", find);
        assert_eq!(
            (count(&mut session).1, place_of(&mut session).0),
            (0, began)
        );
    }

    /// The formula that is left is drawn again, and all that wait above it in its
    /// block come with it.
    #[test]
    fn a_search_that_goes_on_in_another_block_keeps_the_screen() {
        let text = format!(
            "{}\n{}\ntail\n\n{}",
            lines(0..400),
            lines(400..404),
            "w\n\n".repeat(40)
        );
        let ends = ["search.accept", "search.abort"];
        let ways = ["x_{402}", "tail", "none", "x_{399}"].map(|to| ends.map(|end| (to, end)));
        for (to, end) in ways.into_iter().flatten() {
            for column in [false, true] {
                let places = [false, true].map(|waits| {
                    let mut session = shown(&text);
                    let place = json!({"target": "line", "value": 399});
                    run(&mut session, "view.goto", place);
                    run(&mut session, "view.column", json!({ "enabled": column }));
                    let known = pictures(&mut session, |n| n >= 290);
                    view_state(&mut session).show_drawings(known, waits);
                    let find = json!({"pattern": "x_{398}", "mode": "plain"});
                    run(&mut session, "search.start", find);
                    let known = pictures(&mut session, |n| !(100..290).contains(&n));
                    view_state(&mut session).show_drawings(known.clone(), waits);
                    let many = if waits { 100 } else { 0 };
                    assert_eq!(count(&mut session).1, many, "the premise");
                    let mut places = vec![place_of(&mut session)];
                    run(&mut session, "search.update", json!({ "pattern": to }));
                    places.push(place_of(&mut session));
                    view_state(&mut session).show_drawings(known, waits);
                    places.push(place_of(&mut session));
                    run(&mut session, end, json!({}));
                    places.push(place_of(&mut session));
                    places
                });
                assert_eq!(places[1], places[0], "{to} {end} {column}");
            }
        }
    }

    /// And those of no other block, whose rows stay.
    #[test]
    fn those_come_whose_block_has_other_links() {
        let above = "a\\\n".repeat(30);
        let mut session = shown(&format!("{above}{}\n{}", lines(0..210), lines(210..420)));
        let known = pictures(&mut session, |n| n % 210 < 100);
        view_state(&mut session).show_drawings(known, true);
        assert_eq!(count(&mut session), (0, 200), "the premise");
        let old = view_state(&mut session).area().document_shown().unwrap();
        let mut new = Document::clone(&old);
        let area = view_state(&mut session).area_mut();
        area.bring_relinked(&old, &new);
        assert_eq!(count(&mut session), (0, 200));
        new.blocks[1].spans.pop();
        view_state(&mut session)
            .area_mut()
            .bring_relinked(&old, &new);
        assert_eq!(count(&mut session), (100, 100));
        let area = view_state(&mut session).area();
        assert!(area.options.drawings.keys().all(|id| id.block == "b2"));
    }

    /// Only the block with the link is laid out, so its formulas come and those
    /// of the other wait on.
    #[test]
    fn those_come_whose_block_gets_a_link() {
        let (above, first) = ("a\\\n".repeat(30), lines(0..210));
        let second = lines(210..420);
        let mut session = shown(&format!("{above}{first}[a](b.md)\n\n{second}"));
        // The view has the document from before the link was woven in.
        let area = view_state(&mut session).area_mut();
        let mut old = Document::clone(&area.document_shown().unwrap());
        old.blocks[0].spans.pop();
        area.shown = Some(std::sync::Arc::new(old));
        let known = pictures(&mut session, |n| n % 210 < 100);
        view_state(&mut session).show_drawings(known, true);
        assert_eq!(count(&mut session), (0, 200), "the premise");
        crate::view::reweave(&mut session);
        assert_eq!(count(&mut session), (100, 100));
    }

    #[derive(Debug, Clone)]
    enum Step {
        Run(&'static str, Value),
        /// These formulas have a picture too.
        Known(Range<usize>),
        /// These have none any more.
        Gone(Range<usize>),
    }

    fn any_step() -> impl Strategy<Value = Step> {
        let pattern = || {
            let text = prop_oneof![1 => Just("x_{none"), 1 => Just("so")].prop_map(String::from);
            prop_oneof![1 => text, 3 => (0..400usize).prop_map(|n| format!("x_{{{n}}}"))]
        };
        let start = pattern()
            .prop_map(|text| Step::Run("search.start", json!({"pattern": text, "mode": "plain"})));
        let update =
            pattern().prop_map(|text| Step::Run("search.update", json!({ "pattern": text })));
        let plain = |method: &'static str| Just(Step::Run(method, json!({})));
        prop_oneof![
            4 => (0..400usize, 1..150usize).prop_map(|(from, count)| Step::Known(from..from + count)),
            1 => (0..400usize, 1..150usize).prop_map(|(from, count)| Step::Gone(from..from + count)),
            2 => (1..400usize).prop_map(|line| {
                Step::Run("view.goto", json!({"target": "line", "value": line}))
            }),
            2 => start,
            4 => update,
            1 => plain("search.next"),
            2 => plain("search.abort"),
            1 => plain("search.accept"),
            1 => plain("search.clear"),
            1 => any::<bool>().prop_map(|on| Step::Run("view.column", json!({ "enabled": on }))),
            1 => any::<bool>().prop_map(|on| {
                let set = json!({"name": "view.join_lines", "value": on});
                Step::Run("config.set", set)
            }),
        ]
    }

    /// 24 cases, unless `PROPTEST_CASES` says otherwise.
    fn config() -> ProptestConfig {
        let mut config = ProptestConfig {
            failure_persistence: None,
            ..ProptestConfig::default()
        };
        if std::env::var_os("PROPTEST_CASES").is_none() {
            config.cases = 24;
        }
        config
    }

    proptest! {
        #![proptest_config(config())]

        /// Whatever searches are begun and given up, the cursor is on the text it
        /// is on in a viewer where none waits.
        #[test]
        fn the_place_of_a_search_is_that_of_a_viewer_where_none_waits(
            steps in prop::collection::vec(any_step(), 1..16),
        ) {
            let text = format!("{}\n{}", lines(0..230), lines(230..460));
            let mut sessions = [shown(&text), shown(&text)];
            let mut have = std::collections::HashSet::new();
            for step in &steps {
                match step {
                    Step::Known(numbers) => have.extend(numbers.clone()),
                    Step::Gone(numbers) => have.retain(|n| !numbers.contains(n)),
                    Step::Run(..) => {}
                }
                let mut places = Vec::new();
                for (session, waits) in sessions.iter_mut().zip([true, false]) {
                    if let Step::Run(method, params) = step {
                        run(session, method, params.clone());
                        count(session);
                    }
                    let known = pictures(session, |n| have.contains(&n));
                    view_state(session).show_drawings(known, waits);
                    count(session);
                    places.push(place_of(session));
                }
                prop_assert_eq!(&places[0], &places[1], "after {:?}", step);
            }
        }
    }
}
