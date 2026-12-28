//! The session's symbol index, built by a job (`docs/command-api.md`,
//! Jobs; `docs/architecture.md`, Symbols; P50). `sym.index` starts the
//! job and `sym.search` answers from what the last one left.
//!
//! **The worker** walks the root by the ignore rules
//! (`pathlamp_fs::walk_within`, which it stops when the job is
//! cancelled) and gives each file an entry as the walk comes to it. A file whose
//! modification time and size are those of the index it starts from is
//! taken from it unread; any other is read, parsed as the viewer
//! parses a source file, so that a line too long to highlight is
//! skipped here as it is there, and put to the symbol source. A file
//! with no language the source covers has an entry with no symbols,
//! so it is not read again either; a file that cannot be read has no
//! entry, so the next job tries it again, and counts among the job's
//! `files`, which are those walked. Every [`PROGRESS_INTERVAL`] files
//! the worker publishes `sym.progressed` with the files and symbols so
//! far; between files it looks for cancellation.
//!
//! **What it starts from.** The session's own index when that is of
//! the same root, source and long-line threshold ([`found_by`]), else
//! the cache of the root
//! (`pathlamp_index::cache`), else nothing; nothing with `rebuild`.
//! The cache is written when the walk is done and never by a cancelled
//! job; a cache that cannot be written is not an error, the index is
//! in the session all the same.
//!
//! **Installing.** The worker never touches the session: it leaves the
//! index for the hook the job has with [`Jobs::when_done`], which
//! moves it into the [`Indexing`] slot on the main thread when the job
//! is collected, as a document's symbols are stored
//! ([`highlight`](crate::highlight)). The job's result is four
//! numbers. One root per session: a second root's index replaces the
//! first.
//!
//! [`Jobs::when_done`]: crate::jobs::Jobs::when_done

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use pathlamp_command::Error;
use pathlamp_config::DEFAULT_MAX_FILE_SIZE;
use pathlamp_fs::WalkOptions;
use pathlamp_highlight::RuleSet;
use pathlamp_index::{
    FileEntry, Index, SourceName, Sources, Stamp, SymbolSource, UserQuery, cache, located,
};
use pathlamp_model::{Document, Symbol};
use pathlamp_platform::regular::{self, Patience};
use pathlamp_text::TextStore;
use serde_json::{Value, json};

use crate::jobs::{Done, Work, Worker};

/// How many files lie between two `sym.progressed` events.
const PROGRESS_INTERVAL: usize = 50;

/// A hook the worker calls before it reads its first file; a test
/// holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// The session's indexing: its symbol source, loaded on first use,
/// where its cache is, the index the last finished job left and the
/// job running now.
#[derive(Default)]
pub(crate) struct Indexing {
    /// `None`, which a new session has: nowhere, so nothing is cached
    /// until the owner of the session sets it.
    cache_dir: Option<PathBuf>,
    source: Arc<OnceLock<Arc<dyn SymbolSource>>>,
    /// The symbol rules the chooser's scope tier reads with; `None`:
    /// the shipped.
    rules: Option<Arc<RuleSet>>,
    /// The user's tags queries the chooser takes over the bundled ones.
    queries: Vec<UserQuery>,
    /// Whether `source` was set with [`set_source`](Indexing::set_source)
    /// and so stays when the rules change.
    custom: bool,
    /// Shared with the jobs' completion hooks, which run on the main
    /// thread as every other user of it does: the lock is never
    /// contended.
    installed: Arc<Mutex<Option<Installed>>>,
    /// The number of the last job started, and the root it indexes.
    job: Option<(u64, PathBuf)>,
    hold: Option<Hold>,
}

/// An index, and what it is the index of.
#[derive(Clone)]
struct Installed {
    /// Canonical.
    root: PathBuf,
    /// What found the symbols: see [`found_by`].
    source: String,
    index: Arc<Index>,
}

impl Indexing {
    /// Sets where the cache is; `None` for nowhere.
    pub(crate) fn set_cache_dir(&mut self, cache_dir: Option<PathBuf>) {
        self.cache_dir = cache_dir;
    }

    /// Sets what every worker calls before it reads its first file.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }

    /// Sets the source that reads the files.
    pub(crate) fn set_source(&mut self, source: Arc<dyn SymbolSource>) {
        self.source = Arc::new(OnceLock::from(source));
        self.custom = true;
    }

    /// Puts `rules` and the user's tags `queries` in effect: the
    /// chooser is built again with them when next needed, and its id is
    /// then another, so the index held is of another source and answers
    /// nothing.
    pub(crate) fn set_rules(&mut self, rules: Arc<RuleSet>, queries: &[UserQuery]) {
        let same = self.queries == queries
            && self
                .rules
                .as_ref()
                .is_some_and(|held| held.files() == rules.files());
        self.rules = Some(rules);
        self.queries = queries.to_vec();
        if !same && !self.custom {
            self.source = Arc::default();
        }
    }

