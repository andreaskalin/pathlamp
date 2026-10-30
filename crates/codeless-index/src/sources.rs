//! The chooser: one symbol source per language.

use codeless_highlight::RuleSet;
use serde::{Deserialize, Serialize};

use crate::source::{Found, ScopeSource, SymbolSource};

/// Which source read a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceName {
    Scopes,
    TreeSitter,
}

impl SourceName {
    pub fn as_str(self) -> &'static str {
        ""
    }
}

/// The symbol source of a build.
pub struct Sources {
    scopes: ScopeSource,
}

impl Sources {
    pub fn shipped() -> Self {
        Self::new(RuleSet::shipped())
    }

    pub fn new(rules: RuleSet) -> Self {
        Sources {
            scopes: ScopeSource::with_rules(rules),
        }
    }
}

impl SymbolSource for Sources {
    fn id(&self) -> String {
        String::new()
    }

    fn symbols(&self, _path: &str, _language: &str, _text: &str) -> Option<Vec<Found>> {
        let _ = &self.scopes;
        None
    }
}
