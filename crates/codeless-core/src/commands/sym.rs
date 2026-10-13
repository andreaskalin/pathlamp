//! `sym.*`: the symbols of source code (`docs/architecture.md`,
//! Symbols; P50). An open `source` document is answered from what its
//! highlighting job extracted, so no command parses it a second time
//! on the main thread; a file that is not open is extracted in the
//! calling thread, which is what `codeless run` wants.
//!
//! `sym.index` is a job that indexes a whole project
//! ([`index`](crate::index)); `sym.search` finds definitions by name in
//! that index and in the open documents.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_highlight::resolve_language;
use codeless_index::Match;
use codeless_model::{Document, DocumentKind, Symbol, SymbolRole};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc::{current, long_line_threshold, parse, resolve_lenient};
use super::fs::project_root;
use super::open::Open;
use crate::highlight::{Highlights, symbol_source};
use crate::index::Indexing;
use crate::jobs::{Handle, Jobs, State, number};
use crate::symbols::{Definition, Outline, Source};

#[derive(Deserialize, JsonSchema)]
struct OutlineParams {
    /// The file. Omitted: the current document.
    #[serde(default)]
    path: Option<String>,
}

/// What an outline was asked of.
pub(super) enum Asked {
    /// A `source` document, open or not: its outline.
    Source(Outline),
    /// Anything else. The file `path` named, parsed by its kind; `None`
    /// when no path was given, for the current document.
    Other(Option<Box<Document>>),
}

/// Whose outline `path` asks for (`None`: the current document's), and
/// the outline itself when that is a `source` document: from the
/// session for an open one, also when `path` names it, and extracted
/// here for a file that is not open. The errors are those of `doc.parse`,
/// and `1001 doc.no_current` without a path and a current document.
pub(super) fn asked(context: &mut Context<'_, Open>, path: Option<&str>) -> Result<Asked, Error> {
    let threshold = long_line_threshold(context);
    let rules = highlights(context).rules();
    let open = context.state_mut();
    let open_source = match path {
        None => Some(current(open)?),
        Some(path) => open.get(path).or_else(|| open.get(&resolve_lenient(path))),
    }
    .filter(|document| document.kind == DocumentKind::Source)
    .map(|document| {
        (
            document.path.clone(),
            document.revision,
            symbol_source(document, &rules),
        )
    });
    Ok(match (open_source, path) {
        (Some((path, revision, source)), _) => {
            let outline = highlights(context).outline(&path, revision, source);
            if !outline.complete {
                extract(context, &path, revision);
            }
            Asked::Source(outline)
        }
        (None, None) => Asked::Other(None),
        (None, Some(path)) => {
            let document = parse(path, threshold)?;
            if document.kind == DocumentKind::Source {
                Asked::Source(highlights(context).extract(&document, threshold))
            } else {
                Asked::Other(Some(Box::new(document)))
            }
        }
    })
}

/// Has the symbols of the open document at `path` extracted, for an
/// outline that was asked for before they were: starts the document's
/// highlighting job, unless one is running or an outline has started
/// one for this `revision` before. Whoever asked hears `sym.upgraded`
/// when the main loop collects it.
fn extract(context: &mut Context<'_, Open>, path: &str, revision: u64) {
    let running = highlights(context).job(path);
    if running.is_some_and(|job| jobs(context).table().state(job) == Some(State::Running)) {
        return;
    }
    if !highlights(context).first_ask(path, revision) {
        return;
    }
    let Some(document) = context.state_mut().get(path).cloned() else {
        return;
    };
    let threshold = long_line_threshold(context);
    let plan = highlights(context).plan(document, threshold, None);
    let (_, started) = plan.spawn(jobs(context));
    highlights(context).started(started);
}

fn highlights<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Highlights {
    context
        .other_state::<Highlights>()
        .expect("the highlighting slot is inserted at registration")
}

#[derive(Deserialize, JsonSchema)]
struct RulesParams {
    /// The language, such as `rust`. Omitted: the current document's.
    #[serde(default)]
    language: Option<String>,
}

/// The rule file in effect for a language.
#[derive(Serialize, JsonSchema)]
struct RuleFile {
    /// The language id the file is for.
    language: &'static str,
    /// `builtin`, or the path of the user's file.
    source: String,
    /// The file's text.
    rules: String,
}

