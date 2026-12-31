//! The finders: `prompt.open kind=files` and `kind=headings`, and what
//! the one of panes ([`super::panes`]) shares with them.
//!
//! The finder is the command prompt's machinery with a candidate list
//! beneath the line. Opening dispatches `search.files` with `refresh`
//! (a fresh walk, so a file made a moment ago is found) and an empty
//! pattern; every edit that changes the line asks again with the line
//! as the pattern, and the answer replaces the list, best first. The
//! list is as long as the rows it is drawn in ([`rows`]), so that is
//! the `limit`.
//!
//! While the walk runs the answer is the walk job's handle with the
//! files listed so far. The finder listens for the job's
//! `search.progressed` and `search.finished` events ([`refresh`], in
//! every turn of the loop) and asks again with the current line, so the
//! list grows without a key being pressed, and the message says
//! `walking: N files`. A list of many paths is scored by a job of its
//! own: the answer is then that job's handle with no matches, and the
//! finder keeps the list it has until the job's `search.finished` brings
//! the new one.
//!
//! The selection is a row of the list ([`select`]); `prompt.accept`
//! goes to the selected file with `nav.goto`, a jump with a history
//! entry.
//!
//! The heading finder asks `search.headings` instead, with the line as
//! the pattern, and lists the headings of the current document: all of
//! them in document order for the empty line, with the one the reading
//! position is under selected, else the best match first. It starts no
//! job; a `source` document whose definitions are still being extracted
//! answers `complete: false`, and the finder asks again on the
//! `sym.upgraded` that follows. It asks again too when a large file, which
//! has no headings while it is read, has been parsed. Where the list was
//! empty the heading that the reading position is under is selected then.
//! `prompt.accept` goes to the line of the
//! selected heading with `nav.goto`, in the current document.

use std::path::Path;
use std::sync::mpsc::Receiver;

use pathlamp_core::command::{Context, Error, Event as Published, RegisterError, Registry};
use pathlamp_core::{Session, check_untyped};
use pathlamp_platform::paths;
use serde_json::{Value, json};

use super::{Direction, Empty, PromptKind, PromptState, begin, close, mirror, refused};
use crate::view::ViewState;

/// A listed file, heading or pane: its path relative to the walked root,
/// the text of the heading or the row of the pane, and the indices of the characters of it that
/// matched the line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) text: String,
    pub(crate) positions: Vec<usize>,
    /// For a heading: its source line, from 1.
    line: usize,
}

/// What the open finder holds.
#[derive(Default)]
pub(crate) struct Finder {
    /// The list, best first.
    pub(crate) list: Vec<Candidate>,
    /// The directory the paths of the list are relative to; for the
    /// headings, the path of the document.
    root: String,
    /// The row selected.
    pub(crate) selected: usize,
    /// How many files the walk has listed so far.
    files: u64,
    /// Whether the walk is done.
    complete: bool,
    /// The files and `complete` of the last time the walk was told on
    /// the status line, so that it is told again only when they change
    /// and does not overwrite any other message in between.
    told: Option<(u64, bool)>,
    /// The job of the walk, while it runs.
    walk: Option<String>,
    /// The job scoring the list for the last question, when it is one.
    scoring: Option<String>,
    /// What the finder of panes holds, while it is open.
    pub(super) panes: Option<super::panes::Picker>,
}

/// The `search.*` events, taken from the start so that no walk is
/// missed.
pub(crate) struct Events(Receiver<Published>);

/// What a heading finder waits for: the `sym.upgraded` events, for the
/// definitions of a source document, and the `doc.reloaded` events, for a
/// large file that has been parsed.
pub(crate) struct Upgrades {
    symbols: Receiver<Published>,
    documents: Receiver<Published>,
}

