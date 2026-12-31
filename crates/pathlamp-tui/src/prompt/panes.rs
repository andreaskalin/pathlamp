//! The finder of panes: `prompt.open kind=panes`, a send whose pane is
//! picked from a list over the document.
//!
//! Opening makes the text of the send ([`PaneSend::prepare`]) and starts
//! the job that lists the panes; the prompt is there at once and the rows
//! come in under what is typed. Each word typed has to match in one field
//! of a pane, as `text.fuzzy` matches: all that the row shows, its id,
//! `(paired)`, its command, its directory and its title. Any program in a
//! pane can set the title, so a row stands after every row with fewer
//! words that only its title has. Then come the rows with a word in their
//! command, then those with one in the id, `(paired)` or the directory.
//!
//! `prompt.accept` starts the job that sends to the pane of the row
//! ([`PaneSend::send_to`]), and the prompt stays until it has ended
//! ([`refresh`]): then it closes, or, when the pane was gone or ran
//! something else than its row showed, the list is read again. What came
//! of a job is told on the status line by [`crate::user_output`], as of
//! any user command's.
//!
//! Only a row that the reader has seen selected is taken, so that an
//! Enter held down or pressed twice takes no other: rows that a job
//! brought have to be drawn first ([`drawn`]), and after a refused pick no
//! row is selected until the reader moves or changes the line. Nor does that
//! Enter act on the document once the prompt has closed
//! ([`crate::repeats`]).
//!
//! The text is here only, and goes when the prompt closes, for whatever
//! reason ([`give_up`]). A job under way is taken back then, unless the
//! text is on its way; an answer is taken from the job last started only.

use std::sync::mpsc::Receiver;

use pathlamp_core::command::{Context, Error, Event as Published, RegisterError, Registry};
use pathlamp_core::{PaneJob, PaneRow, PaneSend, Session, listed_panes};
use pathlamp_layout::Glyphs;
use serde_json::{Value, json};

use super::finder::Candidate;
use super::{Accepted, PromptKind, PromptState, begin, leave, mirror, refused};
use crate::repeats::{Repeats, drop_held};
use crate::status::{clean, ellipsis, text_width, truncate_left, truncate_right};
use crate::view::{ViewState, view_state};

/// The most columns of a command and of a directory in a row, so that a
/// long one does not push the rest out of sight: with both as long, the
/// directory still ends on a screen of 80 columns.
const COMMAND_LIMIT: usize = 24;
const DIRECTORY_LIMIT: usize = 32;

/// What the heading names the columns, in their order; the first is of the
/// id and the mark of the paired pane.
const HEADINGS: [&str; 4] = ["pane", "command", "directory", "title"];

/// What parts two columns.
const GAP: usize = 2;

/// What `prompt.accept` says while the list is read.
const NOT_YET: &str = "no pane to pick yet";

/// What it says when no row is selected and there is no other message.
const CHOOSE: &str = "choose a pane: move to it, or type";

/// What the open finder of panes holds.
pub(crate) struct Picker {
    send: PaneSend,
    panes: Vec<PaneRow>,
    /// The pane of each row of the finder's list.
    rows: Vec<usize>,
    step: Step,
    /// Whether the rows of the last list were on the screen.
    drawn: bool,
    /// Whether a pick was refused and nothing was chosen since: no row is
    /// selected.
    refused: bool,
    /// What stands over the columns of the rows.
    heading: String,
}

enum Step {
    Listing(PaneJob),
    Choosing,
    Sending(PaneJob),
}

/// What is shown where the rows would be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Note {
    Listing,
    NoOther,
}

impl Note {
    pub(crate) fn text(self, glyphs: Glyphs) -> String {
        match self {
            Note::Listing => format!("listing panes{}", ellipsis(glyphs)),
            Note::NoOther => "no other pane in this session".to_owned(),
        }
    }
}

impl Picker {
    pub(crate) fn note(&self) -> Option<Note> {
        match self.step {
            Step::Listing(_) => Some(Note::Listing),
            _ if self.panes.is_empty() => Some(Note::NoOther),
            _ => None,
        }
    }

    /// What stands over the columns of the list's rows.
    pub(crate) fn heading(&self) -> &str {
        &self.heading
    }