/// The rule file of the language `p` names, else of the current
/// document: the user's over the shipped one.
fn rule_file(context: &mut Context<'_, Open>, p: RulesParams) -> Result<RuleFile, Error> {
    let name = match p.language {
        Some(name) => name,
        None => context
            .state_mut()
            .current()
            .and_then(|document| document.language.clone())
            .unwrap_or_default(),
    };
    let rules = highlights(context).rules();
    let language = resolve_language(&name).filter(|language| rules.has(*language));
    let (Some(language), Some(text)) = (language, language.and_then(|l| rules.text(l))) else {
        return Err(
            Error::not_found("sym.no_rules", format!("no symbol rules for `{name}`"))
                .with_data("language", name.into()),
        );
    };
    Ok(RuleFile {
        language: language.as_str(),
        source: rules
            .origin(language)
            .map_or_else(|| "builtin".to_owned(), str::to_owned),
        rules: text.to_owned(),
    })
}

#[derive(Deserialize, JsonSchema)]
struct IndexParams {
    /// The directory to index. Omitted: the project root of the
    /// current document, else of the working directory.
    #[serde(default)]
    path: Option<String>,
    /// Read every file again, whatever the cache holds.
    #[serde(default)]
    rebuild: bool,
}

/// How `sym.search` compares names.
#[derive(Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Matching {
    /// The name itself.
    #[default]
    Exact,
    /// Every name that starts with `name`.
    Prefix,
}

#[derive(Deserialize, JsonSchema)]
struct SearchParams {
    /// The name to find, or with `match=prefix` its start.
    name: String,
    /// `exact` or `prefix`.
    #[serde(default, rename = "match")]
    matching: Matching,
    /// How many definitions to return at most.
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    100
}

#[derive(Serialize, JsonSchema)]
struct SearchResult {
    /// The definitions, by name, then path, then position.
    symbols: Vec<Definition>,
    /// False while `sym.index` runs or has not run for the root of
    /// the project searched: the open documents, and an older index
    /// of that root if there is one, were searched.
    complete: bool,
}

/// The root `sym.index` indexes, canonical: `path`, which must be a
/// directory, or the project root of the current document, else of the
/// working directory.
fn index_root(open: &Open, path: Option<&str>) -> Result<PathBuf, Error> {
    let Some(path) = path else {
        return Ok(default_root(open));
    };
    let root = std::fs::canonicalize(path).map_err(|e| {
        let message = format!("cannot index `{path}`: {e}");
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::not_found("sym.root_not_found", message)
        } else {
            Error::not_permitted("sym.unreadable", message)
        }
        .with_data("path", path.into())
    })?;
    if !root.is_dir() {
        return Err(Error::not_permitted(
            "sym.not_a_directory",
            format!("cannot index `{path}`: it is not a directory"),
        )
        .with_data("path", path.into()));
    }
    Ok(root)
}

/// The project root of the current document, else of the working
/// directory, canonical where it exists.
fn default_root(open: &Open) -> PathBuf {
    let root = match open.current() {
        Some(document) => project_root(Path::new(&document.path)),
        None => project_root(&std::env::current_dir().unwrap_or_default()),
    };
    std::fs::canonicalize(&root).unwrap_or(root)
}

/// Starts the job that indexes `root`; one already indexing is
/// cancelled first.
fn start_index(context: &mut Context<'_, Open>, root: PathBuf, rebuild: bool) -> Handle {
    let threshold = long_line_threshold(context);
    let slot = indexing(context);
    let before = slot.job();
    let (work, done) = slot.plan(root, rebuild, threshold);
    let jobs = jobs(context);
    if let Some(before) = before {
        jobs.cancel(before);
    }
    let handle = jobs.spawn("sym.index", work);
    if let Some(started) = number(&handle.job) {
        jobs.when_done(started, done);
        indexing(context).started(started);
    }
    handle
}

