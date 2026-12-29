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

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use pathlamp_config::DEFAULT_MAX_FILE_SIZE;
use pathlamp_index::{Answer, Hint, Provider, Query, TaggedFiles};
use pathlamp_model::{Location, Symbol};
use pathlamp_platform::paths;
use pathlamp_platform::regular::{self, Unread};
use pathlamp_platform::sight::Sight;
use pathlamp_text::{Place, Pos, Sought, TextStore, places_alone};

mod codegraph;
mod tags;

use super::open::Open;
use super::search::flat;

/// The providers every `sym.*` command asks beside the files, and what
/// the providers that answer later have said.
#[derive(Default)]
pub(crate) struct Providers {
    added: Vec<Arc<dyn Provider>>,
    /// The limit of a run of codegraph, where not the default.
    codegraph_limit: Option<Duration>,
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

/// A provider that was asked, and what it said.
pub(super) struct Reply {
    pub(super) provider: Arc<dyn Provider>,
    pub(super) said: Said,
    /// Of a `tags` file, the files read for the answer: they and those
    /// that are read to locate its hints have a limit together.
    pub(super) tagged: Option<TaggedFiles>,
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

    /// Gives each run of codegraph `limit`, from the next question on.
    pub(crate) fn limit_codegraph(&mut self, limit: Duration) {
        self.codegraph_limit = Some(limit);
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
    ) -> Vec<Reply> {
        let ask = |provider: Arc<dyn Provider>| {
            let said = match provider.answer(query) {
                Answer::Found(hints) => Said::Found(hints, 0),
                Answer::None => Said::Found(Vec::new(), 0),
                Answer::Later if now => {
                    let (hints, unlisted) = provider.later_counted(query).unwrap_or_default();
                    Said::Found(hints, unlisted)
                }
                Answer::Later => Said::Later,
            };
            Reply {
                provider,
                said,
                tagged: None,
            }
        };
        let mut replies: Vec<Reply> = self.added.iter().cloned().map(ask).collect();
        if let Some(tags) = self.tags.of(root, sight) {
            let answer = ask(Arc::clone(&tags) as Arc<dyn Provider>);
            replies.push(Reply {
                tagged: Some(tags.take_read()),
                ..answer
            });
        }
        replies.extend(codegraph::of(root, self.codegraph_limit).map(ask));
        replies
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
        self.get_within(open, path, None)
    }

    /// [`Texts::get`] for a hint of a `tags` file, whose files have a
    /// limit together, `tagged`. One that has no room may still be read
    /// for something else.
    fn get_within(
        &mut self,
        open: &Open,
        path: &str,
        tagged: Option<&mut TaggedFiles>,
    ) -> Option<&TextStore> {
        if !self.read.contains_key(path) {
            let (sight, root, file) = (&self.sight, &self.root, Path::new(path));
            let text = match (open.get(path), tagged) {
                (Some(document), _) => Some(document.text.clone()),
                (None, None) => read_under(sight, root, file),
                (None, Some(tagged)) => Some(read_by(sight, root, file, |file| {
                    tagged.read(file, DEFAULT_MAX_FILE_SIZE)
                })?),
            };
            self.read.insert(path.to_owned(), text);
        }
        self.read.get(path)?.as_ref()
    }
}

/// The text of the file at `path`, decoded as the index decodes it,
/// when the file is under the canonical `root` with every symbolic
/// link and `..` on the way followed: a link out of the project is
/// not read. `None` for any other path, for a file that cannot be read,
/// and for one that is no regular file or too large, which is said to be
/// left out.
fn read_under(sight: &Sight, root: &Path, path: &Path) -> Option<TextStore> {
    read_by(sight, root, path, |file| {
        regular::read(file, DEFAULT_MAX_FILE_SIZE)
    })
}

/// [`read_under`] with what reads the file.
fn read_by(
    sight: &Sight,
    root: &Path,
    path: &Path,
    read: impl FnOnce(&Path) -> Result<Vec<u8>, Unread>,
) -> Option<TextStore> {
    let file = sight.canonical_under(root, path)?;
    match read(&file) {
        Ok(bytes) => Some(TextStore::from_bytes(&bytes)),
        Err(Unread::Refused(why)) => {
            pathlamp_fs::leave_out(&file, why);
            None
        }
        Err(Unread::Failed(_)) => None,
    }
}

/// The symbols `hints` point at, in the project whose texts `texts`
/// reads: each hint whose name is on its line of its file, at the first
/// place on the line that starts at or after the hint's column, else at
/// the first. The name must stand alone there, not inside a longer
/// identifier. A hint is dropped when its file is outside the project
/// or cannot be read, when the line is not in the file or lacks the
/// name, and when its name or path holds a character [`flat`] would
/// replace. A candidate's path is its file's, canonical. The files that
/// the hints of a `tags` file have read share the limit of `tagged`.
///
/// Of the hints for one place, which are those with the same canonical
/// file, line, column and name, only the first is looked at, whether it
/// gives a candidate or not: a file can name a place in hundreds of ways,
/// and its line may be long to look through. For the same reason a line is
/// gone through once for all the names that are looked for on it.
pub(super) fn locate(
    open: &Open,
    texts: &mut Texts,
    mut tagged: Option<TaggedFiles>,
    hints: Vec<Hint>,
) -> Vec<Symbol> {
    // The same hint again needs no look at its path either.
    let mut seen = HashSet::new();
    let mut asked = HashSet::new();
    let looks: Vec<Look> = hints
        .into_iter()
        .filter(|hint| seen.insert(hint.clone()))
        .filter_map(|hint| look(open, texts, tagged.as_mut(), &mut asked, hint))
        .collect();
    let places = places_of(&looks);
    looks
        .into_iter()
        .zip(places)
        .filter_map(|(look, place)| Some(look.found_at(place?)))
        .collect()
}

/// Where a hint says that a name is: the canonical file, the line, the
/// column and the name.
type Asked = (String, usize, usize, String);

/// A hint whose name is to be looked for on its line.
struct Look {
    hint: Hint,
    /// Its file, canonical, and the text of that.
    path: String,
    text: TextStore,
    stale: Option<bool>,
}

impl Look {
    /// The column from which the name is looked for.
    fn from(&self) -> usize {
        self.hint.col.unwrap_or(1)
    }