    /// Whether a row is selected.
    pub(crate) fn selects(&self) -> bool {
        !self.refused
    }

    /// Selects a row again, for a reader who moves in the list.
    pub(crate) fn choose(&mut self) {
        self.refused = false;
    }
}

/// The `user.finished` events, taken from the start so that no job is
/// missed.
pub(super) struct Finished(Receiver<Published>);

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let events = registry.bus().subscribe_in_process("user.finished");
    registry.insert_state(Finished(events))
}

/// The fields of a pane, all of them shown and matched, in the order they
/// are shown.
const FIELDS: usize = 5;

/// The fields of `pane` as the list draws them, whole.
fn fields(pane: &PaneRow) -> [String; FIELDS] {
    let paired = if pane.paired { "(paired)" } else { "" };
    [
        &pane.id,
        paired,
        &pane.command,
        &pane.directory,
        &pane.title,
    ]
    .map(clean)
}

/// How much a match of the field at `field` of [`fields`] says for its
/// pane, the lowest the most: the command is what runs there, and the
/// title whatever a program there has set.
fn rank(field: usize) -> u8 {
    match field {
        2 => 0,
        4 => TITLE,
        _ => 1,
    }
}

/// The [`rank`] of the title.
const TITLE: u8 = 2;

/// A pane that matched: its index, the best [`rank`] of the fields that
/// each word matched, and the characters that matched of each of its
/// [`fields`].
#[derive(Debug, Default, PartialEq, Eq)]
struct Hit {
    pane: usize,
    ranks: Vec<u8>,
    score: i64,
    positions: [Vec<usize>; FIELDS],
}

impl Hit {
    /// Where the pane stands, the least first: the words that only its
    /// title has, the best rank of any word, the ranks word by word, and
    /// then the score.
    fn order(&self) -> (usize, Option<&u8>, &[u8], std::cmp::Reverse<i64>) {
        let titled = self.ranks.iter().filter(|&&rank| rank == TITLE).count();
        (
            titled,
            self.ranks.iter().min(),
            &self.ranks,
            std::cmp::Reverse(self.score),
        )
    }
}

/// The `panes` that every word of `line` matches in one field, in the
/// [order](Hit::order) of what matched, ties in the order of `panes`.
/// `dispatch` runs a command.
fn hits(
    panes: &[PaneRow],
    line: &str,
    mut dispatch: impl FnMut(&str, Value) -> Result<Value, Error>,
) -> Result<Vec<Hit>, Error> {
    let candidates: Vec<String> = panes.iter().flat_map(fields).collect();
    let mut hits: Vec<Hit> = (0..panes.len())
        .map(|pane| Hit {
            pane,
            ..Hit::default()
        })
        .collect();
    for word in line.split_whitespace() {
        let found = dispatch(
            "text.fuzzy",
            json!({ "pattern": word, "candidates": candidates }),
        )?;
        let found = found["matches"].as_array().cloned().unwrap_or_default();
        // Best first: the first of a rank's fields is its best.
        let mut best: Vec<Option<(usize, &Value)>> = vec![None; panes.len()];
        for m in &found {
            let at = m["index"].as_u64().and_then(|at| usize::try_from(at).ok());
            if let Some((at, slot)) = at.and_then(|at| Some((at, best.get_mut(at / FIELDS)?))) {
                let field = at % FIELDS;
                if slot.is_none_or(|(kept, _)| rank(field) < rank(kept)) {
                    *slot = Some((field, m));
                }
            }
        }
        hits.retain_mut(|hit| {
            let Some((field, m)) = best[hit.pane] else {
                return false;
            };
            hit.ranks.push(rank(field));
            hit.score += m["score"].as_i64().unwrap_or(0);
            let positions = m["positions"].as_array().into_iter().flatten();
            hit.positions[field]
                .extend(positions.filter_map(|p| usize::try_from(p.as_u64()?).ok()));
            true
        });
    }
    hits.sort_by(|a, b| a.order().cmp(&b.order()));
    Ok(hits)
}

/// The command and the directory of `fields` as a row shows them, a long
/// command cut at its end and a long directory at its beginning.
fn cut(fields: &[String; FIELDS], glyphs: Glyphs) -> [String; 2] {
    let dots = ellipsis(glyphs);
    [
        truncate_right(&fields[2], COMMAND_LIMIT, dots),
        truncate_left(&fields[3], DIRECTORY_LIMIT, dots),
    ]
}

