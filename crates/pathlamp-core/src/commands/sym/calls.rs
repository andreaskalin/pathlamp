//! `sym.callers` and `sym.callees`: one level of the call hierarchy of
//! a name, as a `results` document like `sym.references`' (P82).
//!
//! Tier 1 reads the calls off the extents of the definitions of each
//! file ([`pathlamp_index::calls`]): a call of `name` whose innermost
//! function is `f` is "`f` calls `name`", and the calls inside the
//! extent of a definition of `name` are what it calls. It is as
//! accurate as `sym.references`, with the same name-matching ceiling,
//! and only for the files a tree-sitter grammar reads, which are the
//! ones with extents. A provider that knows the call graph (`codegraph`)
//! answers with the definitions of the callers or callees, and its
//! answer replaces tier 1's when it has any: it says which functions
//! call, and the files say where. Each of its definitions that tier 1
//! has calls for (the function around them, for callers; the function
//! they call, for callees) is listed as those call lines, so a list
//! has the same form whichever answers; one tier 1 has no call for
//! stays its definition.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_index::calls::{callees_in, callers_in};
use pathlamp_index::codegraph::Direction;
use pathlamp_index::{Hint, Match, Provider, Query, SourceName, Tier, rank};
use pathlamp_model::{Document, Symbol, SymbolRole};
use schemars::JsonSchema;
use serde::Serialize;

use super::super::open::Open;
use super::super::providers::{Hints, Texts};
use super::super::search::{Entry, flat, results_document};
use super::{
    Later, NameParams, Named, Origins, Question, READ_AT_MOST, Unfinished, ask_providers, checked,
    ensure_index, entries, index_of, indexing, key, merged, named, number, open_documents,
    providers, slot, start_later, tier_one_answers,
};
use crate::highlight::Highlights;
use crate::jobs::State;

/// What `sym.callers` and `sym.callees` return.
#[derive(Serialize, JsonSchema)]
pub(super) struct CallsResult {
    /// The name looked up, as it is safe to show.
    pub(super) name: String,
    /// False while `sym.index` runs or has not run for the project, or
    /// a provider's answer is still to come: there may be more.
    pub(super) complete: bool,
    /// The sources of the entries listed, sorted and joined with `+`;
    /// `none` for no entry.
    pub(super) source: String,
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
    /// The `results` document: one `line` block per call, each with a
    /// link to its position.
    pub(super) document: Arc<Document>,
}

/// What the answer to one question is, before anything is opened.
pub(super) struct Answer {
    pub(super) result: CallsResult,
    /// The session has an index of the root.
    pub(super) indexed: bool,
    /// The providers whose answer comes later.
    pub(super) later: Vec<Arc<dyn Provider>>,
    /// What those that answered later said.
    pub(super) heard: Option<Hints>,
}

fn word(direction: Direction) -> &'static str {
    match direction {
        Direction::Callers => "callers",
        Direction::Callees => "callees",
    }
}

/// The question about `named`'s name in `direction`.
fn query_of(named: &Named, direction: Direction) -> Query {
    match direction {
        Direction::Callers => Query::Callers(named.name.clone()),
        Direction::Callees => Query::Callees(named.name.clone()),
    }
}

/// Which way `query` asks about calls, if it does.
pub(super) fn direction_of(query: &Query) -> Option<Direction> {
    match query {
        Query::Callers(_) => Some(Direction::Callers),
        Query::Callees(_) => Some(Direction::Callees),
        _ => None,
    }
}

/// What the files say of the calls of a name.
struct Calls {
    /// The call sites, each with the source that read its file.
    sites: Vec<(Option<SourceName>, Symbol)>,
    /// The function around each site, by its key.
    within: HashMap<(String, usize, String), Symbol>,
    /// The session has an index of the root.
    indexed: bool,
    /// A `sym.index` job runs.
    running: bool,
}

