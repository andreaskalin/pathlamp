//! Change marks in the gutter of a file's normal view (`git.marks`):
//! `+` an added line, `~` a changed one, `-` lines removed before this
//! one, against `HEAD`.
//!
//! The core computes them in its `git.marks` job, which it starts by
//! itself for each open file in a work tree the reader asked git about
//! (P90), and publishes them as the result of `git.finished`. The client
//! subscribes to `git.finished` inside the process, as
//! [`crate::implicit`] does to `doc.finished`: the event is published on
//! the main thread in the turn that collects the job, and that turn ends
//! with a [`refresh`], so nothing has to wake the loop for it. What is
//! kept is the runs of each file by path, with the
//! [`Edition`] of the text they were computed for: a file closed and
//! opened again starts at revision 1, in another edition.
//!
//! The area draws a mark column only while it shows a document whose
//! edition has marks, and the option `git.marks` is on: a new text has
//! none until its own job has finished, so the marks of another one are
//! never drawn. (The parsed document of a large file has the text that was
//! shown before it, and so its marks, until its own come: [`wanted`].) The
//! column is one cell before the line numbers, or
//! the cell and a space when there are none; a row is marked by the
//! source lines that begin on it, `changed` beating `added` beating
//! `removed`, so a continuation row of a wrapped line is blank. In a table
//! they are what [`Lines::starting_on`] says.
//!
//! [`Lines::starting_on`]: crate::line_source::Lines::starting_on
//!
//! Changing
//! whether the column shows lays the document out again in place, but
//! not while the link hints show: then it waits for the first turn
//! after they end.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use pathlamp_core::command::Event as Published;
use pathlamp_core::{Edition, Session};
use pathlamp_layout::Line;
use pathlamp_theme::Theme;
use ratatui::buffer::Buffer;
use serde_json::{Value, json};

use crate::style::cell_style;
use crate::view::ViewState;

/// The job whose results are the marks.
const COMMAND: &str = "git.marks";

/// What a mark says of its line, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Removed,
    Added,
    Changed,
}

impl Kind {
    fn parse(name: &str) -> Option<Kind> {
        match name {
            "removed" => Some(Kind::Removed),
            "added" => Some(Kind::Added),
            "changed" => Some(Kind::Changed),
            _ => None,
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Kind::Removed => "-",
            Kind::Added => "+",
            Kind::Changed => "~",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Kind::Removed => "diff.removed.marker",
            Kind::Added => "diff.added.marker",
            Kind::Changed => "diff.changed.marker",
        }
    }
}

/// The source lines `start` to `end`, both included, all of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MarkRun {
    start: usize,
    end: usize,
    kind: Kind,
}

/// The marks of one edition of a file, in line order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileMarks {
    pub(crate) path: String,
    pub(crate) edition: Edition,
    runs: Arc<[MarkRun]>,
}

impl FileMarks {
    /// Marks that say lines `first` to `last` changed, for a test that
    /// has them arrive without git.
    #[cfg(test)]
    pub(crate) fn changed(path: &str, edition: Edition, first: usize, last: usize) -> Self {
        let run = MarkRun {
            start: first,
            end: last,
            kind: Kind::Changed,
        };
        FileMarks {
            path: path.to_owned(),
            edition,
            runs: Arc::new([run]),
        }
    }

    /// The strongest kind of the lines `first` to `last`, both
    /// included; `None` when none of them is marked.
    fn strongest(&self, first: usize, last: usize) -> Option<Kind> {
        let from = self.runs.partition_point(|run| run.end < first);
        self.runs[from..]
            .iter()
            .take_while(|run| run.start <= last)
            .map(|run| run.kind)
            .max()
    }
}

/// The marks the client holds, and its subscription.
#[derive(Default)]
pub(crate) struct Marks {
    /// The session's `git.finished` events, once subscribed.
    events: Option<Receiver<Published>>,
    /// Whether the option `git.marks` is on, as last read.
    enabled: bool,
    /// The marks of each file, of the last edition that got them.
    held: HashMap<String, FileMarks>,
}