/// What the column of the id takes: the id, and `(paired)` after it.
fn id_cells(fields: &[String; FIELDS]) -> usize {
    let mark = &fields[1];
    cells(&fields[0]) + if mark.is_empty() { 0 } else { 1 + cells(mark) }
}

/// The columns `text` takes in the list, which draws one character after
/// the other.
fn cells(text: &str) -> usize {
    text.chars()
        .map(|c| text_width(c.encode_utf8(&mut [0; 4])))
        .sum()
}

/// How wide the columns before the title are.
#[derive(Clone, Copy)]
struct Widths([usize; 3]);

impl Widths {
    /// Those that the heading and every one of `panes` fit in, so that the
    /// columns stay where they are while the list is narrowed.
    fn of(panes: &[PaneRow], glyphs: Glyphs) -> Widths {
        let mut widths = [0, 1, 2].map(|column| cells(HEADINGS[column]));
        for pane in panes {
            let fields = fields(pane);
            let [command, directory] = cut(&fields, glyphs);
            let taken = [id_cells(&fields), cells(&command), cells(&directory)];
            for (width, taken) in widths.iter_mut().zip(taken) {
                *width = (*width).max(taken);
            }
        }
        Widths(widths)
    }

    /// The blanks after a field of `column` that takes `taken` columns.
    fn after(self, column: usize, taken: usize) -> String {
        " ".repeat(self.0[column].saturating_sub(taken) + GAP)
    }

    fn heading(self) -> String {
        let mut heading = String::new();
        for (column, name) in HEADINGS[..3].iter().enumerate() {
            heading.push_str(name);
            heading.push_str(&self.after(column, cells(name)));
        }
        heading.push_str(HEADINGS[3]);
        heading
    }
}

/// The row of `pane` in columns as wide as `widths`: the id, `(paired)`,
/// the command, the directory and the title.
fn row(
    pane: &PaneRow,
    positions: &[Vec<usize>; FIELDS],
    widths: Widths,
    glyphs: Glyphs,
) -> Candidate {
    let dots = ellipsis(glyphs);
    let mut row = Candidate::default();
    let mut add = |whole: &str, cut: &str, from_start: bool, positions: &[usize]| {
        let before = row.text.chars().count();
        row.text.push_str(cut);
        let (whole_len, cut_len) = (whole.chars().count(), cut.chars().count());
        let dots = if whole == cut {
            0
        } else {
            dots.chars().count()
        };
        let kept = cut_len - dots;
        row.positions.extend(positions.iter().filter_map(|&at| {
            if from_start {
                let gone = whole_len - kept;
                (at >= gone).then(|| before + dots + at - gone)
            } else {
                (at < kept).then_some(before + at)
            }
        }));
    };
    let fields = fields(pane);
    let [command, directory] = cut(&fields, glyphs);
    let [id, mark, whole_command, whole_directory, title] = &fields;
    add(id, id, false, &positions[0]);
    if !mark.is_empty() {
        add(" ", " ", false, &[]);
        add(mark, mark, false, &positions[1]);
    }
    let gap = widths.after(0, id_cells(&fields));
    add(&gap, &gap, false, &[]);
    add(whole_command, &command, false, &positions[2]);
    let gap = widths.after(1, cells(&command));
    add(&gap, &gap, false, &[]);
    add(whole_directory, &directory, true, &positions[3]);
    let gap = widths.after(2, cells(&directory));
    add(&gap, &gap, false, &[]);
    add(title, title, false, &positions[4]);
    // Blanks at the end would have a row cut that shows all it has.
    row.text.truncate(row.text.trim_end().len());
    row
}

