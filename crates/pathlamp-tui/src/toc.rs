//! The table of contents pane: the headings of the open document as
//! `doc.outline` gives them, indented by level, with the selection on
//! the heading the reading position is under, and `toc.collapse` and
//! `toc.expand`.
//!
//! The outline is read when the view has followed the session to a new
//! document ([`refresh`], [`Toc::load`]); it is not part of the layout. What is
//! collapsed is client state kept per document, so it survives closing
//! and reopening the pane and moving away from the document and back.
//!
//! A source document's outline is empty until its highlighting job has
//! finished; the client then hears `sym.upgraded` and reads it again
//! ([`refresh`]). The event is published on the main thread, in the
//! turn of the loop that collects the job, and that turn ends with a
//! `refresh`: nothing has to wake the loop for it. The client must have
//! subscribed by then, so the loop does when it opens its first
//! document ([`subscribe`]), before any turn.
//!
//! * **Following.** The selected entry is the last heading that starts
//!   at or before the cursor's source line, or, when that heading is
//!   hidden by a collapsed ancestor, the ancestor. Where several
//!   headings start on the cursor's line, the cursor's source offset
//!   tells them apart ([`Place`]): the last that starts at or before
//!   it, the first when it is before them all. Nothing is stored:
//!   moving the cursor (any command, `view.goto` included) is all it
//!   takes.
//! * **Moving in the pane** is moving the document: in the `toc`
//!   context the keys go to `view.goto target=heading`, the one code
//!   path to a heading, and the selection follows.
//! * **Collapsing** a heading hides the headings below it, those that
//!   follow it up to the next of its own level or a higher one.

use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::Receiver;

use pathlamp_core::command::Event as Published;
use pathlamp_core::command::{
    CommandSpec, Empty, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::{Heading, Session};
use ratatui::buffer::Buffer;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::pane_rows::{self, Fold, Look, Row};
use crate::view::ViewState;

/// One heading of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    level: u8,
    slug: String,
    text: String,
    /// The source line, from 1, the heading starts on.
    line: usize,
    /// The byte offset of the start of the heading; 0 for an outline
    /// that gives none.
    offset: usize,
}

/// Where the reader is in the document: the source line and the source
/// offset of the cursor (see `DocView::cursor_reach`). The offset only
/// matters among entries on one line.
pub(crate) type Place = (usize, usize);

/// Where a step of [`Toc::step`] goes: the source line, and for an
/// entry that shares its line with another, its source offset, so that
/// the row that shows it can be found.
pub(crate) type Target = (usize, Option<usize>);

/// The outline of the open document and what is collapsed in it.
#[derive(Debug, Default)]
pub(crate) struct Toc {
    /// The path of the document `entries` belong to.
    path: Option<String>,
    /// The document and edition the outline was last read for.
    read: Option<(String, pathlamp_core::Edition)>,
    entries: Vec<Entry>,
    /// The slugs collapsed, by the path of the document.
    collapsed: HashMap<String, BTreeSet<String>>,
    /// The text `pane.filter` narrows the headings to; empty for none.
    filter: String,
    /// With a fuzzy filter, the indices `text.fuzzy` kept, in document
    /// order; `None` for a substring filter.
    kept: Option<Vec<usize>>,
    /// The session's `sym.upgraded` events, once subscribed.
    events: Option<Receiver<Published>>,
}

