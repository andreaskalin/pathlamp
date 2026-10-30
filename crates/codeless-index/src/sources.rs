//! The chooser: one symbol source per language (P50). With the
//! `tree-sitter` feature, the tree-sitter source answers for the
//! languages its registry has and the scope tier for the rest; without
//! it, the scope tier alone. There is no merge: one answers.

use codeless_highlight::RuleSet;
use serde::{Deserialize, Serialize};

use crate::source::{Found, ScopeSource, SymbolSource};
#[cfg(feature = "tree-sitter")]
use crate::tree_sitter::TreeSitterSource;

/// Which source read a text, as `sym.*` results name it in `source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceName {
    /// The highlighter's scopes, by the language's rule file.
    #[serde(rename = "scopes")]
    Scopes,
    /// A tree-sitter grammar's tags.
    #[serde(rename = "tree-sitter")]
    TreeSitter,
}

impl SourceName {
    /// The name as it is serialised: `scopes`, `tree-sitter`.
    pub fn as_str(self) -> &'static str {
        match self {
            SourceName::Scopes => "scopes",
            SourceName::TreeSitter => "tree-sitter",
        }
    }
}

/// The symbol source of a build: the one source that answers for each
/// language. Its heavy parts (the syntax set, the compiled queries)
/// are loaded when the first text that needs them is put to it.
pub struct Sources {
    scopes: ScopeSource,
    #[cfg(feature = "tree-sitter")]
    tree_sitter: TreeSitterSource,
    id: String,
}

impl Sources {
    /// The chooser over the shipped rule files.
    pub fn shipped() -> Self {
        Self::new(RuleSet::shipped())
    }

    /// The chooser whose scope tier reads by `rules`.
    pub fn new(rules: RuleSet) -> Self {
        let scopes = ScopeSource::with_rules(rules);
        #[cfg(feature = "tree-sitter")]
        {
            let tree_sitter = TreeSitterSource::shipped();
            Sources {
                id: format!("{}+{}", tree_sitter.id(), scopes.id()),
                scopes,
                tree_sitter,
            }
        }
        #[cfg(not(feature = "tree-sitter"))]
        Sources {
            id: scopes.id(),
            scopes,
        }
    }
}

impl SymbolSource for Sources {
    /// Without the feature, the scope tier's id; with it, both ids, so
    /// that an index made by a build without the feature is not taken
    /// for one made with it, nor the other way round.
    fn id(&self) -> String {
        self.id.clone()
    }

    fn symbols(&self, path: &str, language: &str, text: &str) -> Option<Vec<Found>> {
        match self.which(language)? {
            SourceName::Scopes => self.scopes.symbols(path, language, text),
            #[cfg(feature = "tree-sitter")]
            SourceName::TreeSitter => self.tree_sitter.symbols(path, language, text),
            #[cfg(not(feature = "tree-sitter"))]
            SourceName::TreeSitter => None,
        }
    }

    /// Tree-sitter where it covers the language, else the scope tier
    /// where it does.
    fn which(&self, language: &str) -> Option<SourceName> {
        #[cfg(feature = "tree-sitter")]
        if let Some(name) = self.tree_sitter.which(language) {
            return Some(name);
        }
        self.scopes.which(language)
    }
}
