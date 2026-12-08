//! The merge of the answers of every symbol source, by tier (P82).

use std::collections::{BTreeMap, BTreeSet};

use codeless_index::{Answer, Answered, Hint, Merged, Provider, Query, Tier, merge, source_names};
use codeless_model::{SymbolKind, SymbolRole};
use proptest::prelude::*;

const TIERS: [Tier; 4] = [Tier::None, Tier::Files, Tier::External, Tier::Server];
const SOURCES: [&str; 4] = ["scopes", "tree-sitter", "tags", "codegraph"];

fn hint(path: &str, line: usize, name: &str) -> Hint {
    Hint {
        path: path.to_owned(),
        line,
        col: None,
        name: name.to_owned(),
        kind: SymbolKind::Function,
        role: SymbolRole::Definition,
        indexed_at: None,
    }
}

/// Hints share a key when they share a file, a line and a name.
fn key(hint: &Hint) -> (String, usize, String) {
    (hint.path.clone(), hint.line, hint.name.clone())
}

fn answered(tier: Tier, source: &'static str, candidates: Vec<Hint>) -> Answered<Hint> {
    Answered {
        tier,
        source,
        candidates,
    }
}

/// A hint from a small set, so that answers overlap.
fn any_hint() -> impl Strategy<Value = Hint> {
    (0..3_usize, 1..4_usize, 0..2_usize, any::<bool>()).prop_map(|(path, line, name, col)| Hint {
        col: col.then_some(1),
        ..hint(["a.rs", "b.rs", "c/d.rs"][path], line, ["f", "g"][name])
    })
}

fn any_answer() -> impl Strategy<Value = Answered<Hint>> {
    (
        0..4_usize,
        0..4_usize,
        prop::collection::vec(any_hint(), 0..5),
    )
        .prop_map(|(tier, source, hints)| answered(TIERS[tier], SOURCES[source], hints))
}

fn keys(merged: &Merged<Hint>) -> Vec<(String, usize, String)> {
    merged.candidates.iter().map(|c| key(&c.item)).collect()
}

#[test]
fn a_higher_tier_with_candidates_replaces_a_lower_one() {
    let merged = merge(
        vec![
            answered(Tier::Files, "scopes", vec![hint("a.rs", 1, "f")]),
            answered(Tier::External, "tags", vec![hint("b.rs", 2, "f")]),
        ],
        key,
    );
    assert_eq!(merged.tier, Tier::External);
    assert_eq!(keys(&merged), [("b.rs".to_owned(), 2, "f".to_owned())]);
    assert_eq!(merged.candidates[0].sources, ["tags"]);
}

#[test]
fn an_empty_higher_tier_leaves_the_lower_one() {
    let merged = merge(
        vec![
            answered(Tier::Files, "scopes", vec![hint("a.rs", 1, "f")]),
            answered(Tier::External, "tags", vec![]),
        ],
        key,
    );
    assert_eq!(merged.tier, Tier::Files);
    assert_eq!(keys(&merged), [("a.rs".to_owned(), 1, "f".to_owned())]);
}

#[test]
fn peers_are_joined_and_a_shared_candidate_names_both_sources() {
    let merged = merge(
        vec![
            answered(
                Tier::External,
                "tags",
                vec![hint("a.rs", 1, "f"), hint("b.rs", 1, "f")],
            ),
            answered(
                Tier::External,
                "codegraph",
                vec![hint("a.rs", 1, "f"), hint("c.rs", 1, "f")],
            ),
        ],
        key,
    );
    assert_eq!(merged.tier, Tier::External);
    assert_eq!(merged.candidates.len(), 3, "{merged:?}");
    assert_eq!(merged.candidates[0].sources, ["codegraph", "tags"]);
    assert_eq!(merged.candidates[1].sources, ["tags"]);
    assert_eq!(merged.candidates[2].sources, ["codegraph"]);
}

#[test]
fn no_answer_is_no_tier() {
    let merged = merge::<Hint, _>(vec![answered(Tier::Files, "scopes", vec![])], key);
    assert_eq!(merged.tier, Tier::None);
    assert!(merged.candidates.is_empty());
}