impl Toc {
    /// Takes the headings of a `doc.outline` result for the document at
    /// `path`; none for a result that is not one (a document with no
    /// outline).
    pub(crate) fn load(&mut self, path: Option<String>, outline: Option<&Value>) {
        let entries = outline
            .and_then(|o| o["headings"].as_array())
            .map(|headings| {
                headings
                    .iter()
                    .filter_map(|h| {
                        Some(Entry {
                            level: u8::try_from(h["level"].as_u64()?).ok()?,
                            slug: h["slug"].as_str()?.to_owned(),
                            text: h["text"].as_str()?.to_owned(),
                            line: usize::try_from(h["location"]["pos"]["line"].as_u64()?).ok()?,
                            offset: h["location"]["pos"]["offset"]
                                .as_u64()
                                .and_then(|o| usize::try_from(o).ok())
                                .unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.take(path, entries);
    }

    /// Takes the headings of the markdown document at `path`, which the
    /// session has made.
    fn load_made(&mut self, path: Option<String>, headings: &[Heading]) {
        let entry = |heading: &Heading| Entry {
            level: heading.level,
            slug: heading.slug.clone(),
            text: heading.text.clone(),
            line: heading.pos.line,
            offset: heading.pos.offset,
        };
        self.take(path, headings.iter().map(entry).collect());
    }

    fn take(&mut self, path: Option<String>, entries: Vec<Entry>) {
        self.path = path;
        self.filter.clear();
        self.kept = None;
        self.entries = entries;
    }

    fn collapsed(&self) -> Option<&BTreeSet<String>> {
        self.collapsed.get(self.path.as_deref()?)
    }

    fn is_collapsed(&self, entry: &Entry) -> bool {
        self.collapsed()
            .is_some_and(|set| set.contains(&entry.slug))
    }

    /// Whether the heading at `index` has headings below it.
    fn has_children(&self, index: usize) -> bool {
        self.entries
            .get(index + 1)
            .is_some_and(|next| next.level > self.entries[index].level)
    }

    /// The indices of the entries the pane lists: with a filter the
    /// headings that match it, else all but those below a collapsed
    /// heading.
    fn visible(&self) -> Vec<usize> {
        if !self.filter.is_empty() {
            if let Some(kept) = &self.kept {
                return kept.clone();
            }
            let texts: Vec<&str> = self.entries.iter().map(|e| e.text.as_str()).collect();
            return pathlamp_nav::filter_indices(&texts, &self.filter);
        }
        let mut shown = Vec::new();
        let mut hidden_below: Option<u8> = None;
        for (index, entry) in self.entries.iter().enumerate() {
            if let Some(level) = hidden_below {
                if entry.level > level {
                    continue;
                }
                hidden_below = None;
            }
            shown.push(index);
            if self.is_collapsed(entry) && self.has_children(index) {
                hidden_below = Some(entry.level);
            }
        }
        shown
    }

    /// The entry the reading position at source line `line` is under:
    /// the nearest heading at or before it, or the collapsed ancestor
    /// that hides it. `None` before the first heading.
    fn selected(&self, place: Place) -> Option<usize> {
        let at = self.reached(place)?;
        self.visible().into_iter().rfind(|&index| index <= at)
    }

    /// The nearest entry at or before `place`: of those on its line the
    /// last that starts at or before its offset, else the first of
    /// them; with none on the line, the last on an earlier one.
    fn reached(&self, (line, offset): Place) -> Option<usize> {
        let first = self.entries.iter().position(|e| e.line == line);
        let Some(first) = first else {
            return self.entries.iter().rposition(|e| e.line < line);
        };
        let on_line = self.entries[first..].iter().take_while(|e| e.line == line);
        let before = on_line.filter(|e| e.offset <= offset).count();
        Some(first + before.saturating_sub(1))
    }

    /// The heading texts, in document order: what a fuzzy filter ranks.
    pub(crate) fn texts(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.text.clone()).collect()
    }

    /// Narrows the listed headings to those containing `text`, ignoring
    /// case, or with `kept` (the indices a fuzzy match kept, in document
    /// order) to those; the empty text lists them all again.
    pub(crate) fn set_filter(&mut self, text: &str, kept: Option<Vec<usize>>) {
        self.filter = text.to_owned();
        self.kept = kept;
    }

    /// The source line of the listed heading matching `text` after (or,
    /// for `Prev`, before) the one the reading position at source line
    /// `line` is under, wrapping around; the first (last) match when
    /// the position is above every listed heading.
    pub(crate) fn find(
        &self,
        place: Place,
        text: &str,
        direction: pathlamp_nav::Direction,
    ) -> Option<usize> {
        let visible = self.visible();
        let texts: Vec<&str> = visible
            .iter()
            .map(|&i| self.entries[i].text.as_str())
            .collect();
        let from = match (self.selected(place), direction) {
            (Some(s), _) => visible.iter().position(|&i| i == s)?,
            (None, pathlamp_nav::Direction::Next) => texts.len().checked_sub(1)?,
            (None, pathlamp_nav::Direction::Prev) => 0,
        };
        let hit = pathlamp_nav::find(&texts, from, text, direction)?;
        Some(self.entries[visible[hit]].line)
    }

    /// Where `count` entries on from the reading position at `place`
    /// is (back if negative): the entry's line, and its offset when
    /// another entry shares the line. As far as there are entries that
    /// way; the cursor's own line, without an offset, where there is
    /// none at all. Entries on the cursor's line are stepped by offset
    /// from the one [`Self::reached`] names; with none, by line.
    pub(crate) fn step(&self, place: Place, count: i64) -> Target {
        let line = place.0;
        let stay = (line, None);
        let steps = usize::try_from(count.unsigned_abs()).unwrap_or(usize::MAX);
        if steps == 0 || self.entries.is_empty() {
            return stay;
        }
        let at = self
            .reached(place)
            .filter(|&at| self.entries[at].line == line);
        let last = self.entries.len() - 1;
        let to = match at {
            Some(at) if count > 0 => at.saturating_add(steps).min(last),
            Some(at) => at.saturating_sub(steps),
            None if count > 0 => {
                let Some(first) = self.entries.iter().position(|e| e.line > line) else {
                    return stay;
                };
                first.saturating_add(steps - 1).min(last)
            }
            None => {
                let Some(before) = self.entries.iter().rposition(|e| e.line < line) else {
                    return stay;
                };
                before.saturating_sub(steps - 1)
            }
        };
        if at == Some(to) {
            return stay;
        }
        let entry = &self.entries[to];
        let shared = self.entries.iter().filter(|e| e.line == entry.line).count() > 1;
        (entry.line, shared.then_some(entry.offset))
    }

    /// The source line, from 1, of each `@@` line of a `diff` document's
    /// outline: its entries at the deepest level that start with `@@`
    /// (the file headings of a diff of several files are above them).
    fn hunk_lines(&self) -> Vec<usize> {
        let deepest = self.entries.iter().map(|e| e.level).max();
        self.entries
            .iter()
            .filter(|e| Some(e.level) == deepest && e.text.starts_with("@@"))
            .map(|e| e.line)
            .collect()
    }

    /// The source line `count` hunks on from the one at `line` (back if
    /// negative); `None` where there is no hunk that way at all.
    pub(crate) fn hunk_step(&self, line: usize, count: i64) -> Option<usize> {
        let to = crate::motion::stepped(&self.hunk_lines(), line, count);
        (to != line).then_some(to)
    }

    fn set_collapsed(&mut self, slug: &str, collapse: bool) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let set = self.collapsed.entry(path).or_default();
        if collapse {
            set.insert(slug.to_owned());
        } else {
            set.remove(slug);
        }
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Subscribes the client to `sym.upgraded`, once. The queue has no
/// bound: [`refresh`] empties it after every dispatch.
pub(crate) fn subscribe(session: &mut Session) {
    if view_of(session).toc.events.is_some() {
        return;
    }
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("sym.upgraded");
    view_of(session).toc.events = Some(events);
}

/// Reads the outline when the area shows another document or revision
/// than the one it was read for, and again when the symbols of the
/// document shown arrived since the last dispatch; those of any other
/// document are not wanted. Nothing is asked for a document that can have
/// no outline. It runs after [`crate::tokens::refresh`]:
/// asking for a source document's outline starts its highlighting job
/// when none runs, and a client that paints colour has started its own
/// by then.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    let view = view_of(session);
    let area = view.area();
    let shown = area.path.clone();
    let identity = area.id().map(str::to_owned).zip(area.edition());
    let another = view.toc.read != identity;
    view.toc.read = identity;
    let upgraded = view
        .toc
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .filter_map(|event| event.data["query"]["path"].as_str().map(str::to_owned))
        .any(|path| Some(path) == shown);
    if another || upgraded {
        // By path: the current document is another one while the
        // directory pane has the focus.
        let path = shown.as_deref();
        if let Some(made) = path.and_then(|path| session.headings_made(path)) {
            view_of(session).toc.load_made(shown, &made);
            return;
        }
        let outline = if path.is_none_or(|path| session.may_have_outline(path)) {
            let asked = session.dispatch("doc.outline", json!({ "path": shown }));
            asked.ok()
        } else {
            None
        };
        view_of(session).toc.load(shown, outline.as_ref());
    }
}

#[derive(Deserialize, JsonSchema)]
struct SlugParams {
    /// The heading, by its slug in `doc.outline`; default the heading
    /// the pane has selected.
    slug: Option<String>,
}

fn change(view: &mut ViewState, slug: Option<String>, collapse: bool) -> Result<Empty, Error> {
    let slug = match slug {
        Some(slug) => {
            if !view.toc.entries.iter().any(|e| e.slug == slug) {
                return Err(Error::not_found(
                    "toc.unknown_heading",
                    format!("the document has no heading with the slug `{slug}`"),
                )
                .with_data("slug", slug.into()));
            }
            slug
        }
        None => {
            let selected = view
                .toc
                .selected(view.area().outline_place().unwrap_or((1, 0)))
                .ok_or_else(|| {
                    Error::nothing_to_do("toc.no_heading", "no heading is selected in the outline")
                })?;
            view.toc.entries[selected].slug.clone()
        }
    };
    view.toc.set_collapsed(&slug, collapse);
    Ok(Empty {})
}

/// Registers `toc.collapse` and `toc.expand`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "toc.collapse",
            Layer::View,
            Stability::Unstable,
            "Collapses the heading `slug` in the table of contents, default \
             the heading selected in the pane: the headings below it are \
             not listed until it is expanded. The document is not changed, \
             and the state is kept for the document while it is closed and \
             opened again. Error 1001 (toc.unknown_heading) for a slug the \
             document has no heading for; error 1002 (toc.no_heading) with \
             no slug and no heading at or before the cursor.",
        ),
        |view: &mut ViewState, p: SlugParams| change(view, p.slug, true),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "toc.expand",
            Layer::View,
            Stability::Unstable,
            "Expands the heading `slug` in the table of contents, default \
             the heading selected in the pane, showing the headings below \
             it again. Errors as `toc.collapse`.",
        ),
        |view: &mut ViewState, p: SlugParams| change(view, p.slug, false),
    )
}

/// What the pane lists on `body` rows.
struct Listed {
    /// The indices of the entries listed, as [`Toc::visible`] gives them.
    visible: Vec<usize>,
    /// The entry the reading position is under.
    selected: Option<usize>,
    /// The place in `visible` of the entry on the first row: the list
    /// is scrolled to keep the selected entry in the middle.
    first: usize,
}

fn listed(view: &ViewState, body: usize) -> Listed {
    let toc = &view.toc;
    let visible = toc.visible();
    let selected = view
        .area()
        .outline_place()
        .and_then(|place| toc.selected(place));
    let at = selected.and_then(|s| visible.iter().position(|&i| i == s));
    let first = at
        .map_or(0, |at| at.saturating_sub(body / 2))
        .min(visible.len().saturating_sub(body));
    Listed {
        visible,
        selected,
        first,
    }
}

/// The source line, from 1, of the heading [`draw`] lists on row `row`
/// of the pane's body (0 is the row below the title) when the body has
/// `body` rows; `None` for a row that lists none.
pub(crate) fn line_at(view: &ViewState, row: usize, body: usize) -> Option<usize> {
    let listed = listed(view, body);
    let index = *listed.visible.get(listed.first.checked_add(row)?)?;
    Some(view.toc.entries.get(index)?.line)
}

/// Draws the entries into the body of a pane `width` columns wide (the
/// last is the divider) starting at column `x`, on the rows `1..rows`:
/// a marker column for the selection, the indent, a fold glyph for a
/// heading with children, and the text.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, x: u16, width: u16, rows: u16) {
    let room = usize::from(width.saturating_sub(1));
    let body = usize::from(rows.saturating_sub(1));
    if room == 0 || body == 0 {
        return;
    }
    let toc = &view.toc;
    let Listed {
        visible,
        selected,
        first,
    } = listed(view, body);
    let plain = view.theme.resolve("text");
    let list: Vec<Row> = visible
        .iter()
        .skip(first)
        .take(body)
        .map(|&index| {
            let entry = &toc.entries[index];
            let on = selected == Some(index);
            Row {
                marker: if on { '>' } else { ' ' },
                depth: usize::from(entry.level.saturating_sub(1)),
                fold: if !toc.has_children(index) {
                    Fold::None
                } else if toc.is_collapsed(entry) {
                    Fold::Closed
                } else {
                    Fold::Open
                },
                runs: vec![(
                    entry.text.clone(),
                    view.theme.resolve(&format!("heading.{}", entry.level)),
                )],
                on,
            }
        })
        .collect();
    let look = Look {
        glyphs: view.glyphs,
        folds: true,
        plain,
        overlay: view.theme.resolve("cursor.line"),
        ellipsis: true,
    };
    pane_rows::draw(buffer, x, width, rows, &list, &look);
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    fn outline_of(lines: &[usize]) -> Toc {
        let headings: Vec<Value> = lines
            .iter()
            .enumerate()
            .map(|(n, line)| {
                json!({
                    "level": 1,
                    "slug": format!("f{n}"),
                    "text": format!("f{n}"),
                    "location": {"pos": {"line": line, "offset": line * 40 + 3}},
                })
            })
            .collect();
        let mut toc = Toc::default();
        toc.load(
            Some("/a.rs".to_owned()),
            Some(&json!({"headings": headings, "complete": true})),
        );
        toc
    }

    proptest! {
        #[test]
        fn stepping_next_then_prev_returns_to_the_top_and_never_passes_the_last(
            lines in proptest::collection::btree_set(1_usize..500, 1..40),
            n in 0_usize..60,
        ) {
            let lines: Vec<usize> = lines.into_iter().collect();
            let toc = outline_of(&lines);
            let count = i64::try_from(n).unwrap();
            let down = toc.step((lines[0], 0), count);
            prop_assert_eq!(down, (lines[n.min(lines.len() - 1)], None));
            prop_assert_eq!(toc.step((down.0, 0), -count), (lines[0], None));
        }

        #[test]
        fn with_distinct_lines_following_by_offset_selects_what_following_by_line_does(
            lines in proptest::collection::btree_set(1_usize..500, 1..40),
            line in 1_usize..520,
            offset in 0_usize..30_000,
        ) {
            let lines: Vec<usize> = lines.into_iter().collect();
            let toc = outline_of(&lines);
            let by_line = lines.iter().rposition(|&l| l <= line);
            prop_assert_eq!(toc.selected((line, offset)), by_line);
        }
    }
}
