//! `sym.*`: the symbols of source code (`docs/architecture.md`,
//! Symbols; P50). An open `source` document is answered from what its
//! highlighting job extracted, so no command parses it a second time
//! on the main thread; a file that is not open is extracted in the
//! calling thread, which is what `pathlamp run` wants.
//!
//! `sym.index` is a job that indexes a whole project
//! ([`index`](crate::index)); `sym.search` finds definitions by name in
//! that index and in the open documents, `sym.definition` goes to
//! the definitions of the name under the cursor and `sym.references`
//! lists its uses.
//!
//! **What `sym.definition` and `sym.references` trust.** The index may come from the cache,
//! a file the user can write: a candidate is offered only once its
//! position has been found in its file ([`checked`]), and the name
//! leaves this module only as [`flat`] makes it. Checking reads files
//! on the main thread: those of the first [`READ_AT_MOST`] candidates
//! and no more.
//!
//! **Tiers.** The files themselves are tier 1: the open documents and
//! the index. Every [`Provider`](pathlamp_index::Provider) the session
//! has is asked beside them, its hints [`locate`]d in their files, and
//! the answers [`merge`]d: a higher tier's candidates replace a lower
//! tier's, an empty answer leaves them (P82). Everything after the
//! merge is the same for every tier. `source` names the sources whose
//! candidates are in a result.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_data::Kind;
use pathlamp_fs::{LinePos, target_of};
use pathlamp_highlight::resolve_language;
use pathlamp_index::{
    Answered, Hint, Index, Match, Provider, Query, SourceName, SymbolSource, Tier, merge, rank,
    source_names,
};
use pathlamp_model::{Document, DocumentKind, Symbol, SymbolRole};
use pathlamp_platform::paths;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::doc::{
    current, load_noted, long_line_threshold, open_document, parse, read, resolve_lenient,
};
use super::fs::{canonical_root, default_root, resolve_written};
use super::nav::{START, position};
use super::open::Open;
use super::providers::{Hints, Providers, Ran, Reply, Said, Texts, locate, run_later};
use super::search::{Entry, flat, results_document};
use crate::config_files::ConfigLoad;
use crate::data_outline::data_kind;
use crate::highlight::{Highlights, symbol_source};
use crate::index::Indexing;
use crate::jobs::{Handle, Jobs, State, id, number};
use crate::links::Known;
use crate::reading;
use crate::symbols::{Definition, Outline, Source};

mod calls;
mod fill;

pub use fill::FilledList;
pub(crate) use fill::fill as fill_list;
pub(super) use fill::forget as forget_list;
use fill::{Question, Unfinished};

#[derive(Deserialize, JsonSchema)]
struct OutlineParams {
    /// The file; `-` is standard input, as `doc.text` reads it.
    /// Omitted: the current document.
    #[serde(default)]
    path: Option<String>,
}

/// A document of data an outline was asked of.
pub(super) enum Data {
    /// An open document, by path and revision.
    Open(String, u64, Kind),
    /// A file that is not open, parsed.
    Parsed(Arc<Document>, Kind),
}

/// What an outline was asked of.
pub(super) enum Asked {
    /// An open document that is the text of a large file, which a job parses:
    /// its outline is not known yet, and none is made of the text.
    Unparsed,
    /// A `source` document, open or not: its outline.
    Source(Outline),
    /// A JSON, JSON Lines or XML document: its outline is its keys or
    /// elements, not symbols.
    Data(Data),
    /// Anything else. The open document `path` named, or else the file
    /// it named, parsed by its kind; `None` when no path was given, for
    /// the current document.
    Other(Option<Arc<Document>>),
}

/// Whose outline `path` asks for (`None`: the current document's), and
/// the outline itself when that is a `source` document: from the
/// session for an open one, also when `path` names it, and extracted
/// here for a file that is not open. Another open document named by
/// `path` (a diff, a results document, a file not reloaded since it
/// changed) is given as it is open. The errors are those of `doc.parse`,
/// and `1001 doc.no_current` without a path and a current document.
pub(super) fn asked(context: &mut Context<'_, Open>, path: Option<&str>) -> Result<Asked, Error> {
    let threshold = long_line_threshold(context);
    let sources = highlights(context).sources();
    let open = context.state_mut();
    let named = match path {
        None => Some(current(open)?),
        Some(path) => open_document(open, path),
    };
    let named = named.cloned();
    if let Some(document) = &named
        && reading::reading(context.registry_mut(), &document.path).is_some()
    {
        return Ok(Asked::Unparsed);
    }
    let named = named.as_ref();
    let open = context.state_mut();
    if let Some(document) = named
        && let Some(kind) = data_kind(document)
    {
        return Ok(Asked::Data(Data::Open(
            document.path.clone(),
            document.revision,
            kind,
        )));
    }
    if let (Some(document), Some(_)) = (named, path)
        && document.kind != DocumentKind::Source
    {
        return Ok(Asked::Other(Some(Arc::clone(document))));
    }
    let open_source = named
        .filter(|document| document.kind == DocumentKind::Source)
        .map(|document| {
            (
                document.path.clone(),
                document.revision,
                symbol_source(document, &sources),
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
            let document = parse(open, path, threshold)?;
            if let Some(kind) = data_kind(&document) {
                Asked::Data(Data::Parsed(document, kind))
            } else if document.kind == DocumentKind::Source {
                Asked::Source(highlights(context).extract(&document, threshold))
            } else {
                Asked::Other(Some(document))
            }
        }
    })
}