    fn loader(&self) -> impl FnOnce() -> Arc<dyn SymbolSource> + use<> {
        let rules = self.rules.clone();
        let queries = self.queries.clone();
        move || load(rules.as_deref(), &queries)
    }

    fn cache_dir(&self) -> Option<PathBuf> {
        self.cache_dir.clone()
    }

    fn installed(&self) -> Option<Installed> {
        self.installed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The number of the last `sym.index` job started, running or not.
    pub(crate) fn job(&self) -> Option<u64> {
        self.job.as_ref().map(|(number, _)| *number)
    }

    /// The root the last `sym.index` job started indexes.
    pub(crate) fn last_root(&self) -> Option<PathBuf> {
        self.job.as_ref().map(|(_, root)| root.clone())
    }

    /// The number of the last job started, when it indexes the
    /// canonical `root`.
    pub(crate) fn job_of(&self, root: &Path) -> Option<u64> {
        self.job
            .as_ref()
            .filter(|(_, indexed)| indexed == root)
            .map(|(number, _)| *number)
    }

    /// Notes that job `number` is the one indexing now, and `root`
    /// what it indexes.
    pub(crate) fn started(&mut self, number: u64, root: PathBuf) {
        self.job = Some((number, root));
    }

    /// The work of a job that indexes the tree at the canonical `root`,
    /// and the hook that installs its index when it is collected.
    /// `threshold` is the length from which a line is not highlighted.
    pub(crate) fn plan(&mut self, root: PathBuf, rebuild: bool, threshold: usize) -> (Work, Done) {
        let cache_dir = self.cache_dir();
        let source = Arc::clone(&self.source);
        let load = self.loader();
        let hold = self.hold.clone();
        let previous = self.installed().filter(|_| !rebuild);
        let built: Arc<Mutex<Option<Installed>>> = Arc::default();
        let work = {
            let built = Arc::clone(&built);
            move |worker: &Worker| {
                if let Some(hold) = hold {
                    hold();
                }
                let source = source.get_or_init(load);
                let plan = Plan {
                    root: &root,
                    rebuild,
                    threshold,
                    cache_dir: cache_dir.as_deref(),
                    source: source.as_ref(),
                };
                let (result, index) = plan.run(previous.as_ref(), worker)?;
                *built.lock().unwrap_or_else(|e| e.into_inner()) = Some(Installed {
                    source: found_by(source.as_ref(), threshold),
                    index: Arc::new(index),
                    root,
                });
                Ok(result)
            }
        };
        let installed = Arc::clone(&self.installed);
        let done = move || {
            let built = built.lock().unwrap_or_else(|e| e.into_inner()).take();
            if built.is_some() {
                *installed.lock().unwrap_or_else(|e| e.into_inner()) = built;
            }
        };
        (Box::new(work), Box::new(done))
    }

    /// The session's index of the tree at the canonical `root`; `None`
    /// when it has none, or one of another root, or one found by
    /// another source (other rules) or with another long-line
    /// `threshold` ([`found_by`]). With `read_cache`, a session in
    /// which no `sym.index` has been started takes the cache of the
    /// tree, when there is one made by the same, as its index: what
    /// `pathlamp run sym.search` answers from after another process
    /// indexed. The cache is read here, in the calling thread, once
    /// per root; a caller in a session with a main loop does not ask
    /// for it.
    pub(crate) fn index(
        &mut self,
        root: &Path,
        threshold: usize,
        read_cache: bool,
    ) -> Option<Arc<Index>> {
        let load = self.loader();
        let source = found_by(self.source.get_or_init(load).as_ref(), threshold);
        if let Some(installed) = self
            .installed()
            .filter(|installed| installed.root == root && installed.source == source)
        {
            return Some(installed.index);
        }
        if !read_cache || self.job.is_some() {
            return None;
        }
        let cache_dir = self.cache_dir()?;
        let index = Arc::new(cache::load(&cache_dir, root, &source)?);
        *self.installed.lock().unwrap_or_else(|e| e.into_inner()) = Some(Installed {
            root: root.to_owned(),
            source,
            index: Arc::clone(&index),
        });
        Some(index)
    }
}

/// What an index is valid for, in a session and in the cache's
/// header: the source that found the symbols, and the length from
/// which a line was kept from it. An index found otherwise has other
/// symbols, and nothing is taken from it.
fn found_by(source: &dyn SymbolSource, threshold: usize) -> String {
    format!("{}/long-line-{threshold}", source.id())
}

/// The symbol source of a session: the chooser, its scope tier over
/// `rules`, the shipped ones without.
fn load(rules: Option<&RuleSet>, queries: &[UserQuery]) -> Arc<dyn SymbolSource> {
    let rules = rules.cloned().unwrap_or_else(RuleSet::shipped);
    Arc::new(Sources::with_queries(rules, queries).0)
}

/// What one job indexes, and how.
struct Plan<'a> {
    root: &'a Path,
    rebuild: bool,
    threshold: usize,
    cache_dir: Option<&'a Path>,
    source: &'a dyn SymbolSource,
}