/// Opens the finder with the selection put in `template`, or for the send
/// whose pane was refused ([`super::pick_again`]); a refusal opens nothing.
/// The caller has recorded the origin.
pub(super) fn open(
    ctx: &mut Context<'_, PromptState>,
    template: Option<&str>,
) -> Result<(), Error> {
    let refused = ctx.state_mut().refused.take();
    let again = refused.is_some();
    let send = refused.map_or_else(|| PaneSend::prepare(ctx, template), Ok)?;
    let job = send.list(ctx.registry_mut())?;
    let prompt = begin(ctx, PromptKind::Panes);
    prompt.applied_text.clear();
    prompt.finder.panes = Some(Picker {
        send,
        panes: Vec::new(),
        rows: Vec::new(),
        step: Step::Listing(job),
        drawn: false,
        refused: again,
        heading: String::new(),
    });
    mirror(ctx);
    Ok(())
}

/// Narrows the list to what the line, which has changed, matches; the
/// first row is selected.
pub(super) fn sync(ctx: &mut Context<'_, PromptState>) {
    let glyphs = glyphs(ctx.other_state::<ViewState>());
    let prompt = ctx.state_mut();
    let panes = match &prompt.finder.panes {
        Some(picker) => picker.panes.clone(),
        None => return,
    };
    let line = prompt.text().to_owned();
    match hits(&panes, &line, |method, params| ctx.dispatch(method, params)) {
        Ok(hits) => {
            let prompt = ctx.state_mut();
            fill(prompt, &hits, glyphs);
            if let Some(picker) = &mut prompt.finder.panes {
                picker.choose();
            }
        }
        Err(error) => {
            refused(ctx, error);
        }
    }
}

fn glyphs(view: Option<&mut ViewState>) -> Glyphs {
    view.map_or(Glyphs::Unicode, |view| view.glyphs)
}

/// Lists the panes of `hits`, from the first row on.
fn fill(prompt: &mut PromptState, hits: &[Hit], glyphs: Glyphs) {
    let finder = &mut prompt.finder;
    let Some(picker) = &mut finder.panes else {
        return;
    };
    picker.rows = hits.iter().map(|hit| hit.pane).collect();
    let widths = Widths::of(&picker.panes, glyphs);
    picker.heading = widths.heading();
    finder.list = hits
        .iter()
        .map(|hit| row(&picker.panes[hit.pane], &hit.positions, widths, glyphs))
        .collect();
    finder.selected = 0;
}

/// `prompt.accept`: starts the send to the pane selected and answers its
/// job; while that is under way, its job again. Without a row to take the
/// prompt says so and stays open.
pub(super) fn accept(ctx: &mut Context<'_, PromptState>) -> Result<Accepted, Error> {
    if let Some(repeats) = ctx.other_state::<Repeats>() {
        repeats.claim();
    }
    let prompt = ctx.state_mut();
    let selected = prompt.finder.selected;
    let picker =
        prompt.finder.panes.as_ref().ok_or_else(|| {
            Error::internal("prompt.no_panes", "the finder of panes holds no send")
        })?;
    let none = match &picker.step {
        Step::Sending(job) => {
            return Ok(Accepted {
                job: Some(job.id().to_owned()),
            });
        }
        _ if picker.refused => return Err(choose(ctx)),
        Step::Listing(_) => NOT_YET,
        Step::Choosing if picker.panes.is_empty() => "there is no pane to pick",
        Step::Choosing => "no pane matches",
    };
    let Some(&pane) = picker.rows.get(selected) else {
        return Err(refused(ctx, Error::nothing_to_do("prompt.no_match", none)));
    };
    if !picker.drawn {
        return Err(choose(ctx));
    }
    let row = picker.panes[pane].clone();
    let send = picker.send.clone();
    let job = match send.send_to(ctx.registry_mut(), &row) {
        Ok(job) => job,
        Err(error) => return Err(refused(ctx, error)),
    };
    let id = job.id().to_owned();
    let prompt = ctx.state_mut();
    let line = prompt.text().to_owned();
    prompt.accept(&line);
    if let Some(picker) = &mut prompt.finder.panes {
        picker.step = Step::Sending(job);
    }
    Ok(Accepted { job: Some(id) })
}

/// The error for a list with no row the reader has chosen. Its message is
/// the one shown, the reason of a refusal, so that it stays there.
fn choose(ctx: &mut Context<'_, PromptState>) -> Error {
    let shown = ctx
        .other_state::<ViewState>()
        .and_then(|view| view.message.clone());
    let message = shown.unwrap_or_else(|| CHOOSE.to_owned());
    refused(ctx, Error::nothing_to_do("prompt.no_match", message))
}