/// Has the symbols of the open document at `path` extracted, for an
/// outline that was asked for before they were: starts the document's
/// highlighting job, unless one is running for this `revision` or an
/// outline has started one for it before. One of an older revision is
/// cancelled: what it makes is of no use. Whoever asked hears
/// `sym.upgraded` when the main loop collects it.
fn extract(context: &mut Context<'_, Open>, path: &str, revision: u64) {
    let running = highlights(context).job(path, revision);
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
    /// The tags query in effect, with the feature `tree-sitter` and a
    /// grammar for the language.
    #[serde(skip_serializing_if = "Option::is_none")]
    query: Option<String>,
    /// `builtin`, or the path of the user's query file.
    #[serde(skip_serializing_if = "Option::is_none")]
    query_source: Option<String>,
    /// The grammar crate and its version, as `tree-sitter-rust 0.24.2`.
    #[serde(skip_serializing_if = "Option::is_none")]
    grammar: Option<String>,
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
    let query = highlights(context).sources().query(language.as_str());
    Ok(RuleFile {
        language: language.as_str(),
        source: rules
            .origin(language)
            .map_or_else(|| "builtin".to_owned(), str::to_owned),
        rules: text.to_owned(),
        query_source: query
            .as_ref()
            .map(|q| q.origin.clone().unwrap_or_else(|| "builtin".to_owned())),
        grammar: query.as_ref().map(|q| q.grammar.clone()),
        query: query.map(|q| q.text),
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
    /// The sources of the definitions, sorted and joined with `+`;
    /// `none` for no definition.
    source: String,
}

/// The root `sym.index` indexes, canonical: `path`, which must be a
/// directory, or the project root of the current document, else of the
/// working directory.
fn index_root(open: &Open, path: Option<&str>) -> Result<PathBuf, Error> {
    let Some(path) = path else {
        return Ok(default_root(open));
    };
    let root = paths::canonicalize(path).map_err(|e| {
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

/// The project root for a name looked up with no file given. On a line
/// (`line`, else the cursor's) of a `results` document,
/// [`project_in_list`], or for a list of no known project the root of the
/// last `sym.index` started, if any; anywhere else, [`default_root`].
fn root_here(open: &Open, line: Option<usize>, last_indexed: Option<&Path>) -> PathBuf {
    let Some(list) = open.current().filter(|d| d.kind == DocumentKind::Results) else {
        return default_root(open);
    };
    let line = line.or_else(|| open.location().map(|location| location.pos.line));
    project_in_list(open, &list.path, line.unwrap_or(START.line))
        .or_else(|| last_indexed.map(Path::to_path_buf))
        .unwrap_or_else(|| default_root(open))
}

/// The project root of the file that `line` of the `results` document
/// `document` links to; `None` for a line with no target, or one on
/// another server than the list is about.
fn root_of_entry(open: &Open, document: &Document, line: usize) -> Option<PathBuf> {
    let block = document.blocks.get(line.checked_sub(1)?)?;
    let link = block.spans.iter().find_map(|span| span.link.as_ref())?;
    let file = resolve_written(open.sight(), &link.target, open.written(document));
    // To find the root of a file is to look at it.
    (!file.unchecked).then(|| canonical_root(&file.path))
}

/// The project that a name on `line` of the open `results` document `path`
/// is looked up in: that of the file the line links to, else the one the
/// list was made for, or for a directory of. `None` for any other document,
/// and for a list of no known project.
pub(crate) fn project_in_list(open: &Open, path: &str, line: usize) -> Option<PathBuf> {
    let list = open.get(path).filter(|d| d.kind == DocumentKind::Results)?;
    root_of_entry(open, list, line).or_else(|| {
        // What is no path is the "directory" of a generated document.
        let made_for = open.project_of(path).filter(|made| made.is_absolute())?;
        Some(canonical_root(made_for))
    })
}

/// Starts the job that indexes `root`; one already indexing is
/// cancelled first.
fn start_index(registry: &mut Registry, root: PathBuf, rebuild: bool) -> Handle {
    let threshold = threshold(registry);
    let indexing = slot::<Indexing>(registry);
    let before = indexing.job();
    let (work, done) = indexing.plan(root.clone(), rebuild, threshold);
    let jobs = slot::<Jobs>(registry);
    if let Some(before) = before {
        jobs.cancel(before);
    }
    let handle = jobs.spawn("sym.index", work);
    if let Some(started) = number(&handle.job) {
        jobs.when_done(started, done);
        slot::<Indexing>(registry).started(started, root);
    }
    handle
}

/// The definitions `sym.search` and `sym.definition` found.
struct Found {
    /// In no order.
    symbols: Vec<Symbol>,
    /// The sources of each.
    origins: Origins,
    /// The texts read to locate a provider's hints, for checking.
    texts: Texts,
    /// The index of the root was asked and no `sym.index` job runs.
    complete: bool,
    /// The session has an index of the root.
    indexed: bool,
    /// The providers whose answer comes later, from a job.
    later: Vec<Arc<dyn Provider>>,
    /// What those that answered later said.
    heard: Option<Hints>,
}

/// Where the answers of the providers that answer later come from.
#[derive(Clone, Copy)]
enum Later<'a> {
    /// What a later job left for the query, if it is the one asked;
    /// anything else left for the root is dropped.
    Take,
    /// As `Take`, but the job that asked them has ended without an
    /// answer, and nobody asks them now.
    Unanswered,
    /// What a later job's providers have just said.
    Ran(&'a Hints),
}

/// The sources that had each candidate, by its file, offset and name.
#[derive(Default)]
struct Origins(HashMap<(String, usize, String), Vec<&'static str>>);

impl Origins {
    /// What a result gives in `source` for `symbols`.
    fn source<'a>(&self, symbols: impl IntoIterator<Item = &'a Symbol>) -> String {
        source_names(
            symbols
                .into_iter()
                .filter_map(|symbol| self.0.get(&key(symbol)))
                .flatten()
                .copied(),
        )
    }
}

/// What makes two candidates one.
fn key(symbol: &Symbol) -> (String, usize, String) {
    (
        symbol.location.path.clone(),
        symbol.location.pos.offset,
        symbol.name.clone(),
    )
}

/// The open `source` documents, each with its revision and the symbol
/// source that reads its language.
fn open_documents(registry: &mut Registry) -> Vec<(String, u64, Option<SourceName>)> {
    let sources = slot::<Highlights>(registry).sources();
    slot::<Open>(registry)
        .documents()
        .iter()
        .filter(|document| document.kind == DocumentKind::Source)
        .map(|document| {
            let source = document
                .language
                .as_deref()
                .and_then(|language| sources.which(language));
            (document.path.clone(), document.revision, source)
        })
        .collect()
}

/// The session's index of the project at the canonical `root`, if it
/// has one, and whether a `sym.index` job runs. Reading a cache takes
/// longer than a frame: only a session with no loop to hold up does it
/// here.
fn index_of(registry: &mut Registry, root: &Path) -> (Option<Arc<Index>>, bool) {
    let has_loop = slot::<Jobs>(registry).has_loop();
    let threshold = threshold(registry);
    let indexing = slot::<Indexing>(registry);
    let job = indexing.job();
    let index = indexing.index(root, threshold, !has_loop);
    let running =
        job.is_some_and(|job| slot::<Jobs>(registry).table().state(job) == Some(State::Running));
    (index, running)
}

/// The candidates tier 1 found, as one answer per symbol source.
fn tier_one_answers(tier_one: Vec<(Option<SourceName>, Symbol)>) -> Vec<Answered<Symbol>> {
    let mut answers: Vec<Answered<Symbol>> = Vec::new();
    for (source, symbol) in tier_one {
        let source = source.map_or("none", SourceName::as_str);
        match answers.iter_mut().find(|answer| answer.source == source) {
            Some(answer) => answer.candidates.push(symbol),
            None => answers.push(Answered {
                tier: Tier::Files,
                source,
                candidates: vec![symbol],
            }),
        }
    }
    answers
}

/// The symbols of `role` called `name`, as `matching` compares names,
/// in the project at the canonical `root`. Tier 1 is those of the open
/// documents whose highlighting jobs have extracted them, and at most
/// `limit` of those the index has for every other file; an index of
/// another root is not searched, and the answer is then not complete.
/// Every provider is asked too, at most `limit` of its hints located,
/// and the answers merged by tier.
fn symbols_named(
    registry: &mut Registry,
    root: &Path,
    name: &str,
    role: SymbolRole,
    matching: Matching,
    limit: usize,
    later: Later<'_>,
) -> Found {
    let wanted = |found: &str, found_role: SymbolRole| {
        found_role == role
            && match matching {
                Matching::Exact => found == name,
                Matching::Prefix => found.starts_with(name),
            }
    };
    let documents = open_documents(registry);
    // An open document answers for itself once its symbols are
    // extracted: they are those of the text the reader sees.
    let extracted = slot::<Highlights>(registry);
    let mut opened = HashSet::new();
    let mut tier_one: Vec<(Option<SourceName>, Symbol)> = Vec::new();
    for (path, revision, source) in &documents {
        let symbols = extracted.symbols_where(path, *revision, |s| wanted(&s.name, s.role));
        if let Some(symbols) = symbols {
            opened.insert(path.as_str());
            tier_one.extend(symbols.into_iter().map(|symbol| (*source, symbol)));
        }
    }

    let (index, running) = index_of(registry, root);
    if let Some(index) = &index {
        let matching = match matching {
            Matching::Exact => Match::Exact,
            Matching::Prefix => Match::Prefix,
        };
        tier_one.extend(
            index
                .lookup(name, role, matching)
                .filter(|symbol| !opened.contains(symbol.location.path.as_str()))
                .take(limit)
                .map(|symbol| {
                    let file = index.file(&symbol.location.path);
                    (file.and_then(|file| file.source), symbol.clone())
                }),
        );
    }

    let mut answers = tier_one_answers(tier_one);
    let query = match (matching, role) {
        (Matching::Prefix, _) => Query::Search {
            prefix: name.to_owned(),
            limit,
        },
        (Matching::Exact, SymbolRole::Definition) => Query::Definitions(name.to_owned()),
        (Matching::Exact, SymbolRole::Reference) => Query::References(name.to_owned()),
    };
    let wanted_hint = |hint: &Hint| wanted(&hint.name, hint.role);
    let Heard {
        texts,
        waiting,
        unlisted,
        heard,
        ..
    } = ask_providers(
        registry,
        root,
        &query,
        limit,
        later,
        &wanted_hint,
        &mut answers,
    );

    let (symbols, origins, _) = merged(answers, &unlisted);
    Found {
        symbols,
        origins,
        texts,
        complete: index.is_some() && !running,
        indexed: index.is_some(),
        later: waiting,
        heard,
    }
}

/// What the providers said, located.
struct Heard {
    /// The texts read to locate the hints.
    texts: Texts,
    /// The providers whose answer comes later, from a job.
    waiting: Vec<Arc<dyn Provider>>,
    /// How many more some providers counted than they listed.
    unlisted: HashMap<&'static str, usize>,
    /// Whether a provider whose answer comes later was asked, and its job
    /// has ended without one: it was cancelled, or the provider failed.
    unanswered: bool,
    /// What those that answered later said, now or for the same query
    /// before.
    heard: Option<Hints>,
}

/// Asks every provider of the project at the canonical `root` the
/// `query`, locates the hints that `wanted` accepts, at most `limit`
/// of each provider's, and adds each provider's candidates to
/// `answers`.
fn ask_providers(
    registry: &mut Registry,
    root: &Path,
    query: &Query,
    limit: usize,
    later: Later<'_>,
    wanted: &dyn Fn(&Hint) -> bool,
    answers: &mut Vec<Answered<Symbol>>,
) -> Heard {
    let has_loop = slot::<Jobs>(registry).has_loop();
    let sight = slot::<Open>(registry).sight().clone();
    let providers = slot::<Providers>(registry);
    let replies = providers.ask(&sight, root, query, !has_loop);
    let kept = match later {
        Later::Take | Later::Unanswered => providers.take(root, query),
        Later::Ran(hints) => Some(hints.clone()),
    };
    let mut waiting = Vec::new();
    let mut unanswered = false;
    let mut unlisted = HashMap::new();
    let mut texts = Texts::new(root, sight);
    let open = slot::<Open>(registry);
    for reply in replies {
        let Reply {
            provider,
            said,
            tagged,
        } = reply;
        let (hints, more) = match said {
            Said::Found(hints, more) => (hints, more),
            Said::Later => {
                let given = kept.as_ref().and_then(|kept| {
                    kept.iter()
                        .find(|(source, ..)| *source == provider.name())
                        .map(|(_, hints, more)| (hints.clone(), *more))
                });
                unanswered |= given.is_none() && !matches!(later, Later::Take);
                match (given, later) {
                    (Some(given), _) => given,
                    (None, Later::Ran(_)) => (Vec::new(), 0),
                    (None, Later::Take | Later::Unanswered) => {
                        waiting.push(provider);
                        continue;
                    }
                }
            }
        };
        if more > 0 {
            unlisted.insert(provider.name(), more);
        }
        let hints = hints
            .into_iter()
            .filter(|hint| wanted(hint))
            .take(limit.min(READ_AT_MOST))
            .collect();
        answers.push(Answered {
            tier: provider.tier(),
            source: provider.name(),
            candidates: locate(open, &mut texts, tagged, hints),
        });
    }
    Heard {
        texts,
        waiting,
        unlisted,
        unanswered,
        heard: kept,
    }
}

/// The candidates of `answers` merged by tier, with the sources of
/// each, and how many more the providers whose candidates are in the
/// answer counted than they listed.
fn merged(
    answers: Vec<Answered<Symbol>>,
    unlisted: &HashMap<&'static str, usize>,
) -> (Vec<Symbol>, Origins, usize) {
    let merged = merge(answers, key);
    let mut origins = Origins::default();
    let mut given: HashSet<&'static str> = HashSet::new();
    let symbols = merged
        .candidates
        .into_iter()
        .map(|candidate| {
            given.extend(candidate.sources.iter().copied());
            origins.0.insert(key(&candidate.item), candidate.sources);
            candidate.item
        })
        .collect();
    let more = given.iter().filter_map(|source| unlisted.get(source)).sum();
    (symbols, origins, more)
}

/// The definitions `p` asks for, of the project of the current
/// document, else of the working directory.
fn search(context: &mut Context<'_, Open>, p: &SearchParams) -> SearchResult {
    let root = default_root(context.state_mut());
    let mut found = symbols_named(
        context.registry_mut(),
        &root,
        &p.name,
        SymbolRole::Definition,
        p.matching,
        p.limit,
        Later::Take,
    );
    found.symbols.sort_by(|a, b| {
        (&a.name, &a.location.path, a.location.pos.offset).cmp(&(
            &b.name,
            &b.location.path,
            b.location.pos.offset,
        ))
    });
    found.symbols.truncate(p.limit);
    SearchResult {
        symbols: found.symbols.iter().map(Definition::of).collect(),
        complete: found.complete,
        source: found.origins.source(&found.symbols),
    }
}

/// A name, or where to read one: the parameters of `sym.definition`.
#[derive(Deserialize, JsonSchema)]
struct NameParams {
    /// The name. Omitted: the identifier at the position.
    #[serde(default)]
    name: Option<String>,
    /// The file of the position; `-` is standard input, as `doc.text`
    /// reads it. Omitted: the current document.
    #[serde(default)]
    path: Option<String>,
    /// The position's 1-based line. Omitted: the session cursor in the
    /// current document, the start of the file `path` names.
    #[serde(default)]
    line: Option<usize>,
    /// The position's 1-based column; needs `line`. Default 1.
    #[serde(default)]
    col: Option<usize>,
}

/// What a command was asked about with [`NameParams`].
#[derive(Clone)]
struct Named {
    name: String,
    /// The file the reader is in: that of the position, else the
    /// current document.
    from: Option<String>,
    /// The project root of that file, else of the working directory,
    /// canonical.
    root: PathBuf,
}

/// The name `p` gives or points at. With no `name`, the identifier at
/// the position is read from the open document, else from the file;
/// none there is 1002 `sym.no_identifier`. The errors of the position
/// are those of `nav.goto`, and 1001 `doc.no_current` with neither a
/// `name`, a `path` nor a current document.
fn named(open: &Open, p: &NameParams, last_indexed: Option<&Path>) -> Result<Named, Error> {
    let file = p.path.as_deref().map(|path| resolve_lenient(open, path));
    let root = match &file {
        Some(file) => canonical_root(Path::new(file)),
        None => root_here(open, p.line, last_indexed),
    };
    let name = match &p.name {
        Some(name) => name.clone(),
        None => {
            let (text, cursor) = match &file {
                Some(file) => match open.get(file) {
                    Some(document) => (document.text.clone(), 0),
                    None => (read(open, file)?, 0),
                },
                None => {
                    let cursor = open.location().map_or(0, |location| location.pos.offset);
                    (current(open)?.text.clone(), cursor)
                }
            };
            let offset = position(&text, None, p.line, p.col)?.map_or(cursor, |pos| pos.offset);
            identifier_at(text.text(), offset)
                .ok_or_else(|| {
                    Error::nothing_to_do("sym.no_identifier", "no identifier at the position")
                })?
                .to_owned()
        }
    };
    Ok(Named {
        name,
        from: file.or_else(|| open.current().map(|document| document.path.clone())),
        root,
    })
}

/// The identifier the byte at `offset` of `text` is part of: the
/// longest run of letters, digits and `_` around it. `None` when the
/// character there is none of them, and at the end of the text.
fn identifier_at(text: &str, offset: usize) -> Option<&str> {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let (before, after) = text.split_at_checked(offset)?;
    let end = after.find(|c| !part(c)).unwrap_or(after.len());
    if end == 0 {
        return None;
    }
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| !part(*c))
        .map_or(0, |(at, c)| at + c.len_utf8());
    Some(&text[start..offset + end])
}

/// What `sym.definition` returns.
#[derive(Serialize, JsonSchema)]
pub(super) struct DefinitionResult {
    /// The name looked up, as it is safe to show.
    name: String,
    /// Its definitions, ranked: those in the reader's file, then in
    /// its directory, then the rest, each by path, then position.
    candidates: Vec<Symbol>,
    /// The one candidate was jumped to.
    followed: bool,
    /// False while `sym.index` runs or has not run for the project:
    /// the open documents were asked, and there may be more.
    complete: bool,
    /// The sources of the candidates, sorted and joined with `+`.
    source: String,
    /// The job that asks a provider whose answer comes later, while it
    /// runs: its result is this answer with the provider's, and
    /// `sym.upgraded` carries it.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
    /// `running`, beside `job`.
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<State>,
    /// What the answer still waits for while it is not `complete`:
    /// `index`, then the name of each provider whose later job runs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    waiting_for: Vec<String>,
}

/// How many candidates `sym.definition` checks against their files.
const READ_AT_MOST: usize = 200;

/// A candidate found where the index says it is, and its line there.
struct Checked {
    symbol: Symbol,
    line: String,
}

/// The `candidates` whose position is one of their file, in the order
/// given, each with the text of its line, as `texts` has the files:
/// an open document is its own text, any other file must be under the
/// project root. A candidate that fails any of it is left out: the
/// index may be a cache someone wrote by hand.
fn checked(open: &Open, texts: &mut Texts, candidates: Vec<Symbol>) -> Vec<Checked> {
    let mut kept = Vec::new();
    for symbol in candidates {
        let at = &symbol.location;
        let line = texts
            .get(open, &at.path)
            .filter(|text| text.offset_to_pos(at.pos.offset) == Ok(at.pos))
            .and_then(|text| text.line_text(at.pos.line));
        if let Some(line) = line {
            let line = line.trim().to_owned();
            kept.push(Checked { symbol, line });
        }
    }
    kept
}

/// Has the project at the canonical `root` indexed, as `sym.index`
/// does, unless a job is indexing it now. Only in a session with a
/// main loop, which collects the job: under `pathlamp run` the
/// process would end before the index is there.
fn ensure_index(registry: &mut Registry, root: &Path) {
    if !slot::<Jobs>(registry).has_loop() {
        return;
    }
    let job = slot::<Indexing>(registry).job_of(root);
    if job.is_some_and(|job| slot::<Jobs>(registry).table().state(job) == Some(State::Running)) {
        return;
    }
    start_index(registry, root.to_owned(), false);
}

/// What the session knows now of the project of the file at `path`,
/// for the identifiers of a document there: its index (the cache is
/// read in the calling thread only where no loop would be held up, as
/// [`symbols_named`] has it) and the definitions of the open `source`
/// documents whose symbols are extracted.
pub(super) fn known(registry: &mut Registry, path: &str) -> Known {
    let root = canonical_root(Path::new(path));
    let documents: Vec<(String, u64)> = registry
        .state::<Open>()
        .into_iter()
        .flat_map(Open::documents)
        .filter(|document| document.kind == DocumentKind::Source)
        .map(|document| (document.path.clone(), document.revision))
        .collect();
    let extracted = registry.state::<Highlights>();
    let mut open = HashSet::new();
    for (path, revision) in &documents {
        let wanted = |symbol: &Symbol| symbol.role == SymbolRole::Definition;
        if let Some(symbols) =
            extracted.and_then(|extracted| extracted.symbols_where(path, *revision, wanted))
        {
            open.extend(symbols.into_iter().map(|symbol| symbol.name));
        }
    }
    // A registry without the symbol commands has no index.
    let read_cache = registry
        .state::<Jobs>()
        .is_some_and(|jobs| !jobs.has_loop());
    let threshold = registry
        .state::<ConfigLoad>()
        .map_or(ConfigLoad::DEFAULT_LONG_LINE_THRESHOLD, |config| {
            config.long_line_threshold()
        });
    let index = registry
        .state_mut::<Indexing>()
        .and_then(|slot| slot.index(&root, threshold, read_cache));
    Known { index, open }
}

/// The definitions of `name` for a reader in the current document: as
/// `sym.definition` with that name and no path.
pub(super) fn definition_of_name(
    context: &mut Context<'_, Open>,
    name: &str,
) -> Result<DefinitionResult, Error> {
    let params = NameParams {
        name: Some(name.to_owned()),
        path: None,
        line: None,
        col: None,
    };
    let last = indexing(context).last_root();
    let named = named(context.state_mut(), &params, last.as_deref())?;
    definition_of(context, named)
}

/// `sym.definition`: see the command's description.
fn definition(context: &mut Context<'_, Open>, p: &NameParams) -> Result<DefinitionResult, Error> {
    let last = indexing(context).last_root();
    let named = named(context.state_mut(), p, last.as_deref())?;
    definition_of(context, named)
}

fn definition_of(context: &mut Context<'_, Open>, named: Named) -> Result<DefinitionResult, Error> {
    let threshold = long_line_threshold(context);
    let mut found = definitions(context.registry_mut(), &named, Later::Take);
    let mut awaited = None;
    if !found.indexed {
        ensure_index(context.registry_mut(), &named.root);
    }
    if !found.later.is_empty() {
        let later = std::mem::take(&mut found.later);
        found
            .result
            .waiting_for
            .extend(later.iter().map(|provider| provider.name().to_owned()));
        let query = Query::Definitions(named.name.clone());
        let handle = start_later(context, named.clone(), query, later);
        awaited = number(&handle.job);
        found.result.complete = false;
        found.result.job = Some(handle.job);
        found.result.state = Some(handle.state);
    }
    follow(context, &named, found, awaited, threshold)
}

/// The id of the `results` document `sym.definition` makes for `name`.
fn results_id(name: &str) -> String {
    format!("results:sym.definition:{name}")
}

/// The `results` document of `checked`, the definitions found.
fn definitions_document(name: &str, checked: &[Checked], root: &Path, unread: usize) -> Document {
    results_document(results_id(name), &entries(checked, root, unread, None))
}

/// What `sym.definition` found, before anything is jumped to.
struct Definitions {
    /// The answer, not followed.
    result: DefinitionResult,
    checked: Vec<Checked>,
    /// The candidates beyond those checked.
    unread: usize,
    /// The session has an index of the root.
    indexed: bool,
    /// The providers whose answer comes later.
    later: Vec<Arc<dyn Provider>>,
    /// What those that answered later said.
    heard: Option<Hints>,
}

impl Definitions {
    /// The `results` document of them, asked as `named`; `None` when there
    /// are none.
    fn document(&self, named: &Named) -> Option<Arc<Document>> {
        let name = &self.result.name;
        (!self.checked.is_empty())
            .then(|| definitions_document(name, &self.checked, &named.root, self.unread).into())
    }
}

/// The definitions of `named`'s name, ranked and checked, the answers
/// of the providers that answer later from `later`.
fn definitions(registry: &mut Registry, named: &Named, later: Later<'_>) -> Definitions {
    let Found {
        symbols: mut candidates,
        origins,
        mut texts,
        complete,
        indexed,
        later,
        heard,
    } = symbols_named(
        registry,
        &named.root,
        &named.name,
        SymbolRole::Definition,
        Matching::Exact,
        usize::MAX,
        later,
    );
    rank(&mut candidates, named.from.as_deref());
    let unread = candidates.len().saturating_sub(READ_AT_MOST);
    candidates.truncate(READ_AT_MOST);
    let checked = checked(slot::<Open>(registry), &mut texts, candidates);
    let source = origins.source(checked.iter().map(|candidate| &candidate.symbol));
    let name = flat(&named.name);
    Definitions {
        result: DefinitionResult {
            candidates: checked
                .iter()
                .map(|candidate| Symbol {
                    name: name.clone(),
                    ..candidate.symbol.clone()
                })
                .collect(),
            name,
            followed: false,
            complete,
            source,
            job: None,
            state: None,
            waiting_for: if complete {
                Vec::new()
            } else {
                vec!["index".to_owned()]
            },
        },
        checked,
        unread,
        indexed,
        later,
        heard,
    }
}

/// That `result` has no definition: 1001 `sym.not_found`, with `complete`
/// and any later job in its data.
fn none_found(result: &DefinitionResult) -> Error {
    let name = &result.name;
    let message = if result.complete {
        format!("no definition of `{name}`")
    } else if result.job.is_some() {
        format!("no definition of `{name}` yet: an external index is still asked")
    } else {
        format!("no definition of `{name}` yet: the project is not indexed")
    };
    let error = Error::not_found("sym.not_found", message)
        .with_data("name", name.as_str().into())
        .with_data("complete", result.complete.into());
    match &result.job {
        Some(job) => error.with_data("job", job.as_str().into()),
        None => error,
    }
}

/// Jumps to what `found` has: its one candidate, else a `results`
/// document of them, which becomes current; nothing with no document
/// open. No candidate is 1001 `sym.not_found`, with `complete` and any
/// later job in its data. A document made waits for the later job
/// `awaited`, if there is one: its answer replaces the list.
fn follow(
    context: &mut Context<'_, Open>,
    named: &Named,
    found: Definitions,
    awaited: Option<u64>,
    threshold: usize,
) -> Result<DefinitionResult, Error> {
    let Definitions {
        mut result,
        checked,
        unread,
        heard,
        indexed,
        ..
    } = found;
    let name = &result.name;
    let id = results_id(name);
    if checked.is_empty() {
        providers(context).show(&id, None);
        return Err(none_found(&result));
    }
    let open = context.state_mut();
    // With no document there is nowhere to jump from: the result is
    // the answer.
    result.followed = open.current().is_some() && checked.len() == 1 && unread == 0;
    let mut listed = false;
    if result.followed {
        let at = &checked[0].symbol.location;
        let document = load_noted(open, threshold, &at.path)?;
        let pos =
            position(&document.text, None, Some(at.pos.line), Some(at.pos.col))?.unwrap_or(START);
        open.jump(document, pos);
    } else if open.current().is_some() {
        let document = definitions_document(name, &checked, &named.root, unread);
        open.jump_derived_for(document, &named.root);
        let question = Question {
            named: named.clone(),
            query: Query::Definitions(named.name.clone()),
            heard,
            source: result.source.clone(),
            indexed,
        };
        slot::<Unfinished>(context.registry_mut()).made(&id, question, result.complete);
        listed = true;
    }
    providers(context).show(
        &id,
        awaited
            .filter(|_| listed)
            .map(|job| (job, named.from.clone())),
    );
    Ok(result)
}

/// Starts the job that asks the providers of `later` the `query` about
/// `named`'s name, unless one is running for that query, whose handle
/// is returned; a later job running for another query is cancelled.
/// When it ends, its follow-up keeps their answer for the same query
/// asked again, merges it with the files' own, publishes `sym.upgraded`
/// with the result and makes it the job's. A job whose providers all
/// failed ends `done`, its result the answer as it stands with the
/// reasons in `failed`.
fn start_later(
    context: &mut Context<'_, Open>,
    named: Named,
    query: Query,
    later: Vec<Arc<dyn Provider>>,
) -> Handle {
    let running = providers(context).running(&named.root, &query);
    if let Some(running) = running
        && jobs(context).table().state(running) == Some(State::Running)
    {
        return Handle {
            job: id(running),
            state: State::Running,
        };
    }
    let ran: Arc<Mutex<Option<Ran>>> = Arc::default();
    let left = Arc::clone(&ran);
    let asked = query.clone();
    let handle = jobs(context).spawn(
        command_of(&query),
        Box::new(move |_| {
            let said = run_later(&later, &asked);
            *left.lock().unwrap_or_else(|e| e.into_inner()) = Some(said);
            Ok(Value::Null)
        }),
    );
    let Some(started) = number(&handle.job) else {
        return handle;
    };
    let root = named.root.clone();
    if let Some(before) = providers(context).started(started, root, query.clone()) {
        jobs(context).cancel(before);
    }
    jobs(context).after(
        started,
        Box::new(move |registry, _| {
            slot::<Providers>(registry).finished(started);
            let ran = ran
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
                .unwrap_or_default();
            upgraded(registry, &named, query, ran, started)
        }),
    );
    handle
}

/// The command a later job's `query` belongs to.
fn command_of(query: &Query) -> &'static str {
    match query {
        Query::Callers(_) => "sym.callers",
        Query::Callees(_) => "sym.callees",
        _ => "sym.definition",
    }
}

/// The result of a later job that `ran`: see [`start_later`].
fn upgraded(registry: &mut Registry, named: &Named, query: Query, ran: Ran, started: u64) -> Value {
    let Ran { hints, failed } = ran;
    let answered = failed.is_none() || !hints.is_empty();
    if answered {
        slot::<Providers>(registry).keep(named.root.clone(), query.clone(), hints.clone());
    }
    let (mut result, name) = match calls::direction_of(&query) {
        Some(direction) => {
            let found = calls::answer(registry, named, direction, Later::Ran(&hints));
            // The list this job's question made is this answer's now,
            // open or left behind in the history, so what the session
            // shows is what the job's result says; a list another
            // question made is left alone.
            let result = serde_json::to_value(&found.result).unwrap_or(Value::Null);
            let path = found.result.document.path.clone();
            if slot::<Providers>(registry).shows(&path, started, named.from.as_deref()) {
                let document = Some(found.result.document);
                fill::upgrade(registry, &path, hints, document, &found.result.source);
            }
            (result, found.result.name)
        }
        None => {
            let found = definitions(registry, named, Later::Ran(&hints));
            // As the callers' list: the list this job's question made
            // is this answer's now; one jumped to, or none, stays.
            let id = results_id(&found.result.name);
            if slot::<Providers>(registry).shows(&id, started, named.from.as_deref()) {
                fill::upgrade(
                    registry,
                    &id,
                    hints,
                    found.document(named),
                    &found.result.source,
                );
            }
            (
                serde_json::to_value(&found.result).unwrap_or(Value::Null),
                found.result.name,
            )
        }
    };
    if answered {
        registry.bus().publish(
            "sym.upgraded",
            json!({
                "command": command_of(&query),
                "query": {"name": name},
                "result": result,
            }),
        );
    }
    if let (Some(failed), Value::Object(fields)) = (failed, &mut result) {
        fields.insert("failed".to_owned(), failed.into());
    }
    result
}

/// The lines of a `results` document of `checked`: each is `path:line:
/// text` with a link to the candidate's position, the path relative to
/// `root`; `unread` candidates beyond those checked are counted in a
/// last line with no link, then `last`, a notice, if there is one.
fn entries(checked: &[Checked], root: &Path, unread: usize, last: Option<String>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = checked
        .iter()
        .map(|candidate| {
            let at = &candidate.symbol.location;
            let path = Path::new(&at.path);
            let shown = paths::below(path, root).unwrap_or(path).display();
            let position = LinePos {
                line: at.pos.line,
                col: at.pos.col,
            };
            let stale = if candidate.symbol.stale == Some(true) {
                " (stale)"
            } else {
                ""
            };
            Entry {
                text: format!("{shown}:{}: {}{stale}", at.pos.line, candidate.line),
                target: Some(target_of(&at.path, Some(position))),
            }
        })
        .collect();
    if unread > 0 {
        entries.push(Entry {
            text: format!("not listed: {unread} more"),
            target: None,
        });
    }
    entries.extend(last.map(|text| Entry { text, target: None }));
    entries
}

/// What `sym.references` returns.
#[derive(Serialize, JsonSchema)]
struct ReferencesResult {
    /// The name looked up, as it is safe to show.
    name: String,
    /// False while `sym.index` runs or has not run for the project:
    /// the open documents were asked, and there may be more.
    complete: bool,
    /// The sources of the references, sorted and joined with `+`;
    /// `none` for no reference.
    source: String,
    /// The `results` document: one `line` block per reference, each
    /// with a link to its position.
    document: Arc<Document>,
}

/// What `sym.references` found, before anything is opened.
struct Uses {
    result: ReferencesResult,
    /// The session has an index of the root.
    indexed: bool,
    /// What the providers that answered later said.
    heard: Option<Hints>,
}

/// The uses of `named`'s name, ranked and checked, as a `results`
/// document, the answers of the providers that answer later from `later`.
fn uses(registry: &mut Registry, named: &Named, later: Later<'_>) -> Uses {
    let Found {
        symbols: mut candidates,
        origins,
        mut texts,
        complete,
        indexed,
        heard,
        ..
    } = symbols_named(
        registry,
        &named.root,
        &named.name,
        SymbolRole::Reference,
        Matching::Exact,
        usize::MAX,
        later,
    );
    rank(&mut candidates, named.from.as_deref());
    let unread = candidates.len().saturating_sub(READ_AT_MOST);
    candidates.truncate(READ_AT_MOST);
    let checked = checked(slot::<Open>(registry), &mut texts, candidates);
    let source = origins.source(checked.iter().map(|candidate| &candidate.symbol));
    let name = flat(&named.name);
    let entries = if checked.is_empty() {
        let notice = if complete {
            format!("no references to {name}")
        } else {
            format!("no references to {name} yet (indexing)")
        };
        vec![Entry {
            text: notice,
            target: None,
        }]
    } else {
        let more = (!complete).then(|| "(indexing: there may be more references)".to_owned());
        entries(&checked, &named.root, unread, more)
    };
    let document = results_document(format!("results:sym.references:{name}"), &entries);
    Uses {
        result: ReferencesResult {
            name,
            complete,
            source,
            document: document.into(),
        },
        indexed,
        heard,
    }
}

/// `sym.references`: see the command's description.
fn references(context: &mut Context<'_, Open>, p: &NameParams) -> Result<ReferencesResult, Error> {
    let last = indexing(context).last_root();
    let named = named(context.state_mut(), p, last.as_deref())?;
    let Uses {
        result,
        indexed,
        heard,
    } = uses(context.registry_mut(), &named, Later::Take);
    if !indexed {
        ensure_index(context.registry_mut(), &named.root);
    }
    let open = context.state_mut();
    if open.current().is_some() {
        open.jump_derived_for(Arc::clone(&result.document), &named.root);
        let question = Question {
            query: Query::References(named.name.clone()),
            named,
            heard,
            source: result.source.clone(),
            indexed,
        };
        let path = &result.document.path;
        slot::<Unfinished>(context.registry_mut()).made(path, question, result.complete);
    }
    Ok(result)
}

fn indexing<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Indexing {
    context
        .other_state::<Indexing>()
        .expect("the indexing slot is inserted at registration")
}

fn providers<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Providers {
    context
        .other_state::<Providers>()
        .expect("the providers slot is inserted at registration")
}

/// The option `long_line_threshold`, as
/// [`long_line_threshold`] gives it, for code with the registry only.
fn threshold(registry: &mut Registry) -> usize {
    registry
        .state_mut::<ConfigLoad>()
        .map_or(ConfigLoad::DEFAULT_LONG_LINE_THRESHOLD, |config| {
            config.long_line_threshold()
        })
}

/// The slot of type `T`, which registration inserts.
fn slot<T: 'static>(registry: &mut Registry) -> &mut T {
    registry
        .state_mut::<T>()
        .expect("the slot is inserted at registration")
}

fn jobs<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Jobs {
    context
        .other_state::<Jobs>()
        .expect("the jobs slot is inserted at registration")
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Indexing::default())?;
    registry.insert_state(Providers::default())?;
    registry.insert_state(Unfinished::default())?;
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
            Ok::<_, Error>(start_index(context.registry_mut(), root, p.rebuild))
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
             Under `pathlamp run`, where it has not run in the process, the \
             answer comes from the cache of the project root of the current \
             document, else of the working directory, when an earlier \
             `sym.index` left one; a served session reads the cache only in \
             its `sym.index` job. Nothing matching is an empty list. \
             A provider beside the files (an external index) is asked \
             too: its hints count only where the name is on the line of a \
             file in the project, and a higher tier's definitions replace \
             the files' own, an empty answer leaving them. `source` names \
             the sources of the definitions returned, sorted and joined \
             with `+` (`scopes`, `tree-sitter`, a provider's name), `none` \
             for no definition.",
        ),
        |context: &mut Context<'_, Open>, p: SearchParams| Ok::<_, Error>(search(context, &p)),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.definition",
            Layer::Session,
            Stability::Unstable,
            "Goes to the definition of a name: `name`, or the identifier at \
             a position (`line` and `col` in the file `path`, default the \
             current document), or with no parameters the identifier at the \
             session cursor, which a client reports with `nav.update`. An \
             identifier is the longest run of letters, digits and `_` \
             around the position; none there is 1002 `sym.no_identifier`. \
             The `candidates` are the definitions `sym.search` finds for \
             the name in the project of the position's file, else of the \
             current document, ranked: those in that file, then those in \
             its directory, then the rest, each by path, then position. \
             One candidate is jumped to as `nav.goto` jumps, and `followed` \
             is true. Several become the current document, a jump: a \
             `results` document `results:sym.definition:<name>` with one \
             line per candidate, its path, line and text, each a link \
             `nav.follow` opens; `followed` is false. With no document \
             open, as under `pathlamp run`, nothing is opened and the \
             result is the answer. `complete` is false while the project \
             is not indexed: the first call in a served session with no \
             index of it starts `sym.index`, unless that is running, and \
             answers from the open documents; `sym.finished` is the \
             signal to ask again. Under `pathlamp run` the cache of an \
             earlier `sym.index` answers and nothing is started. The \
             files of the first 200 candidates are read, for their lines \
             and to check what the index says: a candidate outside the \
             project, with symbolic links followed, or in a file that \
             cannot be read, or at a position the file does not have, is \
             left out. Beyond 200 the candidates are not returned, and \
             the last line of the `results` document counts them. \
             Control and bidi characters in the name are replaced \
             wherever it is returned. No definition is 1001 \
             `sym.not_found`, with `complete` in its data. `source` names \
             the sources of the candidates, as for `sym.search`. A \
             provider whose answer comes later, because it runs a \
             program, is asked in a job in a served session: the result \
             is what the others have, `complete` false, with the job's \
             `job` and `state`, and no definition yet is 1001 with `job` \
             in its data. When the job ends, its result is the answer \
             with the provider's, which `sym.upgraded` carries too, and \
             the same query asked next takes it without starting the \
             program again; the same query while the job runs gets its \
             handle, another one cancels it. A provider that fails leaves the answer as it was, the \
             reason in the job's result as `failed`. Under `pathlamp \
             run` the provider answers in the calling thread.",
        ),
        |context: &mut Context<'_, Open>, p: NameParams| definition(context, &p),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.references",
            Layer::Session,
            Stability::Unstable,
            "Lists the uses of a name: `name`, or the identifier at a \
             position (`line` and `col` in the file `path`, default the \
             current document), or with no parameters the identifier at \
             the session cursor, found as `sym.definition` finds it; none \
             there is 1002 `sym.no_identifier`. A use is a `reference` \
             symbol the symbol source extracts (a tree-sitter grammar, or \
             the scope rules), matched by name alone, with \
             no scope or type checking, so a common name lists the uses \
             of unrelated definitions that share it. A definition is not a \
             use. The `document` is a `results` document \
             `results:sym.references:<name>`: one line per use, its path, \
             line and text, each a link `nav.follow` opens, ranked as \
             `sym.definition` ranks, with two uses on one line two entries. \
             It becomes the current document, a jump, also when there is \
             one use; with no document open, as under `pathlamp run`, \
             nothing is opened and the result is the answer. No use is a \
             document with the one line `no references to <name>` and no \
             link, not an error. `complete` is false while the project is \
             not indexed: the first call in a served session with no \
             index of it starts `sym.index`, unless that is running, and \
             answers from the open documents, with a last line \
             `(indexing: there may be more references)`; `sym.finished` is \
             the signal to ask again. Under `pathlamp run` the cache of an \
             earlier `sym.index` answers and nothing is started. What the \
             index says is checked as for `sym.definition`, and the first \
             200 uses are listed, the last line counting the rest. \
             `source` names the sources of the uses listed, as for \
             `sym.search`; `none` for no use.",
        ),
        |context: &mut Context<'_, Open>, p: NameParams| references(context, &p),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.rules",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the symbol rule file in effect for `language` (such \
             as `rust`; omitted: the language of the current document): \
             its `language`, its `source`, which is `builtin` for a file \
             shipped with pathlamp and the path of the file for one the \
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
             level and location, and the extent where the source knows \
             it. `source` says which symbol source found them: \
             `tree-sitter` (in a build with the feature, for the languages \
             of its grammars), `scopes`, or `none` for a language with \
             neither and for a document that is no source code, a JSON or \
             XML one included, which have no symbols. An open document is answered from what its \
             highlighting job extracted: `complete` is false, with no \
             symbols, until that job has finished, and `sym.upgraded` then \
             carries the result. Asking starts the job when none is \
             running for the revision, once for a document and revision, \
             and cancels one that still works on the text before a \
             reload. While a large file is still being parsed (see \
             `doc.open`) `complete` is false and no job is started. A file \
             that is not open is extracted at once.",
        ),
        |context: &mut Context<'_, Open>, p: OutlineParams| {
            Ok(match asked(context, p.path.as_deref())? {
                Asked::Unparsed => Outline::pending(Source::None),
                Asked::Source(outline) => outline,
                Asked::Other(_) | Asked::Data(_) => Outline::complete(&[], Source::None),
            })
        },
    )?;
    calls::register(registry)
}

