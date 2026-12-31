//! The drawn blocks that a search has *opened*: shown as their source, so
//! that the match in them can be seen. A formula on lines of its own in a
//! paragraph is one here, and so is an image that may have a picture, and
//! the paragraph round it is not.
//!
//! Which blocks are open follows from what the searches have done
//! ([`SearchTrail`]) alone:
//!
//! * the block of a match is opened when a search leads there, and stays
//!   open while the search goes on elsewhere;
//! * another pattern of the search in progress begins with the blocks that
//!   were open when that search began, and giving the search up gives those
//!   back;
//! * a clear closes them all, those that a search in progress would give
//!   back too.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use pathlamp_core::{Document, SearchTrail, Session};
use pathlamp_layout::{Drawing, Drawings, DrawnId};
use pathlamp_nav::ReAnchor;
use pathlamp_text::Pos;

use crate::drawings::place_at;
use crate::held::{DrawnRow, HeldPlace};
use crate::mouse::markup_only;
use crate::search_mode::{Kept, Origin, Searched};
use crate::view::{DocView, ViewState, view_state};

/// A block as it was called when it was opened: its id then, and how many
/// reloads there had been. It stays when a reload gives the block another id.
type Name = (u64, DrawnId);

/// Blocks that are open, by their id in the text shown.
type Blocks = BTreeMap<DrawnId, Name>;

/// Which blocks of the document shown are open.
#[derive(Debug, Clone, Default)]
pub(crate) struct Opened {
    blocks: Blocks,
    /// Those that were when the search in progress began.
    before: Option<Blocks>,
    /// What the searches had done when the view last looked.
    seen: SearchTrail,
    /// How many reloads there have been.
    reloads: u64,
}

/// What the searches have done since the view last looked.
#[derive(Debug, Default)]
pub(crate) struct Looked {
    /// The block a search has led into, last.
    led: Option<DrawnId>,
    /// Whether that was closed on the screen the search is to go on from.
    newly: bool,
    /// Whether the search goes from where it began: it has just begun, or has
    /// another pattern.
    anew: bool,
    /// Whether the search was accepted.
    accepted: bool,
}

impl Opened {
    /// Whether the block `id` is open.
    pub(crate) fn has(&self, id: &DrawnId) -> bool {
        self.blocks.contains_key(id)
    }

    /// The blocks that are open.
    pub(crate) fn ids(&self) -> impl Iterator<Item = &DrawnId> {
        self.blocks.keys()
    }

    /// Those of `drawings` that are shown: the ones of blocks that are not
    /// open. They are the same ones when none is of an open block.
    pub(crate) fn closed(&self, drawings: &Drawings) -> Drawings {
        let mut closed = drawings.clone();
        for id in self.ids().filter(|id| drawings.contains_key(id)) {
            closed.remove(id);
        }
        closed
    }

    /// Takes in what the searches have done since the view last looked: they
    /// have led to the block `led`, last.
    pub(crate) fn advance(&mut self, now: SearchTrail, led: Option<DrawnId>) -> Looked {
        let was = std::mem::replace(&mut self.seen, now);
        let begins = now.begun != was.begun && now.begun.is_some();
        let gave_up = now.aborts != was.aborts;
        let shown = self.blocks.clone();
        if now.clears != was.clears {
            self.close_all();
        }
        if begins {
            self.before = Some(self.blocks.clone());
        } else if let Some(before) = &self.before
            && (now.patterns != was.patterns || gave_up)
        {
            self.blocks.clone_from(before);
        }
        if now.begun.is_none() {
            self.before = None;
        }
        let anew = now.begun.is_some() && (begins || now.patterns != was.patterns);
        let mut newly = false;
        if let Some(id) = &led
            && !self.has(id)
        {
            newly = anew || shown == self.blocks;
            let name = (self.reloads, id.clone());
            self.blocks.insert(id.clone(), name);
        }
        Looked {
            newly,
            anew,
            accepted: was.begun.is_some() && now.begun.is_none() && !gave_up && led.is_some(),
            led,
        }
    }

    fn close_all(&mut self) {
        self.blocks.clear();
        if let Some(before) = &mut self.before {
            before.clear();
        }
    }

    /// Whether a search has led to a match since the view last looked. A
    /// match opens its block once: the reader goes on from there.
    pub(crate) fn is_led(&self, now: &SearchTrail) -> bool {
        now.led != self.seen.led
    }