/// The open finder's rows were on the screen: from now on the one selected
/// can be taken.
pub(super) fn drawn(prompt: &mut PromptState) {
    if let Some(picker) = &mut prompt.finder.panes {
        picker.drawn = true;
    }
}

/// Drops the send of the finder of panes, when it is open. Returns the job
/// that was under way and is taken back, for the caller to cancel: what
/// it comes to is not to be told any more.
pub(super) fn give_up(prompt: &mut PromptState) -> Option<String> {
    match prompt.finder.panes.take()?.step {
        Step::Listing(job) | Step::Sending(job) if job.withdraw() => Some(job.id().to_owned()),
        _ => None,
    }
}

/// Goes on with the finder that is open when its job has finished.
pub(super) fn refresh(session: &mut Session) {
    let Some(finished) = session.state_mut::<Finished>() else {
        return;
    };
    let events: Vec<Published> = finished.0.try_iter().collect();
    for event in events {
        job_finished(session, &event.data);
    }
}

fn picker(session: &mut Session) -> Option<&mut Picker> {
    session.state_mut::<PromptState>()?.finder.panes.as_mut()
}

/// Takes what a job came to, `status`, when it is the open finder's.
fn job_finished(session: &mut Session, status: &Value) {
    let Some(picker) = picker(session) else {
        return;
    };
    match &picker.step {
        Step::Listing(job) if status["job"] == job.id() => {
            let listed = (status["state"] == "done")
                .then(|| listed_panes(&status["result"]))
                .flatten();
            match listed {
                Some(panes) => {
                    picker.panes = panes;
                    picker.drawn = false;
                    picker.step = Step::Choosing;
                    show(session);
                }
                None => end(session),
            }
        }
        Step::Sending(job) if status["job"] == job.id() => {
            let kind = status["error"]["data"]["kind"].as_str();
            if matches!(kind, Some("send.pane_gone" | "send.pane_changed")) {
                picker.refused = true;
                list_again(session);
            } else {
                end(session);
            }
        }
        _ => {}
    }
}

/// Closes the prompt, its job being over: the key that picked is held down
/// still, maybe, and is not to act on the document.
fn end(session: &mut Session) {
    leave(session);
    drop_held(session);
}

/// Reads the list anew; the text of the send and the line stay.
fn list_again(session: &mut Session) {
    let Some(send) = picker(session).map(|picker| picker.send.clone()) else {
        return;
    };
    match session.list_panes(&send) {
        Ok(job) => {
            if let Some(picker) = picker(session) {
                picker.panes.clear();
                picker.step = Step::Listing(job);
            }
            show(session);
        }
        Err(error) => {
            end(session);
            view_state(session).set_message(Some(error.message().to_owned()));
        }
    }
}