#[cfg(test)]
mod tests {
    use pathlamp_platform::os::Os;
    use pathlamp_platform::sight::{Look, Sight};

    use super::*;
    #[cfg(unix)]
    use crate::commands::jump_list;

    /// Two project roots, canonical, each with a `.git` and one file.
    struct Trees {
        dir: PathBuf,
        _temp: tempfile::TempDir,
    }

    impl Trees {
        fn new(name: &str) -> Trees {
            let temp = tempfile::Builder::new()
                .prefix(&format!("pathlamp-results-root-{name}-"))
                .tempdir()
                .unwrap();
            let dir = temp.path().to_owned();
            for tree in ["one", "two"] {
                std::fs::create_dir_all(dir.join(tree).join(".git")).unwrap();
                std::fs::write(dir.join(tree).join("a.rs"), "fn a() {}\n").unwrap();
            }
            Trees {
                dir: std::fs::canonicalize(dir).unwrap(),
                _temp: temp,
            }
        }

        fn root(&self, tree: &str) -> PathBuf {
            self.dir.join(tree)
        }

        fn target(&self, tree: &str) -> String {
            format!("{}:1", self.dir.join(tree).join("a.rs").display())
        }
    }

    /// A results list of `entries`, current.
    fn listed(entries: &[(&str, Option<String>)]) -> Open {
        let entries: Vec<Entry> = entries
            .iter()
            .map(|(text, target)| Entry {
                text: (*text).to_owned(),
                target: target.clone(),
            })
            .collect();
        let mut open = Open::default();
        open.open(results_document("results:test".to_owned(), &entries));
        open
    }