/// The symbols of every open document and indexed file that call
/// `name` (callers) or are called in the definitions of `name`
/// (callees), with the name of the function around each call.
fn tier_one(
    registry: &mut Registry,
    root: &std::path::Path,
    name: &str,
    direction: Direction,
) -> Calls {
    let mut calls: Vec<(Option<SourceName>, Symbol)> = Vec::new();
    let mut within = HashMap::new();
    let mut add = |source: Option<SourceName>, symbols: &[Symbol]| {
        let found = match direction {
            Direction::Callers => callers_in(symbols, name),
            Direction::Callees => callees_in(symbols, name),
        };
        for call in found {
            within.insert(key(&call.site), call.within);
            calls.push((source, call.site));
        }
    };
    let documents = open_documents(registry);
    let extracted = slot::<Highlights>(registry);
    let mut opened = HashSet::new();
    for (path, revision, source) in &documents {
        if let Some(symbols) = extracted.symbols_where(path, *revision, |_| true) {
            opened.insert(path.as_str());
            add(*source, &symbols);
        }
    }
    let (index, running) = index_of(registry, root);
    if let Some(index) = &index {
        let role = match direction {
            Direction::Callers => SymbolRole::Reference,
            Direction::Callees => SymbolRole::Definition,
        };
        let paths: BTreeSet<&str> = index
            .lookup(name, role, Match::Exact)
            .map(|symbol| symbol.location.path.as_str())
            .filter(|path| !opened.contains(path))
            .collect();
        for path in paths {
            if let Some(file) = index.file(path) {
                add(file.source, &file.symbols);
            }
        }
    }
    Calls {
        sites: calls,
        within,
        indexed: index.is_some(),
        running,
    }
}

/// What the files and the providers say of the `direction` of `named`,
/// as a `results` document, the answers of the providers that answer
/// later from `later`.
pub(super) fn answer(
    registry: &mut Registry,
    named: &Named,
    direction: Direction,
    later: Later<'_>,
) -> Answer {
    let Calls {
        sites,
        within,
        indexed,
        running,
    } = tier_one(registry, &named.root, &named.name, direction);
    let mut answers = tier_one_answers(sites);
    let query = query_of(named, direction);
    let wanted = |hint: &Hint| hint.role == SymbolRole::Definition;
    let asked = ask_providers(
        registry,
        &named.root,
        &query,
        usize::MAX,
        later,
        &wanted,
        &mut answers,
    );
    // A provider's answer replaces tier 1's: tier 1's call sites are
    // then only what its definitions are listed as.
    let replaced = answers
        .iter()
        .any(|answer| answer.tier > Tier::Files && !answer.candidates.is_empty());
    let sites = if replaced {
        let (files, providers): (Vec<_>, Vec<_>) = answers
            .into_iter()
            .partition(|answer| answer.tier <= Tier::Files);
        answers = providers;
        files
            .into_iter()
            .flat_map(|answer| {
                let source = answer.source;
                answer
                    .candidates
                    .into_iter()
                    .map(move |site| (source, site))
            })
            .collect()
    } else {
        Vec::new()
    };
    let (candidates, mut origins, unlisted) = merged(answers, &asked.unlisted);
    let mut candidates = if replaced {
        as_call_lines(candidates, &mut origins, sites, &within, direction)
    } else {
        candidates
    };
    let mut texts: Texts = asked.texts;
    rank(&mut candidates, named.from.as_deref());
    let overflow = candidates.len().saturating_sub(READ_AT_MOST);
    candidates.truncate(READ_AT_MOST);
    let mut checked = checked(slot::<Open>(registry), &mut texts, candidates);
    let source = origins.source(checked.iter().map(|candidate| &candidate.symbol));
    if direction == Direction::Callers {
        for candidate in &mut checked {
            if let Some(caller) = within.get(&key(&candidate.symbol)) {
                candidate.line = format!("in {}: {}", flat(&caller.name), candidate.line);
            }
        }
    }
    let name = flat(&named.name);
    let complete = indexed && !running;
    let lines = if checked.is_empty() {
        let yet = if !complete {
            " yet (indexing)"
        } else if asked.unanswered {
            ": an external index has not answered"
        } else if !asked.waiting.is_empty() {
            " yet: an external index is still asked"
        } else {
            ""
        };
        vec![Entry {
            text: format!("no {} of {name}{yet}", word(direction)),
            target: None,
        }]
    } else {
        let more =
            (!complete).then(|| format!("(indexing: there may be more {})", word(direction)));
        entries(&checked, &named.root, overflow + unlisted, more)
    };
    let document = results_document(format!("results:sym.{}:{name}", word(direction)), &lines);
    Answer {
        result: CallsResult {
            name,
            complete,
            source,
            job: None,
            state: None,
            waiting_for: if complete {
                Vec::new()
            } else {
                vec!["index".to_owned()]
            },
            document: document.into(),
        },
        indexed,
        later: asked.waiting,
        heard: asked.heard,
    }
}