/// Registers the slots that listen for the walk's events and for the
/// headings that come later.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let events = registry.bus().subscribe_in_process("search.*");
    registry.insert_state(Events(events))?;
    let symbols = registry.bus().subscribe_in_process("sym.upgraded");
    let documents = registry.bus().subscribe_in_process("doc.reloaded");
    registry.insert_state(Upgrades { symbols, documents })
}

/// How many rows the list has on a screen of `height` rows: a third of
/// it, at least 1 and at most 10.
pub(crate) fn rows(height: u16) -> usize {
    usize::from(height / 3).clamp(1, 10)
}

/// The answer of `search.files`, as the finder takes it.
struct Answer {
    list: Vec<Candidate>,
    root: String,
    files: u64,
    complete: bool,
    job: Option<String>,
}

fn answer(found: &Value) -> Answer {
    let list = found["matches"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| Candidate {
            text: m["path"].as_str().unwrap_or_default().to_owned(),
            positions: m["positions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| usize::try_from(p.as_u64()?).ok())
                .collect(),
            line: 0,
        })
        .collect();
    Answer {
        list,
        root: found["root"].as_str().unwrap_or_default().to_owned(),
        files: found["files"].as_u64().unwrap_or(0),
        complete: found["complete"].as_bool().unwrap_or(true),
        job: found["job"].as_str().map(str::to_owned),
    }
}

/// The answer of `search.headings`: the list, in the order asked for,
/// and the path of the document.
fn headings_answer(found: &Value) -> (Vec<Candidate>, String) {
    let headings = found["headings"].as_array().into_iter().flatten();
    let list: Vec<Candidate> = headings
        .map(|h| Candidate {
            text: h["text"].as_str().unwrap_or_default().to_owned(),
            positions: h["positions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| usize::try_from(p.as_u64()?).ok())
                .collect(),
            line: h["location"]["pos"]["line"]
                .as_u64()
                .and_then(|line| usize::try_from(line).ok())
                .unwrap_or(1),
        })
        .collect();
    let path = found["headings"][0]["location"]["path"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    (list, path)
}

impl Finder {
    /// Takes the answer of `search.headings`. With `under`, the source
    /// line the reading position is on, the heading it is under is
    /// selected; else `first` selects the first row, and a selection
    /// kept stays on its row.
    fn take_headings(&mut self, found: &Value, first: bool, under: Option<usize>) {
        let (list, path) = headings_answer(found);
        if !list.is_empty() {
            self.root = path;
        }
        self.complete = true;
        self.list = list;
        if let Some(line) = under {
            self.selected = self
                .list
                .iter()
                .rposition(|heading| heading.line <= line)
                .unwrap_or(0);
        } else if first {
            self.selected = 0;
        }
        self.selected = self.selected.min(self.list.len().saturating_sub(1));
    }

    /// Takes the answer to a question. `fresh` is the answer to the
    /// question that started the walk, whose job is the walk's; `first`
    /// selects the first row again.
    fn take(&mut self, found: &Answer, fresh: bool, first: bool) {
        self.root.clone_from(&found.root);
        self.files = found.files;
        self.complete = found.complete;
        if fresh {
            self.walk = found.job.clone().filter(|_| !found.complete);
            self.scoring = None;
            self.told = None;
        }
        if first {
            self.selected = 0;
        }
        if found.job.is_some() && found.job != self.walk {
            // Scored by a job: the list stays until the job is done.
            self.scoring.clone_from(&found.job);
            return;
        }
        self.scoring = None;
        self.list.clone_from(&found.list);
        self.selected = self.selected.min(self.list.len().saturating_sub(1));
    }

    /// What to tell the status line about the walk: `None` when it
    /// has been told already, else the message of a walk that is not
    /// done, or none to take the words back.
    fn news(&mut self) -> Option<Option<String>> {
        let now = (self.files, self.complete);
        if self.told == Some(now) {
            return None;
        }
        self.told = Some(now);
        Some((!self.complete).then(|| format!("walking: {} files", self.files)))
    }
}

/// What the finder asks `search.files`: the line, as many matches as
/// the list has rows.
fn question(pattern: &str, height: Option<u16>, refresh: bool) -> Value {
    let limit = rows(height.unwrap_or(12));
    let mut params = json!({ "pattern": pattern, "limit": limit });
    if refresh {
        params["refresh"] = json!(true);
    }
    params
}

fn height(ctx: &mut Context<'_, PromptState>) -> Option<u16> {
    ctx.other_state::<ViewState>()
        .and_then(|view| view.size())
        .map(|size| size.height)
}

/// The source line the reading position is on, while the line of a
/// heading finder is empty: the heading it is under is the one to
/// select.
fn reading(ctx: &mut Context<'_, PromptState>) -> Option<usize> {
    if !ctx.state_mut().text().is_empty() {
        return None;
    }
    reading_line(ctx)
}

/// The source line the reading position is on.
fn reading_line(ctx: &mut Context<'_, PromptState>) -> Option<usize> {
    ctx.other_state::<ViewState>()
        .and_then(|view| view.active().position())
        .map(|position| position.line)
}

/// Opens a finder of `kind`: the line starts empty, and the walk of a
/// file finder starts afresh. The caller has recorded the origin.
pub(super) fn open(ctx: &mut Context<'_, PromptState>, kind: PromptKind) -> Result<(), Error> {
    // The question comes first: a refused one changes nothing.
    if kind == PromptKind::Headings {
        let under = reading_line(ctx);
        let found = ctx.dispatch("search.headings", json!({ "pattern": "" }))?;
        let prompt = begin(ctx, kind);
        prompt.applied_text.clear();
        prompt.finder.take_headings(&found, true, under);
        mirror(ctx);
        return Ok(());
    }
    let rows = height(ctx);
    let found = ctx.dispatch("search.files", question("", rows, true))?;
    let prompt = begin(ctx, kind);
    prompt.applied_text.clear();
    prompt.finder.take(&answer(&found), true, true);
    announce(ctx);
    mirror(ctx);
    Ok(())
}

/// Hands the changed line to `search.files`; the first row is selected
/// again. A refused question keeps the list.
pub(super) fn sync(ctx: &mut Context<'_, PromptState>) {
    let prompt = ctx.state_mut();
    if !prompt.open || prompt.text() == prompt.applied_text {
        return;
    }
    prompt.applied_text = prompt.text().to_owned();
    if prompt.kind == PromptKind::Panes {
        super::panes::sync(ctx);
        return;
    }
    if prompt.kind == PromptKind::Headings {
        let under = reading(ctx);
        let pattern = ctx.state_mut().text().to_owned();
        match ctx.dispatch("search.headings", json!({ "pattern": pattern })) {
            Ok(found) => ctx.state_mut().finder.take_headings(&found, true, under),
            Err(error) => {
                refused(ctx, error);
            }
        }
        return;
    }
    let rows = height(ctx);
    let params = question(ctx.state_mut().text(), rows, false);
    match ctx.dispatch("search.files", params) {
        Ok(found) => ctx.state_mut().finder.take(&answer(&found), false, true),
        Err(error) => {
            refused(ctx, error);
        }
    }
    announce(ctx);
}

/// Says `walking: N files` while the walk runs, and takes the words
/// back when it is done.
fn announce(ctx: &mut Context<'_, PromptState>) {
    let Some(told) = ctx.state_mut().finder.news() else {
        return;
    };
    if let Some(view) = ctx.other_state::<ViewState>() {
        tell(view, told);
    }
}

pub(super) fn tell(view: &mut ViewState, told: Option<String>) {
    match told {
        Some(told) => view.set_message(Some(told)),
        None if view
            .message
            .as_deref()
            .is_some_and(|m| m.starts_with("walking: ")) =>
        {
            view.set_message(None);
        }
        None => {}
    }
}

/// `prompt.edit action=select`: moves the selection one row, staying at
/// the ends; an error without a list.
pub(super) fn select(
    ctx: &mut Context<'_, PromptState>,
    direction: Option<Direction>,
) -> Result<(), Error> {
    let prompt = ctx.state_mut();
    if !prompt.open || !prompt.kind.is_finder() {
        return Err(Error::nothing_to_do(
            "prompt.no_list",
            "this prompt has no list to select from",
        ));
    }
    let finder = &mut prompt.finder;
    let last = finder.list.len().saturating_sub(1);
    if let Some(picker) = finder.panes.as_mut().filter(|picker| !picker.selects()) {
        // The first move selects the row at the end it comes from.
        if !finder.list.is_empty() {
            picker.choose();
            finder.selected = if direction.is_some_and(|d| !d.is_forward()) {
                last
            } else {
                0
            };
        }
        return Ok(());
    }
    finder.selected = if direction.is_some_and(|d| !d.is_forward()) {
        finder.selected.saturating_sub(1)
    } else {
        (finder.selected + 1).min(last)
    };
    Ok(())
}

/// `prompt.accept`: goes to the selected file, or to the line of the
/// selected heading. With an empty list the prompt stays open and says
/// so.
pub(super) fn accept(ctx: &mut Context<'_, PromptState>) -> Result<Empty, Error> {
    let prompt = ctx.state_mut();
    let finder = &prompt.finder;
    let headings = prompt.kind == PromptKind::Headings;
    let Some(chosen) = finder.list.get(finder.selected) else {
        let none = if headings {
            "no heading matches"
        } else {
            "no file matches"
        };
        return Err(refused(ctx, Error::nothing_to_do("prompt.no_match", none)));
    };
    let target = if headings {
        json!({ "path": finder.root, "line": chosen.line })
    } else {
        let path = paths::join(Path::new(&finder.root), &chosen.text);
        json!({ "path": path })
    };
    let line = prompt.text().to_owned();
    let path = target["path"].as_str().unwrap_or_default();
    let gone =
        check_untyped(ctx.registry_mut(), path).and_then(|()| ctx.dispatch("nav.goto", target));
    if let Err(error) = gone {
        return Err(refused(ctx, error));
    }
    let prompt = ctx.state_mut();
    prompt.accept(&line);
    prompt.origin = None;
    close(ctx);
    Ok(Empty {})
}

/// Takes the events of the walk that arrived since the last turn, and
/// asks again when the finder that is open has something new to show.
pub(crate) fn refresh(session: &mut Session) {
    let Some(events) = session.state_mut::<Events>() else {
        return;
    };
    let events: Vec<Published> = events.0.try_iter().collect();
    let upgraded = are_upgraded(session);
    let Some(prompt) = session.state_mut::<PromptState>() else {
        return;
    };
    if prompt.open && prompt.kind == PromptKind::Headings {
        if upgraded {
            ask_headings_again(session);
        }
        return;
    }
    if !prompt.open || prompt.kind != PromptKind::Files {
        return;
    }
    let mut ask = false;
    for event in &events {
        let job = event.data["job"].as_str();
        match event.name.as_str() {
            "search.progressed" | "search.finished"
                if job.is_some() && job == prompt.finder.walk.as_deref() =>
            {
                ask = true;
            }
            "search.finished"
                if job.is_some()
                    && job == prompt.finder.scoring.as_deref()
                    && event.data["state"] == "done"
                    && !event.data["result"].is_null() =>
            {
                let found = answer(&event.data["result"]);
                let finder = &mut prompt.finder;
                finder.scoring = None;
                finder.list = found.list;
                finder.selected = finder.selected.min(finder.list.len().saturating_sub(1));
            }
            _ => {}
        }
    }
    if ask {
        let height = session
            .state_mut::<ViewState>()
            .and_then(|view| view.size())
            .map(|size| size.height);
        let params = question(
            session
                .state_mut::<PromptState>()
                .expect("checked above")
                .text(),
            height,
            false,
        );
        if let Ok(found) = session.dispatch("search.files", params) {
            let finder = &mut session
                .state_mut::<PromptState>()
                .expect("checked above")
                .finder;
            finder.take(&answer(&found), false, false);
        }
    }
    let prompt = session.state_mut::<PromptState>().expect("checked above");
    let told = prompt.finder.news();
    let line = prompt.line_view();
    if let Some(view) = session.state_mut::<ViewState>() {
        if let Some(told) = told {
            tell(view, told);
        }
        view.prompt = line;
    }
}

/// Whether a document has headings since the last turn that it had not: its
/// symbols arrived, or its file has been parsed.
fn are_upgraded(session: &mut Session) -> bool {
    let Some(upgrades) = session.state_mut::<Upgrades>() else {
        return false;
    };
    let symbols = upgrades.symbols.try_iter().count() > 0;
    let reloaded: Vec<Published> = upgrades.documents.try_iter().collect();
    let is_parsed = |event: &Published| {
        let path = event.data["path"].as_str();
        let revision = event.data["revision"].as_u64();
        path.zip(revision).is_some_and(|(path, revision)| {
            pathlamp_core::was_exchanged(session.registry(), path, revision)
        })
    };
    symbols || reloaded.iter().any(is_parsed)
}

/// Asks `search.headings` again with the line as it is, the selection
/// staying on its row, or in a list that was empty, with nothing typed, on
/// the heading that the reading position is under: the definitions of a
/// source document arrived, or a large file has been parsed.
fn ask_headings_again(session: &mut Session) {
    let prompt = session
        .state_mut::<PromptState>()
        .expect("checked by the caller");
    let pattern = prompt.text().to_owned();
    let first = pattern.is_empty() && prompt.finder.list.is_empty();
    let under = session
        .state_mut::<ViewState>()
        .filter(|_| first)
        .and_then(|view| view.active().position())
        .map(|position| position.line);
    if let Ok(found) = session.dispatch("search.headings", json!({ "pattern": pattern })) {
        let prompt = session
            .state_mut::<PromptState>()
            .expect("checked by the caller");
        prompt.finder.take_headings(&found, false, under);
        let line = prompt.line_view();
        if let Some(view) = session.state_mut::<ViewState>() {
            view.prompt = line;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walking(files: u64, complete: bool) -> Finder {
        Finder {
            files,
            complete,
            ..Finder::default()
        }
    }

    #[test]
    fn a_walk_is_told_once_per_change_and_taken_back_when_done() {
        let mut finder = walking(7, false);
        assert_eq!(finder.news(), Some(Some("walking: 7 files".to_owned())));
        assert_eq!(finder.news(), None, "told already");
        finder.files = 9;
        assert_eq!(finder.news(), Some(Some("walking: 9 files".to_owned())));
        finder.complete = true;
        assert_eq!(finder.news(), Some(None), "the words are taken back");
        assert_eq!(finder.news(), None);
    }

    #[test]
    fn the_walks_words_are_set_and_taken_back_but_no_other_message() {
        let mut view = ViewState::default();
        tell(&mut view, Some("walking: 3 files".to_owned()));
        assert_eq!(view.message.as_deref(), Some("walking: 3 files"));
        tell(&mut view, None);
        assert_eq!(view.message, None);
        view.set_message(Some("no file matches".to_owned()));
        tell(&mut view, None);
        assert_eq!(view.message.as_deref(), Some("no file matches"));
    }

    #[test]
    fn rows_are_a_third_of_the_height_between_one_and_ten() {
        assert_eq!(rows(0), 1);
        assert_eq!(rows(5), 1);
        assert_eq!(rows(12), 4);
        assert_eq!(rows(30), 10);
        assert_eq!(rows(60), 10);
    }
}
