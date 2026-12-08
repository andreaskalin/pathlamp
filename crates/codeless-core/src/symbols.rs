//! The symbols of the open documents, as their highlighting jobs
//! extracted them (`docs/architecture.md`, Symbols; P50). The main loop
//! fills an entry when it collects a document's job; `sym.outline` and
//! `doc.outline` answer from it, and answer `complete: false` and
//! nothing for a document with no entry of its revision.

use std::collections::HashMap;

use codeless_index::SourceName;
use codeless_model::{Location, Symbol, SymbolKind, SymbolRole};
use codeless_text::Range;
use schemars::JsonSchema;
use serde::Serialize;

/// What has been extracted, by document path: the definitions and the
/// references of one revision of each document, in source order.
#[derive(Default)]
pub(crate) struct Symbols {
    entries: HashMap<String, (u64, Vec<Symbol>)>,
}

impl Symbols {
    /// Stores the symbols of the document at `path` as extracted from
    /// its `revision`, in place of whatever was stored for the path.
    pub(crate) fn store(&mut self, path: &str, revision: u64, symbols: Vec<Symbol>) {
        self.entries.insert(path.to_owned(), (revision, symbols));
    }

    /// The symbols of the document at `path`, when they were extracted
    /// from `revision`: `None` for a path with no entry and for an
    /// entry of another revision, which is as good as none.
    pub(crate) fn of(&self, path: &str, revision: u64) -> Option<&[Symbol]> {
        let (stored, symbols) = self.entries.get(path)?;
        (*stored == revision).then_some(symbols.as_slice())
    }

    /// Drops every entry: the rules they were extracted by changed.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Drops the entry of the document at `path`, which was closed.
    pub(crate) fn forget(&mut self, path: &str) {
        self.entries.remove(path);
    }
}

/// Which symbol source answers for a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    /// The highlighter's scopes, by the language's rule file.
    Scopes,
    /// A tree-sitter grammar's tags (the `tree-sitter` feature).
    #[serde(rename = "tree-sitter")]
    TreeSitter,
    /// No source knows the document's language, or it has none.
    None,
}

impl From<Option<SourceName>> for Source {
    /// The source a chooser names; `None` for a language it does not
    /// cover.
    fn from(name: Option<SourceName>) -> Self {
        match name {
            Some(SourceName::Scopes) => Source::Scopes,
            Some(SourceName::TreeSitter) => Source::TreeSitter,
            None => Source::None,
        }
    }
}

/// What `sym.outline` returns, and `sym.upgraded` carries.
#[derive(Serialize, JsonSchema)]
pub(crate) struct Outline {
    /// The document's definitions, in source order.
    pub(crate) symbols: Vec<Definition>,
    /// `scopes`, `tree-sitter`, or `none` for a document no symbol
    /// source reads.
    pub(crate) source: Source,
    /// False while an open document's symbols are still being
    /// extracted: `symbols` is empty until they are.
    pub(crate) complete: bool,
}

/// A definition of `sym.outline`: a symbol without its role.
#[derive(Serialize, JsonSchema)]
pub(crate) struct Definition {
    pub(crate) name: String,
    pub(crate) kind: SymbolKind,
    /// 1 for a definition at the top of its file.
    pub(crate) level: u8,
    /// The start of the name.
    pub(crate) location: Location,
    /// The range of the whole definition, when the source knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) extent: Option<Range>,
    /// Of a candidate of an external index: whether its file changed
    /// after the index recorded it. `sym.outline` has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stale: Option<bool>,
}

impl Definition {
    /// The definition `symbol` is.
    pub(crate) fn of(symbol: &Symbol) -> Self {
        Definition {
            name: symbol.name.clone(),
            kind: symbol.kind,
            level: symbol.level,
            location: symbol.location.clone(),
            extent: symbol.extent,
            stale: symbol.stale,
        }
    }
}

impl Outline {
    /// The outline of a document whose extracted `symbols` these are:
    /// its definitions.
    pub(crate) fn complete(symbols: &[Symbol], source: Source) -> Self {
        Outline {
            symbols: symbols
                .iter()
                .filter(|symbol| symbol.role == SymbolRole::Definition)
                .map(Definition::of)
                .collect(),
            source,
            complete: true,
        }
    }

    /// The outline of an open document whose symbols are not extracted
    /// yet.
    pub(crate) fn pending(source: Source) -> Self {
        Outline {
            symbols: Vec::new(),
            source,
            complete: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use codeless_model::{Location, SymbolKind, SymbolRole};
    use codeless_text::Pos;

    use super::*;

    const PATH: &str = "/src/lib.rs";

    fn function(name: &str, role: SymbolRole, offset: usize) -> Symbol {
        Symbol {
            name: name.to_owned(),
            kind: SymbolKind::Function,
            role,
            location: Location::new(
                PATH,
                Pos {
                    offset,
                    line: 1,
                    col: offset + 1,
                },
            ),
            extent: None,
            level: 1,
            stale: None,
        }
    }

    fn extracted() -> Vec<Symbol> {
        vec![
            function("main", SymbolRole::Definition, 3),
            function("run", SymbolRole::Reference, 12),
        ]
    }

    #[test]
    fn the_store_answers_only_for_the_revision_it_was_filled_for() {
        let mut symbols = Symbols::default();
        symbols.store(PATH, 1, extracted());
        assert_eq!(symbols.of(PATH, 1), Some(extracted().as_slice()));
        assert_eq!(symbols.of(PATH, 2), None, "an entry of another revision");
        assert_eq!(symbols.of("/src/main.rs", 1), None, "another document");
    }

    #[test]
    fn a_document_with_no_symbols_is_stored_as_extracted_and_empty() {
        let mut symbols = Symbols::default();
        assert_eq!(symbols.of(PATH, 1), None);
        symbols.store(PATH, 1, Vec::new());
        assert_eq!(symbols.of(PATH, 1), Some([].as_slice()));
    }

    #[test]
    fn storing_a_new_revision_replaces_the_documents_entry() {
        let mut symbols = Symbols::default();
        symbols.store(PATH, 1, extracted());
        symbols.store(PATH, 2, vec![function("main", SymbolRole::Definition, 3)]);
        assert_eq!(symbols.of(PATH, 1), None);
        assert_eq!(
            symbols.of(PATH, 2),
            Some([function("main", SymbolRole::Definition, 3)].as_slice())
        );
    }

    #[test]
    fn forgetting_a_closed_document_drops_its_entry_and_no_other() {
        let mut symbols = Symbols::default();
        symbols.store(PATH, 1, extracted());
        symbols.store("/src/main.rs", 1, Vec::new());
        symbols.forget(PATH);
        assert_eq!(symbols.of(PATH, 1), None);
        assert_eq!(symbols.of("/src/main.rs", 1), Some([].as_slice()));
    }
}