/// The definitions `p` asks for: those of the open documents whose
/// highlighting jobs have extracted them, and those the index has for
/// every other file. The project asked about is that of the current
/// document, else of the working directory: an index of another root
/// is not searched, and the answer is then not complete.
fn search(context: &mut Context<'_, Open>, p: &SearchParams) -> SearchResult {
    let wanted = |symbol: &Symbol| {
        symbol.role == SymbolRole::Definition
            && match p.matching {
                Matching::Exact => symbol.name == p.name,
                Matching::Prefix => symbol.name.starts_with(&p.name),
            }
    };
    let open = context.state_mut();
    let root = default_root(open);
    let documents: Vec<(String, u64)> = open
        .documents()
        .iter()
        .filter(|document| document.kind == DocumentKind::Source)
        .map(|document| (document.path.clone(), document.revision))
        .collect();
    // An open document answers for itself once its symbols are
    // extracted: they are those of the text the reader sees.
    let extracted = highlights(context);
    let mut opened = HashSet::new();
    let mut found = Vec::new();
    for (path, revision) in &documents {
        if let Some(symbols) = extracted.symbols_where(path, *revision, wanted) {
            opened.insert(path.as_str());
            found.extend(symbols);
        }
    }

    // Reading a cache takes longer than a frame: only a session with
    // no loop to hold up does it here.
    let read_cache = !jobs(context).has_loop();
    let threshold = long_line_threshold(context);
    let slot = indexing(context);
    let job = slot.job();
    let index = slot.index(&root, threshold, read_cache);
    if let Some(index) = &index {
        let matching = match p.matching {
            Matching::Exact => Match::Exact,
            Matching::Prefix => Match::Prefix,
        };
        found.extend(
            index
                .lookup(&p.name, SymbolRole::Definition, matching)
                .filter(|symbol| !opened.contains(symbol.location.path.as_str()))
                .take(p.limit)
                .cloned(),
        );
    }
    found.sort_by(|a, b| {
        (&a.name, &a.location.path, a.location.pos.offset).cmp(&(
            &b.name,
            &b.location.path,
            b.location.pos.offset,
        ))
    });
    found.truncate(p.limit);
    let running = job.is_some_and(|job| jobs(context).table().state(job) == Some(State::Running));
    SearchResult {
        symbols: found.iter().map(Definition::of).collect(),
        complete: index.is_some() && !running,
    }
}

fn indexing<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Indexing {
    context
        .other_state::<Indexing>()
        .expect("the indexing slot is inserted at registration")
}

fn jobs<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Jobs {
    context
        .other_state::<Jobs>()
        .expect("the jobs slot is inserted at registration")
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Indexing::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.index",
            Layer::Primitive,
            Stability::Unstable,
            "Indexes the symbols of every text file under the directory \
             `path`, by the ignore rules, as a job: it returns the job's \
             handle at once. Without `path` the project root of the current \
             document is indexed, else that of the working directory. Every \
             fifty files `sym.progressed` says how many files and symbols \
             there are so far. The result is the `root`, the number of \
             `files` and `symbols`, and how many files were `cached`: taken \
             unread from the session's index or from the cache, because \
             their modification time and size had not changed. \
             `rebuild=true` reads every file again. The index is cached \
             under the user's cache directory when the job finishes, and is \
             the session's from then on: one root per session. A job \
             already indexing is cancelled. A `path` that does not exist is \
             1001, one that is no directory 1003.",
        ),
        |context: &mut Context<'_, Open>, p: IndexParams| {
            let root = index_root(context.state_mut(), p.path.as_deref())?;
            Ok::<_, Error>(start_index(context, root, p.rebuild))
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.search",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the definitions called `name`, or with `match=prefix` \
             those whose name starts with it, `limit` at most, by name, \
             then path, then position: from the session's index, and from \
             the open documents whose symbols have been extracted, so a \
             file just opened is found before anything is indexed. \
             The project searched is that of the current document, else of \
             the working directory: `complete` is false while `sym.index` \
             runs or has not run for its root, and an index of another root \
             is not searched. \
             Under `codeless run`, where it has not run in the process, the \
             answer comes from the cache of the project root of the current \
             document, else of the working directory, when an earlier \
             `sym.index` left one; a served session reads the cache only in \
             its `sym.index` job. Nothing matching is an empty list.",
        ),
        |context: &mut Context<'_, Open>, p: SearchParams| Ok::<_, Error>(search(context, &p)),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.rules",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the symbol rule file in effect for `language` (such \
             as `rust`; omitted: the language of the current document): \
             its `language`, its `source`, which is `builtin` for a file \
             shipped with codeless and the path of the file for one the \
             user wrote in `<config>/rules/<language>.toml`, and its text \
             as `rules`. A user's file replaces the shipped one whole. A \
             language without a rule file anywhere is 1001, \
             `sym.no_rules`.",
        ),
        |context: &mut Context<'_, Open>, p: RulesParams| rule_file(context, p),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.outline",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the definitions of a source file, or of the current \
             document when `path` is omitted, in source order: name, kind, \
             level and location. `source` says which symbol source found \
             them: `scopes`, or `none` for a language without symbol rules \
             and for a document that is no source code, which have no \
             symbols. An open document is answered from what its \
             highlighting job extracted: `complete` is false, with no \
             symbols, until that job has finished, and `sym.upgraded` then \
             carries the result. Asking starts the job when none is \
             running, once for a document and revision. A file that is not \
             open is extracted at once.",
        ),
        |context: &mut Context<'_, Open>, p: OutlineParams| {
            Ok(match asked(context, p.path.as_deref())? {
                Asked::Source(outline) => outline,
                Asked::Other(_) => Outline::complete(&[], Source::None),
            })
        },
    )
}
