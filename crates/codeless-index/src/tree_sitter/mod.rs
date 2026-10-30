//! The tree-sitter symbol source (`tree-sitter` feature): the tags of
//! a grammar's `tags.scm`, with the extent of each definition.
//!
//! The grammars are generated C, and the files they parse are
//! anyone's: the text goes to the parser as bytes of a `&str`, and of
//! what comes back only ranges inside the text, on its character
//! boundaries, are kept. Nothing here is `unsafe`.

mod registry;

use std::ops::Range;
use std::sync::OnceLock;

use codeless_model::{SymbolKind, SymbolRole};
use tree_sitter_tags::{TagsConfiguration, TagsContext};

use crate::SourceName;
use crate::source::{Found, SymbolSource};
use registry::GRAMMARS;

/// Symbols from tree-sitter's tags, in the languages of the registry.
pub struct TreeSitterSource {
    /// Each grammar's compiled query, by the registry's order, compiled
    /// when the first text of its language is put to the source; `None`
    /// for a query the crate rejects.
    configs: Vec<OnceLock<Option<TagsConfiguration>>>,
    id: String,
}

impl TreeSitterSource {
    /// The source over the shipped queries.
    pub fn shipped() -> Self {
        let parts = GRAMMARS.iter().flat_map(|grammar| {
            [grammar.crate_name, grammar.version]
                .into_iter()
                .chain(grammar.query.iter().copied())
                .map(str::as_bytes)
        });
        TreeSitterSource {
            configs: GRAMMARS.iter().map(|_| OnceLock::new()).collect(),
            id: format!(
                "tree-sitter/{}/{:016x}",
                env!("CARGO_PKG_VERSION"),
                crate::hash(parts)
            ),
        }
    }

    fn config(&self, grammar: usize) -> Option<&TagsConfiguration> {
        self.configs[grammar]
            .get_or_init(|| {
                let grammar = &GRAMMARS[grammar];
                TagsConfiguration::new(grammar.grammar.into(), &grammar.query.concat(), "").ok()
            })
            .as_ref()
    }
}

impl SymbolSource for TreeSitterSource {
    /// `tree-sitter`, this crate's version, and a hash of the grammar
    /// crates' names and versions and of the queries.
    fn id(&self) -> String {
        self.id.clone()
    }

    fn symbols(&self, path: &str, language: &str, text: &str) -> Option<Vec<Found>> {
        let config = self.config(registry::find(language, path)?)?;
        tags(config, text)
    }

    fn which(&self, language: &str) -> Option<SourceName> {
        registry::find(language, "").map(|_| SourceName::TreeSitter)
    }
}

/// The symbols of `text` by `config`, in source order; `None` where
/// the parser cannot be given the grammar.
fn tags(config: &TagsConfiguration, text: &str) -> Option<Vec<Found>> {
    let mut context = TagsContext::new();
    let (tags, _) = context.generate_tags(config, text.as_bytes(), None).ok()?;
    let mut found: Vec<Found> = tags
        .filter_map(Result::ok)
        .filter_map(|tag| {
            let range = tag.name_range;
            let inside = |r: &Range<usize>| {
                r.start <= r.end
                    && r.end <= text.len()
                    && text.is_char_boundary(r.start)
                    && text.is_char_boundary(r.end)
            };
            // First: an `@ignore`d name can come out of the crate as a
            // tag with no range and no syntax type.
            if range.is_empty() || !inside(&range) || !inside(&tag.range) {
                return None;
            }
            let role = if tag.is_definition {
                SymbolRole::Definition
            } else {
                SymbolRole::Reference
            };
            let syntax_type = config.syntax_type_name(tag.syntax_type_id);
            let kind = kind(syntax_type, role)?;
            // A query may tag a part beside the name (a call's
            // arguments): the extent covers both.
            let extent = tag.range.start.min(range.start)..tag.range.end.max(range.end);
            let (name, range) = if syntax_type == LABELLED {
                let range = extent.start..range.end;
                (label(&text[range.clone()]), range)
            } else {
                (text[range.clone()].to_owned(), range)
            };
            Some(Found {
                name,
                kind,
                role,
                range,
                extent: Some(extent),
            })
        })
        .collect();
    found.sort_by_key(|found| found.range.start);
    methods(&mut found);
    Some(found)
}

/// The capture of a definition named by its text from its start to
/// the end of its name, a Rust `impl` block's: `impl Display for
/// Point`, not `Point` (P80).
const LABELLED: &str = "impl";

/// The kind of a tag captured as `@definition.<name>` or
/// `@reference.<name>`; `None` for a name outside the vocabulary. A
/// reference may also be a `call` (of a function) or an
/// `implementation` (of an interface), and a definition an `impl`, a
/// class by its label.
fn kind(name: &str, role: SymbolRole) -> Option<SymbolKind> {
    match (name, role) {
        ("call", SymbolRole::Reference) => Some(SymbolKind::Function),
        ("implementation", SymbolRole::Reference) => Some(SymbolKind::Interface),
        (LABELLED, SymbolRole::Definition) => Some(SymbolKind::Class),
        _ => SymbolKind::from_name(name),
    }
}

/// A label as written, each run of white space one space: a header
/// written over several lines is one line in an outline.
fn label(written: &str) -> String {
    written.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A function defined directly in a class or an interface is a method,
/// where the query does not tell them apart (Python's, C++'s).
fn methods(found: &mut [Found]) {
    let kinds: Vec<(Range<usize>, SymbolKind)> = found
        .iter()
        .filter(|f| f.role == SymbolRole::Definition)
        .filter_map(|f| Some((f.extent.clone()?, f.kind)))
        .collect();
    for symbol in found.iter_mut() {
        if symbol.role != SymbolRole::Definition || symbol.kind != SymbolKind::Function {
            continue;
        }
        let Some(extent) = &symbol.extent else {
            continue;
        };
        let around = kinds
            .iter()
            .filter(|(outer, _)| {
                outer.start <= extent.start && extent.end <= outer.end && outer != extent
            })
            .min_by_key(|(outer, _)| outer.end - outer.start);
        if let Some((_, SymbolKind::Class | SymbolKind::Interface)) = around {
            symbol.kind = SymbolKind::Method;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tree-sitter-tags 0.27.1 hands out the last `@ignore`d name it
    /// queued as a tag with no range and syntax type 0, which a query
    /// with no other capture does not have.
    #[test]
    fn an_ignored_name_is_no_symbol() {
        let config = TagsConfiguration::new(
            tree_sitter_rust::LANGUAGE.into(),
            "(identifier) @ignore\n",
            "",
        )
        .unwrap();
        assert_eq!(tags(&config, "fn skipped() {}\n"), Some(Vec::new()));
    }
}
