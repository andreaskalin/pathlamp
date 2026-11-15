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

use codeless_index::{Answer, Hint, Provider, Query};
use codeless_model::{Location, Symbol};
use codeless_text::{PosSpec, TextStore};

use super::open::Open;
use super::search::flat;

/// The providers every `sym.*` command asks beside the files.
#[derive(Default)]
pub(crate) struct Providers {
    added: Vec<Arc<dyn Provider>>,
}

impl Providers {
    /// Adds `provider`, asked for every project.
    pub(crate) fn add(&mut self, provider: Arc<dyn Provider>) {
        self.added.push(provider);
    }

    /// Every provider with the hints it has for `query`: none when it
    /// cannot answer, or answers later.
    pub(super) fn ask(&self, query: &Query) -> Vec<(Arc<dyn Provider>, Vec<Hint>)> {
        self.added
            .iter()
            .map(|provider| {
                let hints = match provider.answer(query) {
                    Answer::Found(hints) => hints,
                    Answer::None | Answer::Later => Vec::new(),
                };
                (Arc::clone(provider), hints)
            })
            .collect()
    }
}

/// The texts of the files of one project, each read once: what
/// [`locate`] and the check of tier 1's candidates share.
pub(super) struct Texts {
    root: PathBuf,
    read: HashMap<String, Option<TextStore>>,
}

impl Texts {
    /// No text yet of the project at the canonical `root`.
    pub(super) fn new(root: &Path) -> Texts {
        Texts {
            root: root.to_owned(),
            read: HashMap::new(),
        }
    }

    /// The text of the file at `path`: an open document is its own
    /// text; any other file must be under the root and is read once.
    pub(super) fn get(&mut self, open: &Open, path: &str) -> Option<&TextStore> {
        let root = &self.root;
        self.read
            .entry(path.to_owned())
            .or_insert_with(|| {
                open.get(path)
                    .map(|document| document.text.clone())
                    .or_else(|| read_under(root, Path::new(path)))
            })
            .as_ref()
    }
}

/// The text of the file at `path`, decoded as the index decodes it,
/// when the file is under the canonical `root` with every symbolic
/// link and `..` on the way followed: a link out of the project is
/// not read. `None` for any other path, for what is no regular file
/// and for a file that cannot be read.
fn read_under(root: &Path, path: &Path) -> Option<TextStore> {
    let file = std::fs::canonicalize(path).ok()?;
    if !file.starts_with(root) || !file.metadata().ok()?.is_file() {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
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
    let given = Path::new(&hint.path);
    let file = std::fs::canonicalize(texts.root.join(given)).ok()?;
    let path = file.to_str()?.to_owned();
    if !file.starts_with(&texts.root) || flat(&path) != path {
        return None;
    }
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