    /// The symbol, whose name is at `place` of the line.
    fn found_at(self, place: Place) -> Symbol {
        let Look {
            hint, path, text, ..
        } = self;
        let pos = Pos {
            offset: text.line_starts()[hint.line - 1] + place.offset,
            line: hint.line,
            col: place.col,
        };
        Symbol {
            name: hint.name,
            kind: hint.kind,
            role: hint.role,
            location: Location::new(path, pos),
            extent: None,
            level: 1,
            stale: self.stale,
        }
    }
}

/// What to look for `hint` in, unless it cannot be a candidate or what it
/// asks for is one of `asked`, to which it is added.
fn look(
    open: &Open,
    texts: &mut Texts,
    tagged: Option<&mut TaggedFiles>,
    asked: &mut HashSet<Asked>,
    hint: Hint,
) -> Option<Look> {
    if hint.name.is_empty() || flat(&hint.name) != hint.name || flat(&hint.path) != hint.path {
        return None;
    }
    let named = paths::join_on(texts.sight.os(), &texts.root, &hint.path);
    let file = texts.sight.canonical_under(&texts.root, &named)?;
    let path = file.to_str()?.to_owned();
    if flat(&path) != path {
        return None;
    }
    let from = hint.col.unwrap_or(1);
    if !asked.insert((path.clone(), hint.line, from, hint.name.clone())) {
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
    let text = texts.get_within(open, &path, tagged)?.clone();
    Some(Look {
        hint,
        path,
        text,
        stale,
    })
}

/// Where the name of each of `looks` is on its line: none when the line
/// is not in the file, or lacks the name.
fn places_of(looks: &[Look]) -> Vec<Option<Place>> {
    let mut lines: HashMap<(&str, usize), Vec<usize>> = HashMap::new();
    for (number, look) in looks.iter().enumerate() {
        let line = (look.path.as_str(), look.hint.line);
        lines.entry(line).or_default().push(number);
    }
    let mut places = vec![None; looks.len()];
    for ((_, line), numbers) in lines {
        let Some(line) = looks[numbers[0]].text.line_text(line) else {
            continue;
        };
        if let [number] = numbers[..] {
            // Faster than the look for many names.
            let look = &looks[number];
            places[number] = place_in(line, &look.hint.name, look.from());
            continue;
        }
        let sought: Vec<Sought<'_>> = numbers
            .iter()
            .map(|&number| Sought {
                name: &looks[number].hint.name,
                from: looks[number].from(),
            })
            .collect();
        for (number, place) in numbers.into_iter().zip(places_alone(line, &sought)) {
            places[number] = place;
        }
    }
    places
}

/// Where `name` stands alone in `line`: the first place at or after the
/// column `from`, else the first of all. The line, which may be a
/// whole file, is gone through once.
fn place_in(line: &str, name: &str, from: usize) -> Option<Place> {
    let mut first = None;
    // The last place, and its column.
    let (mut last, mut col) = (0, 1);
    for (at, _) in line.match_indices(name) {
        if !stands_alone(line, at, name) {
            continue;
        }
        col += line[last..at].chars().count();
        last = at;
        let place = Place { offset: at, col };
        if col >= from {
            return Some(place);
        }
        first.get_or_insert(place);
    }
    first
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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// The column of the index is in characters, and the place in bytes.
    #[test]
    fn a_name_is_at_the_first_place_from_the_column_or_the_first_of_all() {
        let line = "éa ab é a(a)";
        for (from, place) in [(1, 10), (9, 10), (10, 12), (11, 12), (12, 10)] {
            let found = place_in(line, "a", from).map(|place| place.offset);
            assert_eq!(found, Some(place), "{from}");
        }
        assert_eq!(place_in(line, "b", 1), None);
    }

    /// An index may name any file of the project, and this one says it
    /// has no bytes and gives them without end.
    #[test]
    fn guard_a_file_without_an_end_has_no_text() {
        let root = paths::canonicalize("/proc/self").unwrap();
        let sight = Sight::default();
        assert!(read_under(&sight, &root, &root.join("pagemap")).is_none());
        let small = read_under(&sight, &root, &root.join("status")).unwrap();
        assert!(small.text().starts_with("Name:"));
    }
}