    /// Closes every block for the last of `clears` runs of `search.clear`.
    fn clear_seen(&mut self, clears: u64) {
        self.seen.clears = clears;
        self.close_all();
    }

    /// Another document is shown: none of its blocks is open.
    pub(crate) fn forget(&mut self) {
        self.close_all();
    }

    /// What tells these blocks from any others in the layout of a text and
    /// of its reloads.
    pub(crate) fn mark(&self) -> u64 {
        mark_of(&self.blocks)
    }

    /// [`Self::mark`] of the blocks that were open when the search in
    /// progress began.
    fn mark_before(&self) -> u64 {
        self.before.as_ref().map_or(0, mark_of)
    }

    /// Whether more blocks are open than were when the search in progress
    /// began.
    pub(crate) fn has_more(&self) -> bool {
        self.before
            .as_ref()
            .is_some_and(|before| *before != self.blocks)
    }

    /// Whether `search.clear` has run since the view last looked: `clears` is
    /// how many times it has.
    pub(crate) fn is_cleared(&self, clears: u64) -> bool {
        self.seen.clears != clears
    }

    /// The text `old` was reloaded as `new`: a block stays open as the one
    /// with the same source, of several the one in the same place in their
    /// order, and one that was edited as the one that has its lines. One that
    /// is gone is forgotten.
    pub(crate) fn re_anchor(&mut self, old: &Document, new: &Document) {
        self.reloads += 1;
        if self.blocks.is_empty() && self.before.as_ref().is_none_or(Blocks::is_empty) {
            return;
        }
        let reload = Reload {
            old,
            new,
            then: drawables(old),
            now: drawables(new),
            places: ReAnchor::new(&old.text, &new.text, &[], &[]),
        };
        for blocks in std::iter::once(&mut self.blocks).chain(&mut self.before) {
            *blocks = std::mem::take(blocks)
                .into_iter()
                .filter_map(|(id, name)| Some((reload.again(&id)?, name)))
                .collect();
        }
    }
}

fn mark_of(blocks: &Blocks) -> u64 {
    if blocks.is_empty() {
        return 0;
    }
    let mut names: Vec<&Name> = blocks.values().collect();
    names.sort_unstable();
    let mut hasher = DefaultHasher::new();
    names.hash(&mut hasher);
    hasher.finish()
}

/// All that may be drawn of `document`, in order, with the source of each.
fn drawables(document: &Document) -> Vec<(DrawnId, Range<usize>)> {
    #[cfg(test)]
    tests::LISTED.with(|listed| listed.set(listed.get() + 1));
    pathlamp_core::drawables(document, 0..usize::MAX)
}

/// A reload of the text `old` as `new`, with the [`drawables`] of both.
struct Reload<'a> {
    old: &'a Document,
    new: &'a Document,
    then: Vec<(DrawnId, Range<usize>)>,
    now: Vec<(DrawnId, Range<usize>)>,
    places: ReAnchor<'a>,
}

impl Reload<'_> {
    /// The block `id` of the old text in the new; see
    /// [`Opened::re_anchor`].
    fn again(&self, id: &DrawnId) -> Option<DrawnId> {
        let (was, is) = (self.old.text.text(), self.new.text.text());
        let at = self.then.iter().position(|(of, _)| of == id)?;
        let source = self.then[at].1.clone();
        let text = &was[source.clone()];
        let same = |(_, source): &&(DrawnId, Range<usize>)| was[source.clone()] == *text;
        let twins = self.then.iter().filter(same).count();
        let before = self.then[..at].iter().filter(same).count();
        let kind = pathlamp_core::drawable(self.old, id.clone());
        let now = self.now.iter();
        let mut found = now.filter(|(_, source)| is[source.clone()] == *text);
        if found.clone().count() == twins {
            return found.nth(before).map(|(id, _)| id.clone());
        }
        // Edited, or one of the same came or went.
        let lines = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1));
        let known = |source: &str| {
            let mut then = self.then.iter();
            then.any(|(_, of)| was[of.clone()] == *source)
        };
        lines
            .filter(|at| *at < text.len())
            .filter_map(|at| place_at(self.new, self.places.character(source.start + at)?))
            .find(|(id, source)| {
                let now = &is[source.clone()];
                let same_kind = || pathlamp_core::drawable(self.new, id.clone()) == kind;
                (now == text || !known(now)) && same_kind()
            })
            .map(|(id, _)| id)
    }
}