impl Marks {
    /// The marks to draw for the document `path` in `edition`: `None`
    /// when the option is off, or that text has none.
    pub(crate) fn of(&self, path: Option<&str>, edition: Option<Edition>) -> Option<FileMarks> {
        if !self.enabled {
            return None;
        }
        self.held
            .get(path?)
            .filter(|held| Some(held.edition) == edition && !held.runs.is_empty())
            .cloned()
    }

    /// Keeps the result of a finished `git.marks` job; `edition` is that
    /// of the open document at the result's path, if it is open.
    pub(crate) fn take(&mut self, data: &Value, edition: Option<Edition>) {
        if data["command"] != COMMAND || data["state"] != "done" {
            return;
        }
        let result = &data["result"];
        let (Some(path), Some(revision)) = (result["path"].as_str(), result["revision"].as_u64())
        else {
            return;
        };
        // Of a text that is no longer open: closed, or reloaded since.
        let Some(edition) = edition.filter(|edition| edition.revision == revision) else {
            return;
        };
        let runs: Arc<[MarkRun]> = result["marks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|run| {
                let line = |name: &str| usize::try_from(run[name].as_u64()?).ok();
                Some(MarkRun {
                    start: line("start")?,
                    end: line("end")?,
                    kind: Kind::parse(run["kind"].as_str()?)?,
                })
            })
            .collect();
        self.held.insert(
            path.to_owned(),
            FileMarks {
                path: path.to_owned(),
                edition,
                runs,
            },
        );
    }
}

/// Subscribes the client to the session's `git.finished` events, once.
fn subscribe(session: &mut Session) {
    if view_of(session).change_marks.events.is_some() {
        return;
    }
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("git.finished");
    view_of(session).change_marks.events = Some(events);
}

