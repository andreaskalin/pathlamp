//! Symbol providers beside the files themselves (P82): the session's
//! slot of them, and [`locate`], which turns what a provider says into
//! candidates only where the file agrees.
//!
//! **What is trusted of a hint: nothing.** An external index is a file
//! in a repository someone else may have written. A hint's file is read
//! only under the project root, with every symbolic link and `..`
//! followed; its name becomes a candidate only once it is found on the
//! hinted line of that file; and a name or a path with a control or a
//! bidi character is no candidate at all, so nothing a provider says
//! reaches a result unless [`flat`] would leave it as it is.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_index::{Answer, Hint, Provider, Query};
use pathlamp_model::{Location, Symbol};
use pathlamp_platform::sight::Sight;
use pathlamp_platform::{paths, regular};
use pathlamp_text::{PosSpec, TextStore};

mod codegraph;
mod tags;

use super::open::Open;
use super::search::flat;

/// The providers every `sym.*` command asks beside the files, and what
/// the providers that answer later have said.
#[derive(Default)]
pub(crate) struct Providers {
    added: Vec<Arc<dyn Provider>>,
    /// The `tags` files of the projects asked about.
    tags: tags::Tags,
    /// The finished answer of the last later job of each root, until a
    /// query for the root takes it or drops it.
    kept: HashMap<PathBuf, (Query, Hints)>,
    /// The later job that runs, if any: its number, and the root and
    /// query it answers.
    running: Option<(u64, PathBuf, Query)>,
    /// The later job whose question made each `results` document, by
    /// the document's path, and the file it was asked from: only that
    /// job's answer replaces the list, wherever the reader is by then.
    shown: HashMap<String, (u64, Option<String>)>,
}