/// Where the area stood before the view followed a search.
pub(crate) struct Stood {
    top: usize,
    /// In the cursor mode, which a search stays in.
    place: Option<HeldPlace>,
}

impl DocView {
    pub(crate) fn stood(&mut self) -> Stood {
        Stood {
            top: self.global_top(),
            place: self.column.and_then(|_| self.place_to_keep(None)),
        }
    }

    /// Has the blocks that are open found again in `new`, a reload of the
    /// document shown.
    pub(crate) fn reopen_in(&mut self, new: &Document) {
        let other = self.other.as_ref().filter(|_| self.written);
        let old = other.map(|other| other.document.clone());
        if let Some(old) = old.or_else(|| self.shown.clone()) {
            self.opened.re_anchor(&old, new);
        }
    }

    /// The first row of what is open at the cursor, `id`: the block that its
    /// row is of, or the formula or image in that.
    fn first_row(&self, id: &DrawnId) -> Option<usize> {
        let from = if id.span.is_some() {
            place_at(self.shown.as_deref()?, self.text_at_cursor()?)?
                .1
                .start
        } else {
            0
        };
        let block = &self.layout.lines.get(self.cursor)?.block;
        // The blank row above a block has its id, and in a quote the bar as a
        // run. The bottom of a frame without a closing fence shows no source.
        let within = |at: &usize| {
            let row = &self.layout.lines[*at];
            let shows = || self.layout.map.units(*at).next().is_some();
            let framed = || row.runs.iter().any(|run| run.class == "code.frame");
            row.block == *block && row.source.end.offset >= from && (shows() || framed())
        };
        let above = (0..self.cursor).rev().take_while(within);
        Some(self.global_cursor() - above.count())
    }

    /// The top that the screen keeps, of `rows` rows from `top`, now that the
    /// cursor is on a match in the block that `looked` says: where the block
    /// was opened on that screen and the match fits below its first row, or
    /// where an accepted match is on it already.
    pub(crate) fn top_kept(&self, looked: &Looked, top: usize, rows: usize) -> Option<usize> {
        let id = looked.led.as_ref()?;
        let (here, _) = self.drawable_at_cursor()?;
        if here != *id || !self.drawings.contains_key(id) {
            return None;
        }
        let on_screen = |row: usize| (top..top + rows).contains(&row);
        let begins = looked.accepted || self.first_row(id).is_some_and(on_screen);
        (begins && on_screen(self.global_cursor())).then_some(top)
    }

    /// The row of the drawing to put the cursor on when the open block it is
    /// in is drawn again: as far down in the frame as it is now, and in the
    /// room of a picture, which has no frame, as far down as in the block.
    fn row_when_drawn(&self) -> Option<DrawnRow> {
        let row = self.layout.lines.get(self.cursor)?;
        let (id, _) = self.drawable_at_cursor()?;
        let drawing = self.drawings.get(&id)?;
        if !self.opened.has(&id) || markup_only(row) {
            return None;
        }
        let below = self.global_cursor() - self.first_row(&id)?;
        self.as_drawn(match drawing {
            Drawing::Text(_) => below.checked_sub(1)?,
            Drawing::Picture(_) => below,
        })
    }
}

/// What [`ViewState::follow_opened`] leaves for the view to go to the match.
#[derive(Default)]
pub(crate) struct Lead {
    /// The top of the screen the search goes on from, as far as the block it
    /// has led into is to stay on it ([`DocView::top_kept`]).
    pub(crate) top: Option<usize>,
    /// Whether the area was laid out again.
    pub(crate) changed: bool,
}

/// Where the view goes in the cursor mode, and with what: see
/// [`crate::view::follow`].
pub(crate) struct Going<'a> {
    pub(crate) moved: &'a mut Option<Searched>,
    /// The place the search began at, to be shown first.
    pub(crate) began: &'a mut Option<(Origin, usize)>,
    pub(crate) kept: &'a mut Option<Kept>,
    /// Where the session has the search begin.
    pub(crate) start: Option<Pos>,
}

