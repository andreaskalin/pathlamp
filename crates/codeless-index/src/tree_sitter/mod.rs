//! The tree-sitter symbol source (`tree-sitter` feature): the tags of
//! a grammar's `tags.scm`, with the extent of each definition.

mod registry;

use codeless_model::{SymbolKind, SymbolRole};

use crate::source::{Found, SymbolSource};

/// Symbols from tree-sitter's tags, in the languages of the registry.
pub struct TreeSitterSource;

impl TreeSitterSource {
    /// The source over the shipped queries.
    pub fn shipped() -> Self {
        TreeSitterSource
    }
}

impl SymbolSource for TreeSitterSource {
    fn id(&self) -> String {
        String::new()
    }

    fn symbols(&self, _path: &str, _language: &str, _text: &str) -> Option<Vec<Found>> {
        None
    }
}

/// The kind of a tag captured as `@definition.<name>` or
/// `@reference.<name>`; `None` for a name outside the vocabulary.
fn kind(_name: &str, _role: SymbolRole) -> Option<SymbolKind> {
    None
}
