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

/// Whether this build reads users' tag queries: whether it has the
/// `tree-sitter` feature. Where it does not, a query file is not read
/// and nothing is reported about it.
pub const READS_QUERIES: bool = cfg!(feature = "tree-sitter");

/// A tags query of the user's own for a language, as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserQuery {
    /// The language id.
    pub language: String,
    /// The file it was read from, as shown to the user.
    pub path: String,
    pub text: String,
}

/// Why a user's query is not in effect; the bundled one stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryIssue {
    pub language: String,
    pub path: String,
    pub reason: String,
}

/// The query in effect for a language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryInfo {
    pub text: String,
    /// The user's file; `None` for the bundled query.
    pub origin: Option<String>,
    /// The grammar crate and its version: `tree-sitter-rust 0.24.2`.
    pub grammar: String,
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
        Self::with_queries(rules, &[]).0
    }

    /// The chooser with the user's `queries` over the bundled ones, and
    /// what was wrong with those not taken. Without the `tree-sitter`
    /// feature no query is read and there is nothing to report.
    pub fn with_queries(rules: RuleSet, queries: &[UserQuery]) -> (Self, Vec<QueryIssue>) {
        let scopes = ScopeSource::with_rules(rules);
        #[cfg(feature = "tree-sitter")]
        {
            let (tree_sitter, issues) = TreeSitterSource::with_queries(queries);
            let sources = Sources {
                id: format!("{}+{}", tree_sitter.id(), scopes.id()),
                scopes,
                tree_sitter,
            };
            (sources, issues)
        }
        #[cfg(not(feature = "tree-sitter"))]
        {
            let _ = queries;
            let sources = Sources {
                id: scopes.id(),
                scopes,
            };
            (sources, Vec::new())
        }
    }

    /// The query in effect for `language`; `None` where the build has no
    /// grammar for it.
    pub fn query(&self, language: &str) -> Option<QueryInfo> {
        #[cfg(feature = "tree-sitter")]
        return self.tree_sitter.query(language);
        #[cfg(not(feature = "tree-sitter"))]
        {
            let _ = language;
            None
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