impl ViewState {
    /// Lays the area out with the blocks that the searches have opened and
    /// closed (`looked`), in `rows` rows, before the view goes to the match.
    /// `stood` is where it stood, in the same text.
    pub(crate) fn follow_opened(
        &mut self,
        looked: &Looked,
        stood: Option<Stood>,
        going: Going<'_>,
        rows: usize,
    ) -> Lead {
        let Going {
            moved,
            began,
            kept,
            start,
        } = going;
        let origin = moved.and_then(|moved| moved.origin);
        // Formulas that come with the block opened, or with one closed, move what
        // is below them, so the top is that of the place then: the view has to
        // stand on it before.
        let brings = |area: &DocView| {
            let led = looked.led.as_ref();
            led.is_some_and(|id| area.waiting.has_beside(id))
                || area.waiting.has_beside_closed(&area.opened)
        };
        let mut top = None;
        let mut changed = false;
        if let Some((origin, start)) = origin.zip(start).filter(|_| looked.anew && looked.newly) {
            // Whatever the letters before have led to, the screen is the one
            // the search began on.
            let stays = !brings(self.area());
            let (origin, again) = self.origin_drawn(origin, start, rows, stays);
            changed |= again;
            if let Some(moved) = moved {
                moved.origin = Some(origin);
            }
            if let Some((began, _)) = began {
                *began = origin;
            }
            top = Some(origin.top());
        } else if looked.newly || looked.accepted {
            top = stood.as_ref().map(|stood| stood.top);
        }
        let area = self.area_mut();
        let place = (top.is_some() && brings(area)).then(|| area.place_to_keep(None));
        let is_laid_out = self.lay_out_opened();
        changed |= is_laid_out;
        if let Some(place) = place.flatten().filter(|_| is_laid_out) {
            self.area_mut().show_again(place, rows);
            top = Some(self.area().global_top());
        }
        if changed && kept.is_some() {
            let origin = moved.and_then(|moved| moved.origin);
            let hscroll = self.area().hscroll;
            if looked.anew {
                *began = began.or(origin.map(|origin| (origin, hscroll)));
            } else if let Some(place) = stood.and_then(|stood| stood.place) {
                self.area_mut().show_again(place, rows);
                *kept = self.area().keep_for_search(*moved);
            }
        }
        Lead { top, changed }
    }

    /// `origin` with the rows it has while the blocks that the search in
    /// progress has opened are drawn, and whether the area was laid out for
    /// that and shows it. The area `stays` as it is when the rows are those.
    fn origin_drawn(
        &mut self,
        origin: Origin,
        start: Pos,
        rows: usize,
        stays: bool,
    ) -> (Origin, bool) {
        let area = self.area_mut();
        if stays && area.counts_with(&origin, area.opened.mark_before()) {
            return (origin, false);
        }
        let before = area.opened.before.clone().unwrap_or_default();
        let blocks = std::mem::replace(&mut area.opened.blocks, before);
        let hscroll = area.hscroll;
        self.lay_out_opened();
        let origin = self.show_origin(origin, start, hscroll, rows);
        self.area_mut().opened.blocks = blocks;
        (origin, true)
    }
}