/// The hints of the providers that answered later, by name, each with
/// how many more the provider counted than it listed.
pub(super) type Hints = Vec<(&'static str, Vec<Hint>, usize)>;

/// What a provider said to a query.
pub(super) enum Said {
    /// The hints it has, and how many more it counted: none when it
    /// cannot answer.
    Found(Vec<Hint>, usize),
    /// Its answer comes later, from [`Provider::later`].
    Later,
}

/// What a later job's providers said.
#[derive(Default)]
pub(super) struct Ran {
    pub(super) hints: Hints,
    /// Why some gave no answer, each as `<provider>: <reason>`.
    pub(super) failed: Option<String>,
}

impl Providers {
    /// Adds `provider`, asked for every project.
    pub(crate) fn add(&mut self, provider: Arc<dyn Provider>) {
        self.added.push(provider);
    }

    /// Every provider with what it says to `query` in the project at
    /// the canonical `root`: the added ones, `tags` when the root has
    /// such a file, and `codegraph` when it has an index of its own and the
    /// program is on `PATH`. With `now`, as in a session with no main loop
    /// to hold up, one that answers later runs here, and one that
    /// fails finds nothing. What a `tags` file names is looked at in
    /// `sight`.
    pub(super) fn ask(
        &mut self,
        sight: &Sight,
        root: &Path,
        query: &Query,
        now: bool,
    ) -> Vec<(Arc<dyn Provider>, Said)> {
        let tags = self.tags.of(root, sight);
        let codegraph = codegraph::of(root);
        self.added
            .iter()
            .chain(&tags)
            .chain(&codegraph)
            .map(|provider| {
                let said = match provider.answer(query) {
                    Answer::Found(hints) => Said::Found(hints, 0),
                    Answer::None => Said::Found(Vec::new(), 0),
                    Answer::Later if now => {
                        let (hints, unlisted) = provider.later_counted(query).unwrap_or_default();
                        Said::Found(hints, unlisted)
                    }
                    Answer::Later => Said::Later,
                };
                (Arc::clone(provider), said)
            })
            .collect()
    }

    /// The kept answer to `query` in the project at `root`, once: any
    /// query for the root drops what is kept for it.
    pub(super) fn take(&mut self, root: &Path, query: &Query) -> Option<Hints> {
        self.kept
            .remove(root)
            .and_then(|(kept, hints)| (kept == *query).then_some(hints))
    }

    /// Keeps the answer of a later job to `query` in the project at
    /// `root`, for the same query asked again.
    pub(super) fn keep(&mut self, root: PathBuf, query: Query, hints: Hints) {
        self.kept.insert(root, (query, hints));
    }

    /// The later job noted as answering `query` in the project at
    /// `root`, if it is the last one started.
    pub(super) fn running(&self, root: &Path, query: &Query) -> Option<u64> {
        self.running
            .as_ref()
            .filter(|(_, at, asked)| at == root && asked == query)
            .map(|(number, ..)| *number)
    }

    /// Notes that the later job `number` answers `query` in the project
    /// at `root`; returns the one that ran before it, to be cancelled.
    pub(super) fn started(&mut self, number: u64, root: PathBuf, query: Query) -> Option<u64> {
        self.running
            .replace((number, root, query))
            .map(|(number, ..)| number)
    }

    /// Notes which later job, asked from which file, the question that
    /// just made the `results` document `path` waits for; `None` when it
    /// waits for none.
    pub(super) fn show(&mut self, path: &str, shown: Option<(u64, Option<String>)>) {
        match shown {
            Some(shown) => self.shown.insert(path.to_owned(), shown),
            None => self.shown.remove(path),
        };
    }

    /// Whether the list `path` waits for the later job `number` asked
    /// from `from`.
    pub(super) fn shows(&self, path: &str, number: u64, from: Option<&str>) -> bool {
        self.shown
            .get(path)
            .is_some_and(|(shown, asked)| *shown == number && asked.as_deref() == from)
    }

    /// Notes that the later job `number` has finished.
    pub(super) fn finished(&mut self, number: u64) {
        if self
            .running
            .as_ref()
            .is_some_and(|(running, ..)| *running == number)
        {
            self.running = None;
        }
    }
}

/// Runs every provider of `later` on `query`, as a later job's worker.
pub(super) fn run_later(later: &[Arc<dyn Provider>], query: &Query) -> Ran {
    let mut ran = Ran::default();
    let mut failed = Vec::new();
    for provider in later {
        match provider.later_counted(query) {
            Ok((hints, unlisted)) => ran.hints.push((provider.name(), hints, unlisted)),
            Err(reason) => failed.push(format!("{}: {reason}", provider.name())),
        }
    }
    ran.failed = (!failed.is_empty()).then(|| failed.join("; "));
    ran
}

/// The texts of the files of one project, each read once: what
/// [`locate`] and the check of tier 1's candidates share.
pub(super) struct Texts {
    root: PathBuf,
    sight: Sight,
    read: HashMap<String, Option<TextStore>>,
}

impl Texts {
    /// No text yet of the project at the canonical `root`, whose files
    /// are looked at in `sight`.
    pub(super) fn new(root: &Path, sight: Sight) -> Texts {
        Texts {
            root: root.to_owned(),
            sight,
            read: HashMap::new(),
        }
    }

    /// The text of the file at `path`: an open document is its own
    /// text; any other file must be under the root and is read once.
    pub(super) fn get(&mut self, open: &Open, path: &str) -> Option<&TextStore> {
        let (root, sight) = (&self.root, &self.sight);
        self.read
            .entry(path.to_owned())
            .or_insert_with(|| {
                open.get(path)
                    .map(|document| document.text.clone())
                    .or_else(|| read_under(sight, root, Path::new(path)))
            })
            .as_ref()
    }
}

/// The text of the file at `path`, decoded as the index decodes it,
/// when the file is under the canonical `root` with every symbolic
/// link and `..` on the way followed: a link out of the project is
/// not read. `None` for any other path, for what is no regular file
/// and for a file that cannot be read.
fn read_under(sight: &Sight, root: &Path, path: &Path) -> Option<TextStore> {
    let file = sight.canonical_under(root, path)?;
    let bytes = regular::read(&file, u64::MAX).ok()?;
    Some(TextStore::from_bytes(&bytes))
}

/// The symbols `hints` point at, in the project whose texts `texts`
/// reads: each hint whose name is on its line of its file, at the first
/// place on the line that starts at or after the hint's column, else at
/// the first. The name must stand alone there, not inside a longer
/// identifier. A hint is dropped when its file is outside the project
/// or cannot be read, when the line is not in the file or lacks the
/// name, and when its name or path holds a character [`flat`] would
/// replace. A candidate's path is its file's, canonical.
pub(super) fn locate(open: &Open, texts: &mut Texts, hints: Vec<Hint>) -> Vec<Symbol> {
    hints
        .into_iter()
        .filter_map(|hint| located(open, texts, hint))
        .collect()
}

fn located(open: &Open, texts: &mut Texts, hint: Hint) -> Option<Symbol> {
    if hint.name.is_empty() || flat(&hint.name) != hint.name || flat(&hint.path) != hint.path {
        return None;
    }
    let named = paths::join_on(texts.sight.os(), &texts.root, &hint.path);
    let file = texts.sight.canonical_under(&texts.root, &named)?;
    let path = file.to_str()?.to_owned();
    if flat(&path) != path {
        return None;
    }
    // Stale: the file changed after the index recorded the entry. An
    // index with no time, or a file with none, is not said to be stale.
    let stale = hint
        .indexed_at
        .zip(
            file.metadata()
                .and_then(|metadata| metadata.modified())
                .ok(),
        )
        .map(|(indexed_at, changed)| changed > indexed_at);
    let text = texts.get(open, &path)?;
    let line = text.line_text(hint.line)?;
    let start = text
        .pos_to_offset(&PosSpec::at_line_col(hint.line, 1))
        .ok()?;
    let from = hint.col.unwrap_or(1);
    let places: Vec<(usize, usize)> = line
        .match_indices(hint.name.as_str())
        .map(|(at, _)| at)
        .filter(|&at| stands_alone(line, at, &hint.name))
        .map(|at| (at, line[..at].chars().count() + 1))
        .collect();
    let (at, _) = places
        .iter()
        .find(|(_, col)| *col >= from)
        .or_else(|| places.first())?;
    let pos = text.offset_to_pos(start + at).ok()?;
    Some(Symbol {
        name: hint.name,
        kind: hint.kind,
        role: hint.role,
        location: Location::new(path, pos),
        extent: None,
        level: 1,
        stale,
    })
}

/// Whether `name`, at byte `at` of `line`, is not part of a longer
/// identifier: where it starts or ends with a letter, a digit or `_`,
/// the character beside it is none of them.
fn stands_alone(line: &str, at: usize, name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let before = line[..at].chars().next_back();
    let after = line[at + name.len()..].chars().next();
    let starts = name.chars().next().is_some_and(part);
    let ends = name.chars().next_back().is_some_and(part);
    !(starts && before.is_some_and(part)) && !(ends && after.is_some_and(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An index may name any file of the project, and this one says it
    /// has no bytes and gives them without end.
    #[cfg(target_os = "linux")]
    #[test]
    fn guard_a_file_without_an_end_has_no_text() {
        let root = paths::canonicalize("/proc/self").unwrap();
        let sight = Sight::default();
        assert!(read_under(&sight, &root, &root.join("pagemap")).is_none());
        let small = read_under(&sight, &root, &root.join("status")).unwrap();
        assert!(small.text().starts_with("Name:"));
    }
}