impl Plan<'_> {
    /// The worker: returns the job's result and the index. `previous`
    /// is the session's index when the job started.
    fn run(&self, previous: Option<&Installed>, worker: &Worker) -> Result<(Value, Index), Error> {
        let id = found_by(self.source, self.threshold);
        let from_session = previous
            .filter(|installed| installed.root == self.root && installed.source == id)
            .map(|installed| installed.index.as_ref());
        let from_disk = match (from_session, self.cache_dir) {
            (None, Some(dir)) if !self.rebuild => cache::load(dir, self.root, &id),
            _ => None,
        };
        let known = from_session.or(from_disk.as_ref());

        let mut index = Index::new();
        let (mut cached, mut symbols) = (0, 0);
        let mut files = 0_usize;
        let patience = Patience::default();
        let walk = pathlamp_fs::walk_within(
            self.root,
            WalkOptions::default(),
            None,
            patience.clone(),
            || !worker.is_cancelled(),
        );
        for file in walk {
            cancelled(worker)?;
            files += 1;
            let path = file.to_string_lossy();
            // A file that cannot be read now has no entry: the next
            // job tries it again.
            let Ok(metadata) = fs::metadata(&file) else {
                continue;
            };
            let stamp = Stamp::of(&metadata);
            let entry = match known.and_then(|known| known.file(&path)) {
                Some(entry) if entry.stamp == stamp => {
                    cached += 1;
                    entry.clone()
                }
                _ => match self.extract(&path, &patience) {
                    Some((source, symbols)) => FileEntry {
                        stamp,
                        source,
                        symbols,
                    },
                    None => continue,
                },
            };
            symbols += entry.symbols.len();
            index.insert(&path, entry);
            if files.is_multiple_of(PROGRESS_INTERVAL) {
                worker.progress(json!({"files": files, "symbols": symbols}));
            }
        }
        cancelled(worker)?;
        if let Some(dir) = self.cache_dir
            && from_disk.as_ref() != Some(&index)
        {
            // The index is whole without its cache: the next job reads
            // the files again, that is all.
            let _ = cache::save(dir, self.root, &id, &index);
        }
        let result = json!({
            "root": self.root.to_string_lossy(),
            "files": files,
            "symbols": symbols,
            "cached": cached,
        });
        Ok((result, index))
    }

    /// The symbols of the file at `path`, and which source read it:
    /// none for a file with no language, or one the source does not
    /// cover; `None` for a file that cannot be read, or is larger than a
    /// project search reads by default.
    fn extract(
        &self,
        path: &str,
        patience: &Patience,
    ) -> Option<(Option<SourceName>, Vec<Symbol>)> {
        let bytes = regular::read_within(Path::new(path), DEFAULT_MAX_FILE_SIZE, patience).ok()?;
        let text = TextStore::from_bytes(&bytes);
        if pathlamp_source::detect_language(path, text.text()).is_none() {
            return Some((None, Vec::new()));
        }
        let document = pathlamp_source::parse(path, text, self.threshold);
        let language = document.language.as_deref().unwrap_or_default();
        let Some(spans) = self.source.symbols(path, language, &unguarded(&document)) else {
            return Some((None, Vec::new()));
        };
        let source = self.source.which(language);
        Some((source, located(path, &document.text, spans)))
    }
}

/// 1005 once the job has been cancelled.
fn cancelled(worker: &Worker) -> Result<(), Error> {
    if worker.is_cancelled() {
        return Err(Error::cancelled("job.cancelled", "indexing was cancelled"));
    }
    Ok(())
}

/// The text of a `source` document as a symbol source gets it: each
/// guarded line, which the highlighter never sees, is blank, and every
/// offset is where it was.
pub(crate) fn unguarded(document: &Document) -> Cow<'_, str> {
    let text = document.text.text();
    if !document.blocks.iter().any(|block| block.guarded) {
        return Cow::Borrowed(text);
    }
    let mut blanked = text.to_owned();
    for block in document.blocks.iter().filter(|block| block.guarded) {
        let line = block.source.start.offset..block.source.end.offset;
        let blank = " ".repeat(line.len());
        blanked.replace_range(line, &blank);
    }
    Cow::Owned(blanked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_of_a_root_is_the_last_one_started_for_it_and_none_for_another() {
        let mut indexing = Indexing::default();
        assert_eq!(indexing.job_of(Path::new("/a")), None);
        indexing.started(7, PathBuf::from("/a"));
        assert_eq!(indexing.job_of(Path::new("/a")), Some(7));
        assert_eq!(indexing.job_of(Path::new("/b")), None);
        indexing.started(9, PathBuf::from("/b"));
        assert_eq!(indexing.job_of(Path::new("/a")), None);
        assert_eq!(indexing.job_of(Path::new("/b")), Some(9));
    }
}
