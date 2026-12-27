//! Property test of the generated help: for any bindings and labels,
//! every link of the help resolves to a line inside it, and the line a
//! key of the sheet points at holds that key.

use pathlamp_core::help::document;
use pathlamp_core::help::sheet::{Bound, Labelled};
use pathlamp_keymap::Context;
use pathlamp_markdown::{outline, parse};
use pathlamp_model::{BlockKind, Document, Span};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// A key as the keymap writes it; `|`, `\|`, `[` and the like show
/// literally, whatever markdown they hold.
fn key() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => "[a-zA-Z]{1,3}",
        1 => prop::sample::select(vec!["g g", "ctrl-x", "|", "\\|", "[", "*", "_", "f1", "T", "t"])
            .prop_map(str::to_owned),
    ]
}

/// A command string and what the label table says of it: a group of
/// the two the tests have, and a label, or nothing.
fn command() -> impl Strategy<Value = (String, Option<(usize, String)>)> {
    (
        prop::sample::select(vec!["a.one", "a.two x=1", "b.three", "c.four", "d.five"]),
        prop::option::of((0..2usize, "[a-z]{1,4}( [a-z]{1,4})?")),
    )
        .prop_map(|(command, label)| (command.to_owned(), label))
}

type Own = Vec<(String, (String, Option<(usize, String)>))>;

fn own() -> impl Strategy<Value = Own> {
    prop::collection::vec((key(), command()), 0..8)
}

/// The label table of one run: a command string has one label whatever
/// the context that binds it.
fn labelled(
    command: &str,
    labels: &[(String, Option<(usize, String)>)],
    rank: usize,
) -> Option<Labelled> {
    let (_, label) = labels.iter().find(|(c, _)| c == command)?;
    label.as_ref().map(|(group, label)| Labelled {
        group: format!("g{group}"),
        label: label.clone(),
        rank,
    })
}

fn bound(context: &str, own: &Own, labels: &[(String, Option<(usize, String)>)]) -> Vec<Bound> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for (keys, (command, _)) in own {
        if seen.contains(&keys.as_str()) {
            continue;
        }
        seen.push(keys);
        let rank = labels
            .iter()
            .position(|(c, _)| c == command)
            .unwrap_or_default();
        out.push(Bound {
            keys: keys.clone(),
            command: command.clone(),
            origin: "base".into(),
            context: context.into(),
            labelled: labelled(command, labels, rank),
            summary: None,
        });
    }
    out
}

fn plain(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| {
            if span.children.is_empty() {
                span.text.clone()
            } else {
                plain(&span.children)
            }
        })
        .collect()
}

fn link_texts(spans: &[Span], out: &mut Vec<(String, String)>) {
    for span in spans {
        if let Some(link) = &span.link {
            out.push((plain(std::slice::from_ref(span)), link.target.clone()));
        }
        link_texts(&span.children, out);
    }
}

/// The sheet's keys that are links: `(key, target)`, and how many keys
/// the sheet shows.
fn sheet_links(document: &Document) -> (Vec<(String, String)>, usize) {
    let table = document
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Table { .. }));
    let mut out = Vec::new();
    let mut keys = 0;
    for row in table.into_iter().flat_map(|table| &table.rows) {
        for pair in row.chunks(2) {
            keys += usize::from(!plain(&pair[0]).is_empty());
            link_texts(&pair[0], &mut out);
        }
    }
    (out, keys)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn every_link_resolves_to_a_line_and_a_sheet_key_points_at_its_entry(
        contexts in prop::collection::vec(own(), Context::ALL.len()),
        labels in prop::collection::vec(command(), 1..5),
        first in 0..Context::ALL.len(),
        columns in 1..5usize,
    ) {
        let names: Vec<&str> = Context::ALL.iter().map(|c| c.name()).collect();
        let held: Vec<Vec<Bound>> = names
            .iter()
            .zip(&contexts)
            .map(|(name, own)| bound(name, own, &labels))
            .collect();
        // What a context has in effect: its own keys over the ones of
        // the context it falls through to.
        let effective: Vec<(String, Vec<Bound>)> = Context::ALL
            .iter()
            .enumerate()
            .map(|(i, context)| {
                let mut all = held[i].clone();
                if let Some(next) = context.fallback() {
                    let j = names.iter().position(|n| *n == next.name()).unwrap();
                    let below = held[j].iter().filter(|b| !all.iter().any(|a| a.keys == b.keys));
                    all.extend(below.cloned().collect::<Vec<_>>());
                }
                (context.name().to_owned(), all)
            })
            .collect();
        let mut order = vec![effective[first].clone()];
        order.extend(effective.iter().enumerate().filter(|(i, _)| *i != first).map(|(_, e)| e.clone()));
        let groups = vec![("g0".to_owned(), "One".to_owned()), ("g1".to_owned(), "Two".to_owned())];
        let described = vec![("a.one".to_owned(), "Does one. More.".to_owned())];

        let text = document(names[first], columns, &order, &groups, &described);
        let parsed = parse("help:keys", TextStore::from_bytes(text.as_bytes()));
        prop_assert!(!parsed.parse_failed, "{text:?}");
        let lines = parsed.text.line_count();
        let slugs: Vec<String> = outline(&parsed).into_iter().map(|h| h.slug).collect();

        for link in parsed.links() {
            match link.target.strip_prefix("#L") {
                Some(n) => {
                    let n: usize = n.parse().unwrap();
                    prop_assert!((1..=lines).contains(&n), "{} of {lines}", link.target);
                }
                None => {
                    let slug = link.target.strip_prefix('#').expect("only links within the help");
                    prop_assert!(slugs.iter().any(|s| s == slug), "{}", link.target);
                }
            }
        }
        let (links, keys) = sheet_links(&parsed);
        prop_assert_eq!(links.len(), keys, "every key of the sheet is a link");
        for (key, target) in links {
            let n: usize = target.strip_prefix("#L").expect("a line").parse().unwrap();
            let line = parsed.text.line_text(n).unwrap();
            prop_assert!(line.starts_with("- "), "{key}: {line}");
            let keys = line[2..].split(" - ").next().unwrap();
            let shown: Vec<&str> = keys
                .split(", ")
                .map(|k| k.trim_matches('`').trim())
                .collect();
            prop_assert!(shown.contains(&key.as_str()), "{key}: {line}");
        }
    }
}
