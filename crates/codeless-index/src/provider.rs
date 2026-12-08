//! Symbol providers: every source of symbols a `sym.*` command asks,
//! ranked by tier (`docs/architecture.md`, Code intelligence tiers).
//!
//! Tier 1, the files themselves, is answered by the session (it knows
//! the open documents); a [`Provider`] is anything else that knows
//! symbols, such as an external index. What a provider says is a
//! [`Hint`]: a place to look, not a position, and not trusted. The
//! caller finds each hint's name on its line before it is a
//! candidate, and then [`merge`]s every answer by tier: the highest
//! tier with a non-empty answer wins, its peers joined (P82).

use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;
use std::time::SystemTime;

use codeless_model::{SymbolKind, SymbolRole};

/// How much a source knows, in increasing order of precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// No index.
    None,
    /// The files themselves: the scopes, tree-sitter.
    Files,
    /// An external index found in the project: `tags`, `.codegraph/`.
    External,
    /// A language server.
    Server,
}

/// What a provider is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    /// The definitions of a name.
    Definitions(String),
    /// The uses of a name.
    References(String),
    /// The definitions whose name starts with `prefix`, `limit` at most.
    Search { prefix: String, limit: usize },
    /// What calls the function of a name.
    Callers(String),
    /// What the function of a name calls.
    Callees(String),
}

/// What an index says of one symbol. Nothing in it is trusted: the
/// file is read to find `name` on `line` before it is a candidate.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hint {
    /// The file, relative to the project root or absolute.
    pub path: String,
    /// 1-based.
    pub line: usize,
    /// 1-based, where the index knows it; the name may start after it.
    pub col: Option<usize>,
    pub name: String,
    pub kind: SymbolKind,
    pub role: SymbolRole,
    /// When the index recorded this entry, where it says so.
    pub indexed_at: Option<SystemTime>,
}

/// A provider's answer to a [`Query`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The provider cannot answer this query.
    None,
    /// What it found; possibly nothing.
    Found(Vec<Hint>),
    /// The answer comes later, from a job the provider started.
    Later,
}

/// A source of symbols beside the files themselves.
pub trait Provider: Send + Sync {
    /// The name results give in `source`: `tags`, `codegraph`.
    fn name(&self) -> &'static str;
    fn tier(&self) -> Tier;
    fn answer(&self, query: &Query) -> Answer;
    /// The answer [`answer`](Provider::answer) said comes later: runs
    /// the provider's program, with its own time limit, in the calling
    /// thread, which is a job's worker in a session with a main loop.
    /// An error is why there is no answer: the program is missing, ran
    /// too long, failed, or printed what the provider cannot read. A
    /// provider that never answers [`Answer::Later`] finds nothing.
    fn later(&self, query: &Query) -> Result<Vec<Hint>, String> {
        let _ = query;
        Ok(Vec::new())
    }
    /// [`later`](Provider::later), with how many more the provider
    /// counted than it listed, for a question whose answer it cuts
    /// short (callers, callees). A provider that never cuts its answer
    /// leaves this as it is.
    fn later_counted(&self, query: &Query) -> Result<(Vec<Hint>, usize), String> {
        self.later(query).map(|hints| (hints, 0))
    }
}

/// One source's candidates, at its tier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered<T> {
    pub tier: Tier,
    /// The source's name, as `source` gives it.
    pub source: &'static str,
    pub candidates: Vec<T>,
}

/// A candidate of a merged answer, with every source that had it,
/// sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate<T> {
    pub item: T,
    pub sources: Vec<&'static str>,
}

/// The answer of every source together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged<T> {
    /// The tier that answered; [`Tier::None`] when no source had a
    /// candidate.
    pub tier: Tier,
    /// In the order the answers and their candidates came in, each
    /// once.
    pub candidates: Vec<Candidate<T>>,
}

/// The `answers` of every source as one: the candidates of the highest
/// tier with any, the answers of that tier joined, two candidates with
/// the same `key` one. An empty answer changes nothing: a lower tier's
/// candidates stay unless a higher tier has some (P82, question 5).
pub fn merge<T, K: Eq + Hash>(answers: Vec<Answered<T>>, key: impl Fn(&T) -> K) -> Merged<T> {
    let tier = answers
        .iter()
        .filter(|answer| !answer.candidates.is_empty())
        .map(|answer| answer.tier)
        .max()
        .unwrap_or(Tier::None);
    let mut candidates: Vec<Candidate<T>> = Vec::new();
    let mut seen: HashMap<K, usize> = HashMap::new();
    for answer in answers.into_iter().filter(|answer| answer.tier == tier) {
        for item in answer.candidates {
            let at = *seen.entry(key(&item)).or_insert_with(|| {
                candidates.push(Candidate {
                    item,
                    sources: Vec::new(),
                });
                candidates.len() - 1
            });
            let sources = &mut candidates[at].sources;
            if let Err(place) = sources.binary_search(&answer.source) {
                sources.insert(place, answer.source);
            }
        }
    }
    Merged { tier, candidates }
}

/// What a result gives in `source` for `sources`: the names sorted,
/// each once, joined with `+`; `none` for no source.
pub fn source_names<'a>(sources: impl IntoIterator<Item = &'a str>) -> String {
    let names: BTreeSet<&str> = sources.into_iter().collect();
    if names.is_empty() {
        return "none".to_owned();
    }
    names.into_iter().collect::<Vec<_>>().join("+")
}
