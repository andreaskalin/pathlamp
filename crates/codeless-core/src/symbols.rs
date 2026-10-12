//! The symbols of the open documents, as their highlighting jobs
//! extracted them (`docs/architecture.md`, Symbols; P50). The main loop
//! fills an entry when it collects a document's job; `sym.outline` and
//! `doc.outline` answer from it, and answer `complete: false` and
//! nothing for a document with no entry of its revision.

// Nothing outside the tests uses the store yet.
#![cfg_attr(not(test), expect(dead_code))]

use std::collections::HashMap;

use codeless_model::Symbol;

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

    /// Drops the entry of the document at `path`, which was closed.
    pub(crate) fn forget(&mut self, path: &str) {
        self.entries.remove(path);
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