/// Lists the panes there are now that match the line.
fn show(session: &mut Session) {
    let view = view_state(session);
    let glyphs = view.glyphs;
    if view.message.as_deref() == Some(NOT_YET) {
        view.set_message(None);
    }
    let Some(prompt) = session.state_mut::<PromptState>() else {
        return;
    };
    let line = prompt.text().to_owned();
    let Some(picker) = &prompt.finder.panes else {
        return;
    };
    let panes = picker.panes.clone();
    let hits = hits(&panes, &line, |method, params| {
        session.dispatch(method, params)
    })
    .unwrap_or_default();
    let Some(prompt) = session.state_mut::<PromptState>() else {
        return;
    };
    fill(prompt, &hits, glyphs);
    let line = prompt.line_view();
    view_state(session).prompt = line;
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn pane(id: &str, command: &str, directory: &str) -> PaneRow {
        PaneRow {
            id: id.to_owned(),
            command: command.to_owned(),
            directory: directory.to_owned(),
            title: "title".to_owned(),
            paired: false,
        }
    }

    fn matched(panes: &[PaneRow], line: &str) -> Vec<Hit> {
        let mut session = Session::new();
        hits(panes, line, |method, params| {
            session.dispatch(method, params)
        })
        .unwrap()
    }

    fn found(panes: &[PaneRow], line: &str) -> Vec<usize> {
        matched(panes, line).iter().map(|hit| hit.pane).collect()
    }

    #[test]
    fn a_word_is_matched_within_one_field() {
        // `c` in the directory and `l` in `terminal_7` are not `cl`.
        let panes = [
            pane("terminal_7", "/bin/bash", "/srv/cache"),
            pane("terminal_2", "claude", "/srv/a"),
        ];
        assert_eq!(found(&panes, "cl"), [1]);
    }

    #[test]
    fn each_word_may_match_in_a_field_of_its_own() {
        let panes = [
            pane("terminal_1", "claude", "/srv/one"),
            pane("terminal_2", "claude", "/srv/two"),
            pane("terminal_3", "vim", "/srv/two"),
        ];
        assert_eq!(found(&panes, "two claude"), [1]);
        assert_eq!(found(&panes, " "), [0, 1, 2]);
        assert_eq!(found(&panes, "claude"), [0, 1], "ties keep the order");
    }

    #[test]
    fn a_row_marks_what_matched_where_it_is_shown() {
        let panes = [PaneRow {
            paired: true,
            ..pane("terminal_2", "claude", "/srv/a")
        }];
        let hit = &matched(&panes, "cl _2 pair titl")[0];
        let widths = Widths::of(&panes, Glyphs::Unicode);
        let row = row(&panes[0], &hit.positions, widths, Glyphs::Unicode);
        assert_eq!(row.text, "terminal_2 (paired)  claude   /srv/a     title");
        assert_eq!(
            row.positions,
            // The id, `(paired)`, the command and the title.
            [8, 9, 12, 13, 14, 15, 21, 22, 41, 42, 43, 44]
        );
    }

    #[test]
    fn a_long_command_loses_its_end_and_a_long_directory_its_beginning() {
        let command = format!("claude {}", "x".repeat(60));
        let directory = format!("/{}/end", "日".repeat(40));
        let panes = [pane("%2", &command, &directory)];
        let hit = &matched(&panes, "claude end")[0];
        let widths = Widths::of(&panes, Glyphs::Unicode);
        let row = row(&panes[0], &hit.positions, widths, Glyphs::Unicode);
        let fields: Vec<&str> = row
            .text
            .split("  ")
            .map(str::trim)
            .filter(|field| !field.is_empty())
            .collect();
        assert_eq!(fields[1], format!("claude {}…", "x".repeat(16)));
        assert_eq!(fields[2], format!("…{}/end", "日".repeat(13)));
        let marked: String = row
            .positions
            .iter()
            .map(|&at| row.text.chars().nth(at).unwrap())
            .collect();
        assert_eq!(marked, "claudeend");
        // A match that was cut away marks nothing.
        let hit = &matched(&panes, &"x".repeat(60))[0];
        let row = super::row(&panes[0], &hit.positions, widths, Glyphs::Unicode);
        assert_eq!(row.positions.len(), 16);
    }

    /// Whether the characters of `word` are all in `text`, in their order:
    /// what `text.fuzzy` asks of a word in lower case.
    fn has(text: &str, word: &str) -> bool {
        let mut chars = text.chars();
        word.chars().all(|w| chars.any(|c| c == w))
    }

    fn any_pane() -> impl Strategy<Value = PaneRow> {
        let field = "[abc ]{0,6}";
        (field, field, field, any::<bool>()).prop_map(|(command, directory, title, paired)| {
            PaneRow {
                title,
                paired,
                ..pane("%1", &command, &directory)
            }
        })
    }

    proptest! {
        #[test]
        fn a_word_that_only_the_title_has_never_takes_a_row_past_one_that_needs_no_title(
            panes in prop::collection::vec(any_pane(), 2..6),
            words in prop::collection::vec("[abc]{1,3}", 1..4),
        ) {
            let needs_title = |at: usize| {
                let pane = &panes[at];
                let paired = if pane.paired { "(paired)" } else { "" };
                words.iter().any(|word| {
                    ![&pane.id, paired, &pane.command, &pane.directory]
                        .iter()
                        .any(|field| has(field, word))
                })
            };
            let order = found(&panes, &words.join(" "));
            let needed: Vec<bool> = order.iter().map(|&at| needs_title(at)).collect();
            prop_assert!(needed.is_sorted(), "{order:?} {needed:?}");
        }
    }
}