/// The `definitions` a provider gave, each replaced by the call
/// `sites` of tier 1 it stands for: for callers, the sites whose
/// function (`within`) it is; for callees, the sites that call its
/// name, matched by name alone. Such a site is named in `origins` by
/// the provider's sources and its own. A site is listed once, for the
/// first definition it stands for; a definition with no site left for
/// it stays. Each definition is looked up once, in an index of the
/// sites built first.
fn as_call_lines(
    definitions: Vec<Symbol>,
    origins: &mut Origins,
    sites: Vec<(&'static str, Symbol)>,
    within: &HashMap<(String, usize, String), Symbol>,
    direction: Direction,
) -> Vec<Symbol> {
    let mut stands_for: HashMap<(String, usize, String), Vec<usize>> = HashMap::new();
    for (index, (_, site)) in sites.iter().enumerate() {
        let definition = match direction {
            Direction::Callers => match within.get(&key(site)) {
                Some(function) => definition_of(function),
                None => continue,
            },
            Direction::Callees => (String::new(), 0, site.name.clone()),
        };
        stands_for.entry(definition).or_default().push(index);
    }
    let mut sites: Vec<Option<(&'static str, Symbol)>> = sites.into_iter().map(Some).collect();
    let mut lines = Vec::new();
    for definition in definitions {
        let wanted = match direction {
            Direction::Callers => definition_of(&definition),
            Direction::Callees => (String::new(), 0, definition.name.clone()),
        };
        let named = origins.0.get(&key(&definition)).cloned();
        let mut took = false;
        for &index in stands_for.get(&wanted).into_iter().flatten() {
            if let Some((source, site)) = sites[index].take() {
                took = true;
                let mut sources = named.clone().unwrap_or_default();
                sources.push(source);
                origins.0.insert(key(&site), sources);
                lines.push(site);
            }
        }
        if !took {
            lines.push(definition);
        }
    }
    lines
}

/// What makes two symbols one definition: the same name on the same
/// line of the same file, wherever on it each was found.
fn definition_of(symbol: &Symbol) -> (String, usize, String) {
    (
        symbol.location.path.clone(),
        symbol.location.pos.line,
        symbol.name.clone(),
    )
}

/// `sym.callers` and `sym.callees`: see the commands' descriptions.
fn calls(
    context: &mut Context<'_, Open>,
    p: &NameParams,
    direction: Direction,
) -> Result<CallsResult, Error> {
    let last = indexing(context).last_root();
    let named = named(context.state_mut(), p, last.as_deref())?;
    let Answer {
        mut result,
        indexed,
        later,
        heard,
    } = answer(context.registry_mut(), &named, direction, Later::Take);
    if !indexed {
        ensure_index(context.registry_mut(), &named.root);
    }
    let query = query_of(&named, direction);
    let mut awaited = None;
    if !later.is_empty() {
        result
            .waiting_for
            .extend(later.iter().map(|provider| provider.name().to_owned()));
        let handle = start_later(context, named.clone(), query.clone(), later);
        awaited = number(&handle.job);
        result.complete = false;
        result.job = Some(handle.job);
        result.state = Some(handle.state);
    }
    let open = context.state_mut();
    let shown = open.current().is_some();
    if shown {
        open.jump_derived_for(Arc::clone(&result.document), &named.root);
    }
    let path = &result.document.path;
    let awaited = awaited
        .filter(|_| shown)
        .map(|job| (job, named.from.clone()));
    providers(context).show(path, awaited);
    if shown {
        let question = Question {
            named,
            query,
            heard,
            source: result.source.clone(),
            indexed,
        };
        slot::<Unfinished>(context.registry_mut()).made(path, question, result.complete);
    }
    Ok(result)
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "sym.callers",
            Layer::Session,
            Stability::Unstable,
            "Lists what calls a function, one level: `name`, or the \
             identifier at a position (`line` and `col` in the file \
             `path`, default the current document), or with no parameters \
             the identifier at the session cursor, found as \
             `sym.definition` finds it; none there is 1002 \
             `sym.no_identifier`. The `document` is a `results` document \
             `results:sym.callers:<name>`: one line per caller, a link \
             `nav.follow` opens, ranked as `sym.definition` ranks, and it \
             becomes the current document, a jump; with no document open, \
             as under `pathlamp run`, nothing is opened and the result is \
             the answer. From the files (tier 1) a caller is a call of the \
             name, matched by name alone, inside a function or method \
             whose extent a tree-sitter grammar knows, so a common name \
             lists the calls of unrelated functions that share it: one \
             line per call site, `path:line: in <caller>: <text>`, a call \
             outside any function and a file read by the scope rules, \
             which have no extents, giving none. A provider that knows the \
             call graph (`codegraph`, in a project with a `.codegraph/` \
             directory and the program on `PATH`) says which functions \
             call; its answer replaces the files' when it has any: each \
             function it names is listed as the call lines the files have \
             in it, in the files' form, `source` then naming both, or \
             as its definition when they have none. A cut-off answer \
             ends with `not listed: <n> more`. It runs a program, so a served session \
             asks it in a job, as `sym.definition` does: the result is the \
             files' answer with `complete` false and the job's `job` and \
             `state`, and the job's result, which `sym.upgraded` carries \
             too, is the answer with the provider's, which then replaces \
             the results document the question made current, if it still \
             is; `waiting_for` says \
             what is awaited, and a provider that fails leaves the answer \
             as it was, the reason in the job's result as `failed`. Under \
             `pathlamp run` it answers in the calling thread. No caller is \
             a document with the one line `no callers of <name>` and no \
             link, not an error; the line goes on `: an external index has \
             not answered` when the job was cancelled or the provider \
             failed. `complete` is false while the project is \
             not indexed, as for `sym.references`. `source` names the \
             sources of the lines, as for `sym.search`; `none` for no \
             line.",
        ),
        |context: &mut Context<'_, Open>, p: NameParams| calls(context, &p, Direction::Callers),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.callees",
            Layer::Session,
            Stability::Unstable,
            "Lists what a function calls, one level: `name`, or the \
             identifier at a position, as `sym.callers` takes it. The \
             `document` is a `results` document \
             `results:sym.callees:<name>`. From the files (tier 1) a callee \
             is a call inside the extent of a definition of the name, one \
             line per call site, `path:line: <text>`, in the order of the \
             source, and a definition with no extent, as every one the \
             scope rules read, has none. A provider that knows the call \
             graph says which functions are called: each is listed as the \
             call lines that call it in the definitions of the name, as \
             the files have them, matched by name alone, or as its \
             definition when they have none left for it, as when another \
             function of that name took them. Everything else, the job, `complete`, \
             `waiting_for`, `failed`, `source` and the line `no callees of \
             <name>`, is as for `sym.callers`; the two are not symmetric \
             on the same data.",
        ),
        |context: &mut Context<'_, Open>, p: NameParams| calls(context, &p, Direction::Callees),
    )
}
