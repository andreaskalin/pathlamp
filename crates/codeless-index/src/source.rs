//! Where symbols come from: the [`SymbolSource`] interface and the
//! scope tier behind it.

use codeless_highlight::SyntectHighlighter;
use codeless_model::Symbol;
use codeless_text::TextStore;

pub use codeless_highlight::SymbolSpan;

/// Something that finds the symbols of a text in the languages it
/// covers. The scope tier is one; a tree-sitter source is another.
pub trait SymbolSource: Send + Sync {
    /// What a cache of this source's symbols is valid for: the source,
    /// its version and its rules. Another id means other symbols.
    fn id(&self) -> String;

    /// The definitions and references of `text`, in source order, each
    /// with the byte range of its name; `None` for a `language` (as
    /// `codeless_source::detect_language` names it) the source does
    /// not cover.
    fn symbols(&self, language: &str, text: &str) -> Option<Vec<SymbolSpan>>;
}

/// The scope tier: symbols from the highlighter's scopes, by the rule
/// file of the language.
pub struct ScopeSource {
    highlighter: SyntectHighlighter,
    id: String,
}

impl ScopeSource {
    /// The source over the shipped rule files.
    pub fn shipped() -> Self {
        todo!("ScopeSource::shipped")
    }
}

impl SymbolSource for ScopeSource {
    fn id(&self) -> String {
        todo!("ScopeSource::id")
    }

    fn symbols(&self, _language: &str, _text: &str) -> Option<Vec<SymbolSpan>> {
        todo!("ScopeSource::symbols")
    }
}

/// The symbols a source found in `text`, the text of the file at
/// `path`: each at the start of its name, at level 1 and with no
/// extent, which is all a source that gives name ranges knows.
pub fn located(_path: &str, _text: &TextStore, _spans: Vec<SymbolSpan>) -> Vec<Symbol> {
    todo!("located")
}