#[test]
fn the_source_is_the_names_sorted_once_and_joined() {
    assert_eq!(
        source_names(["tags", "codegraph", "tags"]),
        "codegraph+tags"
    );
    assert_eq!(
        source_names(["tree-sitter", "scopes"]),
        "scopes+tree-sitter"
    );
    assert_eq!(source_names(["scopes"]), "scopes");
    assert_eq!(source_names([]), "none");
}

proptest! {
    #[test]
    fn the_highest_tier_with_candidates_answers_with_the_union_of_its_peers(
        answers in prop::collection::vec(any_answer(), 0..6),
    ) {
        let merged = merge(answers.clone(), key);
        let tier = answers
            .iter()
            .filter(|answer| !answer.candidates.is_empty())
            .map(|answer| answer.tier)
            .max()
            .unwrap_or(Tier::None);
        prop_assert_eq!(merged.tier, tier);

        // The union of that tier's answers, each key once, with every
        // source that had it.
        let mut expected: BTreeMap<(String, usize, String), BTreeSet<&str>> = BTreeMap::new();
        for answer in answers.iter().filter(|answer| answer.tier == tier) {
            for hint in &answer.candidates {
                expected.entry(key(hint)).or_default().insert(answer.source);
            }
        }
        let got = keys(&merged);
        let unique: BTreeSet<_> = got.iter().cloned().collect();
        prop_assert_eq!(unique.len(), got.len(), "a duplicate in {:?}", got);
        let got: BTreeMap<_, BTreeSet<&str>> = merged
            .candidates
            .iter()
            .map(|c| (key(&c.item), c.sources.iter().copied().collect()))
            .collect();
        prop_assert_eq!(&got, &expected);
        for candidate in &merged.candidates {
            let mut sorted = candidate.sources.clone();
            sorted.sort_unstable();
            sorted.dedup();
            prop_assert_eq!(&candidate.sources, &sorted);
        }
    }

    #[test]
    fn an_empty_answer_at_any_tier_changes_nothing(
        answers in prop::collection::vec(any_answer(), 0..6),
        tier in 0..4_usize,
        source in 0..4_usize,
        at in 0..7_usize,
    ) {
        let mut with_empty = answers.clone();
        let at = at.min(with_empty.len());
        with_empty.insert(at, answered(TIERS[tier], SOURCES[source], Vec::new()));
        prop_assert_eq!(merge(with_empty, key), merge(answers, key));
    }
}

/// A provider that answers every question later, and says what its
/// job found, or why it failed.
struct Slow(Result<Vec<Hint>, String>);

impl Provider for Slow {
    fn name(&self) -> &'static str {
        "slow"
    }
    fn tier(&self) -> Tier {
        Tier::External
    }
    fn answer(&self, _query: &Query) -> Answer {
        Answer::Later
    }
    fn later(&self, _query: &Query) -> Result<Vec<Hint>, String> {
        self.0.clone()
    }
}

/// A provider that implements nothing beyond `answer`.
struct Quick;

impl Provider for Quick {
    fn name(&self) -> &'static str {
        "quick"
    }
    fn tier(&self) -> Tier {
        Tier::Files
    }
    fn answer(&self, _query: &Query) -> Answer {
        Answer::None
    }
}

#[test]
fn a_provider_that_never_answers_later_finds_nothing_later() {
    let query = Query::Definitions("f".to_owned());
    assert_eq!(Quick.later(&query), Ok(Vec::new()));
    assert_eq!(Quick.later_counted(&query), Ok((Vec::new(), 0)));
}

#[test]
fn the_counted_answer_is_what_later_found_with_nothing_left_out() {
    let query = Query::Callers("f".to_owned());
    let found = vec![hint("a.rs", 1, "f"), hint("b.rs", 2, "g")];
    assert_eq!(
        Slow(Ok(found.clone())).later_counted(&query),
        Ok((found, 0))
    );
    assert_eq!(
        Slow(Err("the program is missing".to_owned())).later_counted(&query),
        Err("the program is missing".to_owned())
    );
}
