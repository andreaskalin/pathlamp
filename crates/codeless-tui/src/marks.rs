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
//! kept is the runs of each file by path, for the revision they were
//! computed for.
//!
//! The area draws a mark column only while it shows a document whose
//! revision has marks, and the option `git.marks` is on: a new revision
//! has none until its own job has finished, so the marks of an old one
//! are never drawn. The column is one cell before the line numbers, or
//! the cell and a space when there are none; a row is marked by the
//! source lines that begin on it, `changed` beating `added` beating
//! `removed`, so a continuation row of a wrapped line is blank. Changing
//! whether the column shows lays the document out again in place, but
//! not while the link hints show: then it waits for the first turn
//! after they end.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Line;
use codeless_theme::Theme;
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

/// The marks of one revision of a file, in line order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileMarks {
    pub(crate) path: String,
    pub(crate) revision: u64,
    runs: Arc<[MarkRun]>,
}

impl FileMarks {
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
    /// The marks of each file, for the newest revision that has them.
    held: HashMap<String, FileMarks>,
}

impl Marks {
    /// The marks to draw for the document `path` at `revision`: `None`
    /// when the option is off, or the revision has none.
    pub(crate) fn of(&self, path: Option<&str>, revision: Option<u64>) -> Option<FileMarks> {
        if !self.enabled {
            return None;
        }
        self.held
            .get(path?)
            .filter(|held| Some(held.revision) == revision && !held.runs.is_empty())
            .cloned()
    }

    /// Keeps the result of a finished `git.marks` job.
    fn take(&mut self, data: &Value) {
        if data["command"] != COMMAND || data["state"] != "done" {
            return;
        }
        let result = &data["result"];
        let (Some(path), Some(revision)) = (result["path"].as_str(), result["revision"].as_u64())
        else {
            return;
        };
        if self
            .held
            .get(path)
            .is_some_and(|held| held.revision > revision)
        {
            return;
        }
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
                revision,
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
        view.change_marks.take(&event.data);
    }
    let area = view.area();
    let wanted = view.change_marks.of(area.path.as_deref(), area.revision());
    if wanted == area.marks || area.hints.is_some() {
        return;
    }
    view.set_area_marks(wanted);
}

/// The columns the mark column takes: one cell before the line
/// numbers, or the cell and a space without them.
pub(crate) fn width(numbered: bool) -> usize {
    if numbered { 1 } else { 2 }
}

/// Draws the mark of row `y` at column `x`: the strongest kind of the
/// source lines that begin on `line` (those `previous` does not show),
/// else nothing.
pub(crate) fn draw(
    buffer: &mut Buffer,
    theme: &Theme,
    (x, y): (u16, u16),
    marks: &FileMarks,
    line: &Line,
    previous: Option<&Line>,
) {
    let (first, last) = begins(line, previous);
    if first > last {
        return;
    }
    if let Some(kind) = marks.strongest(first, last) {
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
        .expect("the session has the view extension (codeless_tui::register)")
}