/// Takes the marks that arrived since the last dispatch and reads the
/// option `git.marks`; when what the area should draw changed, lays it
/// out again in place, unless the link hints show.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    let enabled = session
        .dispatch("config.get", json!({ "name": "git.marks" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(true);
    let view = view_of(session);
    view.change_marks.enabled = enabled;
    let arrived: Vec<Published> = view
        .change_marks
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .collect();
    for event in &arrived {
        let path = event.data["result"]["path"].as_str();
        let edition = path.and_then(|path| session.edition_of(path));
        view_of(session).change_marks.take(&event.data, edition);
    }
    let area = view_of(session).area();
    let (path, edition) = (area.path.clone(), area.edition());
    let wanted = wanted(session, path.as_deref(), edition);
    let view = view_of(session);
    let area = view.area();
    if wanted == area.marks || area.hints.is_some() {
        return;
    }
    view.set_area_marks(wanted);
}

/// The marks to draw for the document `path` in `edition` ([`Marks::of`]):
/// its own, or while those have not come the ones of the same text in the
/// edition before it, or after.
pub(crate) fn wanted(
    session: &mut Session,
    path: Option<&str>,
    edition: Option<Edition>,
) -> Option<FileMarks> {
    let (path, edition) = (path?, edition?);
    let alike = session.edition_marked_alike(path);
    let alike = alike.zip(session.edition_of(path));
    let alike = alike.filter(|(before, now)| edition == *before || edition == *now);
    let alike = alike.map(|(before, now)| if edition == now { before } else { now });
    let marks = &view_of(session).change_marks;
    let of = |edition| marks.of(Some(path), Some(edition));
    let found = of(edition).or_else(|| of(alike?))?;
    Some(FileMarks { edition, ..found })
}

/// The columns the mark column takes: one cell before the line
/// numbers, or the cell and a space without them.
pub(crate) fn width(numbered: bool) -> usize {
    if numbered { 1 } else { 2 }
}

/// Draws the mark of row `y` at column `x`: the strongest kind of the
/// source lines that begin on `line`, else nothing. Those are `starting`,
/// where the row is one of a table ([`Lines::starting_on`]), and else what
/// `line` shows and `previous` does not.
///
/// [`Lines::starting_on`]: crate::line_source::Lines::starting_on
pub(crate) fn draw(
    buffer: &mut Buffer,
    theme: &Theme,
    (x, y): (u16, u16),
    marks: &FileMarks,
    line: &Line,
    previous: Option<&Line>,
    starting: Option<Vec<(usize, usize)>>,
) {
    let starting = starting.unwrap_or_else(|| vec![begins(line, previous)]);
    let kinds = starting
        .into_iter()
        .filter(|(first, last)| first <= last)
        .filter_map(|(first, last)| marks.strongest(first, last));
    if let Some(kind) = kinds.max() {
        let style = cell_style(&theme.resolve(kind.class()));
        buffer.set_stringn(x, y, kind.glyph(), 1, style);
    }
}

/// The source lines that begin on `line`, first and last: the lines it
/// shows, but the first when `previous` showed it already, and the
/// last when the line only reaches its start. Empty (first after last)
/// when none does.
fn begins(line: &Line, previous: Option<&Line>) -> (usize, usize) {
    let start = line.source.start;
    let first = if previous.is_some_and(|before| shown_last(before) >= start.line) {
        start.line + 1
    } else {
        start.line
    };
    (first, shown_last(line))
}

/// The last source line `line` shows.
fn shown_last(line: &Line) -> usize {
    let (start, end) = (line.source.start, line.source.end);
    if end.line > start.line && end.col == 1 {
        end.line - 1
    } else {
        end.line
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

#[cfg(test)]
mod record_tests;

#[cfg(test)]
mod tests {
    use pathlamp_text::{Pos, Range};

    use super::*;

    fn line(start: (usize, usize), end: (usize, usize)) -> Line {
        let pos = |(line, col): (usize, usize)| Pos {
            offset: 0,
            line,
            col,
        };
        Line {
            runs: Default::default(),
            source: Range {
                start: pos(start),
                end: pos(end),
            },
            block: String::new(),
            row: None,
            picture: None,
            inline: Box::default(),
        }
    }

    /// The result of a `git.marks` job, as `git.finished` carries it.
    fn finished(command: &str, state: &str, revision: u64, kind: &str) -> Value {
        json!({
            "command": command,
            "state": state,
            "result": {
                "path": "/w/f.txt",
                "revision": revision,
                "marks": [{"start": 2, "end": 3, "kind": kind}],
            },
        })
    }

    fn marks() -> Marks {
        Marks {
            enabled: true,
            ..Marks::default()
        }
    }

    /// The editions of one path: opened, reloaded three times, and
    /// opened again after it was closed. The first four are of the
    /// revisions 1 to 4, the last of revision 1.
    fn editions() -> ([Edition; 4], Edition) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f.txt");
        std::fs::write(&file, "one\n").unwrap();
        let params = json!({"path": file.to_str().unwrap()});
        let mut session = Session::new();
        let mut run = |command: &str| {
            session.dispatch(command, params.clone()).unwrap();
            session.current_edition()
        };
        let opened = run("doc.open").unwrap();
        let [second, third, fourth] = [(); 3].map(|()| run("doc.reload").unwrap());
        run("doc.close");
        let again = run("doc.open").unwrap();
        ([opened, second, third, fourth], again)
    }

    fn held_kind(marks: &Marks, edition: Edition) -> Option<Kind> {
        let held = marks.of(Some("/w/f.txt"), Some(edition))?;
        held.strongest(1, 9)
    }

    #[test]
    fn marks_are_given_only_for_the_edition_they_are_of() {
        let ([first, ..], again) = editions();
        let mut held = marks();
        held.take(&finished("git.marks", "done", 1, "added"), Some(first));
        assert_eq!(held_kind(&held, first), Some(Kind::Added));
        assert_eq!(held_kind(&held, again), None);
    }

    #[test]
    fn each_kind_is_read_by_its_name_and_has_its_marker_class() {
        assert_eq!(Kind::parse("removed"), Some(Kind::Removed));
        assert_eq!(Kind::parse("added"), Some(Kind::Added));
        assert_eq!(Kind::parse("changed"), Some(Kind::Changed));
        assert_eq!(Kind::parse("moved"), None);
        assert_eq!(Kind::Removed.class(), "diff.removed.marker");
        assert_eq!(Kind::Added.class(), "diff.added.marker");
        assert_eq!(Kind::Changed.class(), "diff.changed.marker");
    }

    #[test]
    fn marks_of_a_finished_git_marks_job_are_held_for_their_revision() {
        let ([_, _, third, _], _) = editions();
        let mut held = marks();
        held.take(&finished("git.marks", "done", 3, "removed"), Some(third));
        assert_eq!(held_kind(&held, third), Some(Kind::Removed));
    }

    #[test]
    fn marks_are_not_given_for_another_revision_or_path_or_none() {
        let ([_, _, third, fourth], _) = editions();
        let mut held = marks();
        held.take(&finished("git.marks", "done", 3, "added"), Some(third));
        assert_eq!(held_kind(&held, third), Some(Kind::Added));
        assert_eq!(held_kind(&held, fourth), None);
        assert_eq!(held.of(Some("/w/other.txt"), Some(third)), None);
        assert_eq!(held.of(None, Some(third)), None);
        assert_eq!(held.of(Some("/w/f.txt"), None), None);
    }

    #[test]
    fn a_revision_with_no_runs_has_no_marks() {
        let ([_, _, third, _], _) = editions();
        let mut held = marks();
        let mut data = finished("git.marks", "done", 3, "added");
        data["result"]["marks"] = json!([]);
        held.take(&data, Some(third));
        assert_eq!(held.of(Some("/w/f.txt"), Some(third)), None);
    }

    #[test]
    fn marks_are_not_given_while_the_option_is_off() {
        let ([_, _, third, _], _) = editions();
        let mut held = Marks::default();
        held.take(&finished("git.marks", "done", 3, "added"), Some(third));
        assert_eq!(held.of(Some("/w/f.txt"), Some(third)), None);
    }

    #[test]
    fn another_command_or_a_job_not_done_is_not_kept() {
        let ([_, _, third, _], _) = editions();
        let mut held = marks();
        for (command, state) in [
            ("git.blame", "done"),
            ("git.marks", "running"),
            ("git.marks", "failed"),
            ("git.blame", "running"),
        ] {
            held.take(&finished(command, state, 3, "added"), Some(third));
        }
        assert_eq!(held_kind(&held, third), None);
    }

    #[test]
    fn a_result_of_another_revision_than_the_open_text_is_dropped() {
        let ([_, _, third, fourth], _) = editions();
        let mut held = marks();
        held.take(&finished("git.marks", "done", 4, "added"), Some(fourth));
        held.take(&finished("git.marks", "done", 3, "changed"), Some(fourth));
        assert_eq!(held_kind(&held, fourth), Some(Kind::Added));
        assert_eq!(held_kind(&held, third), None);
    }

    #[test]
    fn a_reopened_file_takes_its_marks_after_a_higher_revision_was_held() {
        let ([_, _, third, _], again) = editions();
        let mut held = marks();
        held.take(&finished("git.marks", "done", 3, "added"), Some(third));
        held.take(&finished("git.marks", "done", 1, "changed"), Some(again));
        assert_eq!(held_kind(&held, again), Some(Kind::Changed));
    }

    #[test]
    fn a_newer_or_the_same_revision_replaces_what_is_held() {
        let ([_, _, third, fourth], _) = editions();
        let mut held = marks();
        held.take(&finished("git.marks", "done", 3, "added"), Some(third));
        held.take(&finished("git.marks", "done", 3, "changed"), Some(third));
        assert_eq!(held_kind(&held, third), Some(Kind::Changed));
        held.take(&finished("git.marks", "done", 4, "removed"), Some(fourth));
        assert_eq!(held_kind(&held, fourth), Some(Kind::Removed));
        assert_eq!(held_kind(&held, third), None);
    }

    #[test]
    fn a_line_shows_up_to_its_end_but_not_the_line_it_only_reaches() {
        // One line, wholly or part of it.
        assert_eq!(shown_last(&line((3, 1), (3, 8))), 3);
        // A line that ends at the start of the next source line.
        assert_eq!(shown_last(&line((3, 1), (4, 1))), 3);
        assert_eq!(shown_last(&line((3, 1), (5, 1))), 4);
        // A line that ends inside a later one shows it.
        assert_eq!(shown_last(&line((3, 1), (4, 6))), 4);
        // An empty line at a line's start shows that line.
        assert_eq!(shown_last(&line((3, 1), (3, 1))), 3);
    }
}