    #[test]
    fn each_line_of_a_list_takes_the_root_of_its_own_file() {
        let trees = Trees::new("two");
        let open = listed(&[
            ("one", Some(trees.target("one"))),
            ("two", Some(trees.target("two"))),
        ]);
        assert_eq!(root_here(&open, Some(1), None), trees.root("one"));
        assert_eq!(root_here(&open, Some(2), None), trees.root("two"));
    }

    #[test]
    fn a_line_with_no_target_takes_the_last_indexed_root_else_the_default() {
        let trees = Trees::new("header");
        let open = listed(&[("header", None), ("one", Some(trees.target("one")))]);
        let last = trees.root("two");
        assert_eq!(root_here(&open, Some(1), Some(&last)), last);
        assert_eq!(root_here(&open, Some(1), None), default_root(&open));
    }

    /// The disk, by Windows' rules for paths.
    fn windows_sight() -> Sight {
        struct Disk;
        impl Look for Disk {
            fn exists(&self, path: &Path) -> bool {
                path.exists()
            }

            fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
                paths::canonicalize(path)
            }
        }
        Sight::new(Os::Windows, Arc::new(Disk))
    }

    #[test]
    fn a_line_on_another_server_takes_the_last_indexed_root() {
        let trees = Trees::new("other-server");
        let mut open = listed(&[("evil", Some("//evil/share/a.rs:1".to_owned()))]);
        open.set_sight(windows_sight());
        let last = trees.root("two");
        assert_eq!(root_here(&open, Some(1), Some(&last)), last);
    }

    #[test]
    fn a_line_on_another_server_takes_the_project_of_the_list() {
        let trees = Trees::new("other-server-made-for");
        let mut open = Open::default();
        open.set_sight(windows_sight());
        let entry = Entry {
            text: "evil".to_owned(),
            target: Some("//evil/share/a.rs:1".to_owned()),
        };
        let list = results_document("results:test".to_owned(), &[entry]);
        open.jump_derived_for(list, &trees.root("one"));
        let last = trees.root("two");
        assert_eq!(root_here(&open, Some(1), Some(&last)), trees.root("one"));
    }

    /// The reader named the files of the command line. To Windows
    /// `//tmp/...` is on the server `tmp`; here it is the file.
    #[cfg(unix)]
    #[test]
    fn a_file_the_reader_named_gives_its_own_root_also_on_another_server() {
        let trees = Trees::new("named");
        let target = format!("/{}", trees.target("one"));
        let last = trees.root("two");
        let mut open = listed(&[("one", Some(target.clone()))]);
        open.set_sight(windows_sight());
        assert_eq!(root_here(&open, Some(1), Some(&last)), last);
        jump_list(&mut open, "results:args", &[("one".to_owned(), target)]);
        assert_eq!(root_here(&open, Some(1), Some(&last)), trees.root("one"));
    }

    #[test]
    fn a_line_beyond_the_list_takes_the_last_indexed_root() {
        let trees = Trees::new("beyond");
        let open = listed(&[("one", Some(trees.target("one")))]);
        let last = trees.root("two");
        assert_eq!(root_here(&open, Some(9), Some(&last)), last);
    }
}