/// Ends the choice of a link once `search.clear` has run, and draws the
/// blocks again that are open: the cursor stays on its text, or in its
/// block, and on its row of the screen.
/// The session is where it was, also when the cursor mode has no character of
/// a drawing to be on.
pub(crate) fn clear(session: &mut Session) {
    let clears = session.search_trail().clears;
    let view = view_state(session);
    if !view.area().opened.is_cleared(clears) {
        return;
    }
    // `esc` is `search.clear` in the vi and emacs profiles.
    view.end_choice();
    let area = view.area_mut();
    if !area.waiting.leaves_open_out() {
        // Nothing is drawn again: the view is not touched.
        area.opened.clear_seen(clears);
        return;
    }
    let position = view.active().position();
    let told = view.reported == position;
    let drawn = view.area().row_when_drawn();
    let [mut area, _] = view.places_to_keep();
    if let Some(place) = area.as_mut().filter(|_| drawn.is_some()) {
        place.held.drawn = drawn;
    }
    view.area_mut().opened.clear_seen(clears);
    view.lay_out_opened();
    view.show_again([area, None]);
    if told && !view.dir_shown() {
        let position = view.active().position();
        view.reported = position.map(|position| position.rows_untold());
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::Size;

    /// Only a block that is open costs a copy.
    #[test]
    fn the_drawings_shown_are_the_same_ones_while_none_of_them_is_open() {
        let of = |ids: &[&str]| -> Drawings {
            let size = pathlamp_layout::PictureSize { cols: 3, rows: 1 };
            let all = ids.iter();
            all.map(|id| ((*id).into(), Drawing::Picture(size)))
                .collect()
        };
        let drawings = of(&["b1", "b2"]);
        let mut opened = Opened::default();
        assert!(opened.closed(&drawings).is_same(&drawings));
        let mut open = |id: &str| {
            opened.blocks.insert(id.into(), (0, id.into()));
            opened.closed(&drawings)
        };
        assert!(open("b3").is_same(&drawings), "one that has none");
        assert_eq!(open("b2"), of(&["b1"]));
        assert_eq!(drawings, of(&["b1", "b2"]));
    }

    /// A view of the searches of a session that is told of each at once.
    #[derive(Default)]
    struct Searches {
        trail: SearchTrail,
        begun: u64,
        opened: Opened,
    }

    impl Searches {
        fn look(&mut self, led: Option<&str>) -> Vec<&str> {
            self.opened.advance(self.trail, led.map(DrawnId::from));
            let open = self.opened.blocks.keys();
            open.map(|id| id.block.as_str()).collect()
        }

        /// `search.start`, also over a search in progress.
        fn start(&mut self, led: Option<&str>) -> Vec<&str> {
            self.begun += 1;
            self.trail.begun = Some(self.begun);
            self.look(led)
        }

        /// `search.update` with another pattern.
        fn update(&mut self, led: Option<&str>) -> Vec<&str> {
            self.trail.patterns += 1;
            self.look(led)
        }

        /// `search.next` and `search.prev`.
        fn step(&mut self, led: Option<&str>) -> Vec<&str> {
            self.look(led)
        }

        fn abort(&mut self) -> Vec<&str> {
            self.trail.begun = None;
            self.trail.aborts += 1;
            self.look(None)
        }

        fn clear(&mut self) -> Vec<&str> {
            self.trail.clears += 1;
            self.look(None)
        }

        fn accept(&mut self, led: Option<&str>) -> Vec<&str> {
            self.trail.begun = None;
            self.look(led)
        }
    }

    #[test]
    fn another_pattern_of_a_search_closes_what_only_the_last_one_led_into() {
        let mut searches = Searches::default();
        assert_eq!(searches.start(Some("1")), ["1"]);
        assert_eq!(searches.accept(Some("1")), ["1"]);
        assert_eq!(searches.start(Some("2")), ["1", "2"]);
        assert_eq!(searches.step(Some("3")), ["1", "2", "3"]);
        assert_eq!(searches.update(Some("4")), ["1", "4"]);
        assert_eq!(searches.update(None), ["1"]);
        assert_eq!(searches.update(Some("1")), ["1"]);
        assert_eq!(searches.update(Some("2")), ["1", "2"]);
        assert_eq!(searches.accept(Some("2")), ["1", "2"]);
        assert_eq!(searches.start(None), ["1", "2"]);
        assert_eq!(searches.update(None), ["1", "2"]);
    }

    const NONE: [&str; 0] = [];

    /// The clear stands when the search is given up after it, also for what
    /// an earlier search had opened.
    #[test]
    fn an_abort_gives_back_what_was_open_but_for_what_was_cleared_since() {
        let mut searches = Searches::default();
        searches.start(Some("1"));
        searches.accept(Some("1"));
        assert_eq!(searches.start(Some("2")), ["1", "2"]);
        assert_eq!(searches.abort(), ["1"]);
        assert_eq!(searches.step(Some("2")), ["1", "2"]);
        assert_eq!(searches.start(Some("3")), ["1", "2", "3"]);
        assert_eq!(searches.clear(), NONE);
        assert_eq!(searches.step(Some("2")), ["2"]);
        assert_eq!(searches.update(Some("3")), ["3"]);
        assert_eq!(searches.abort(), NONE);
        searches.step(Some("1"));
        assert_eq!(searches.clear(), NONE);
    }

    /// By `search.start`, and by the prompt, which gives the search in
    /// progress up first.
    #[test]
    fn a_search_begun_over_another_begins_with_what_that_had_open() {
        for by_prompt in [false, true] {
            let mut searches = Searches::default();
            searches.start(Some("1"));
            if by_prompt {
                searches.trail.aborts += 1;
            }
            assert_eq!(searches.start(Some("2")), ["1", "2"], "{by_prompt}");
            assert_eq!(searches.update(Some("3")), ["1", "3"], "{by_prompt}");
            assert_eq!(searches.abort(), ["1"], "{by_prompt}");
        }
    }

    thread_local! {
        /// How many times [`drawables`] has listed those of a document.
        pub(super) static LISTED: Cell<usize> = const { Cell::new(0) };
    }

    /// However many blocks are open, of a large document too.
    #[test]
    fn a_reload_lists_the_blocks_of_each_text_once() {
        let diagram = |n: usize| format!("```mermaid\nflowchart TD\n    a[Node{n}]\n```\n\n");
        let text: String = (0..9).map(diagram).collect();
        let parsed = |text: &str| {
            let mut session = Session::with_extensions(&[crate::register]);
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("doc.md");
            std::fs::write(&path, text).unwrap();
            session.dispatch("doc.open", json!({"path": path})).unwrap();
            session.current_document().unwrap()
        };
        let (old, new) = (parsed(&text), parsed(&format!("above\n\n{text}")));
        let ids = |document: &Document| -> Vec<DrawnId> {
            let all = drawables(document).into_iter();
            all.map(|(id, _)| id).collect()
        };
        let mut searches = Searches::default();
        for id in ids(&old) {
            searches.step(Some(&id.block));
        }
        searches.start(None);
        let expected = ids(&new);
        LISTED.set(0);
        searches.opened.re_anchor(&old, &new);
        assert_eq!(LISTED.get(), 2);
        assert!(expected.iter().all(|id| searches.opened.has(id)));
    }

    /// Far down a document a search into a drawn block, the clear and the
    /// switch to the text as written and back measure that block alone.
    #[test]
    fn only_the_block_that_is_opened_or_closed_is_measured() {
        let text = |n: usize| match n {
            1500 => "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n\n".to_owned(),
            _ => format!("item {n}\n\n"),
        };
        let text: String = (0..2000).map(text).collect();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        let (width, height) = (40, 12);
        view_state(&mut session).attach(Size { width, height });
        let measured = Arc::new(AtomicUsize::new(0));
        let told = Arc::clone(&measured);
        let area = view_state(&mut session).area_mut();
        area.measure_probe = Some(Arc::new(move |pieces| {
            told.fetch_add(pieces.len(), Ordering::Relaxed);
        }));
        let run = |session: &mut Session, method: &str, params: Value| {
            session.dispatch(method, params).unwrap();
            crate::opened::clear(session);
            crate::view::follow(session);
        };
        run(&mut session, "doc.open", json!({"path": path}));
        run(
            &mut session,
            "search.start",
            json!({"pattern": "item 1505"}),
        );
        run(&mut session, "search.accept", json!({}));
        let (document, width, options) = {
            let area = view_state(&mut session).area();
            let shown = area.document_shown().unwrap();
            (shown, area.text_width, area.options.width)
        };
        let glyphs = view_state(&mut session).glyphs;
        let drawings = session.all_drawings(&document, width, options, glyphs);
        assert_eq!(drawings.len(), 1, "the premise");
        view_state(&mut session).set_drawings(drawings);
        assert!(measured.swap(0, Ordering::Relaxed) > 1500, "the premise");

        run(&mut session, "search.start", json!({"pattern": "Beta"}));
        assert!(view_state(&mut session).area().options.drawings.is_empty());
        run(&mut session, "search.clear", json!({}));
        assert_eq!(view_state(&mut session).area().options.drawings.len(), 1);
        run(&mut session, "search.next", json!({}));
        let few = measured.swap(0, Ordering::Relaxed);
        assert!(few < 200, "{few} pieces measured");

        run(&mut session, "view.format", json!({}));
        measured.store(0, Ordering::Relaxed);
        run(&mut session, "search.clear", json!({}));
        run(&mut session, "view.format", json!({}));
        assert_eq!(view_state(&mut session).area().options.drawings.len(), 1);
        let few = measured.load(Ordering::Relaxed);
        assert!(few < 200, "{few} pieces measured after the switch");
    }
}
