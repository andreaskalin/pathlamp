//! Where symbols come from: the [`SymbolSource`] interface and the
//! scope tier behind it.

use codeless_highlight::{
    Highlighter, LanguageId, SyntectHighlighter, resolve_language, shipped_rule_files,
    shipped_rules,
};
use codeless_model::{Location, Symbol};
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
    /// The languages that have a rule file.
    covered: Vec<LanguageId>,
    id: String,
}

impl ScopeSource {
    /// The source over the shipped rule files.
    pub fn shipped() -> Self {
        let rules = shipped_rules();
        let texts = shipped_rule_files()
            .iter()
            .flat_map(|(language, text)| [language.as_bytes(), text.as_bytes()]);
        ScopeSource {
            covered: rules.iter().map(|(language, _)| *language).collect(),
            highlighter: SyntectHighlighter::new().with_rules(rules),
            id: format!(
                "scopes/{}/{:016x}",
                env!("CARGO_PKG_VERSION"),
                crate::hash(texts)
            ),
        }
    }
}

impl SymbolSource for ScopeSource {
    /// `scopes`, this crate's version, and a hash of the rule files.
    fn id(&self) -> String {
        self.id.clone()
    }

    /// Each line goes to the highlighter without its line ending, as
    /// the viewer gives it the lines of an open document.
    fn symbols(&self, language: &str, text: &str) -> Option<Vec<SymbolSpan>> {
        let language = resolve_language(language).filter(|id| self.covered.contains(id))?;
        let mut symbols = Vec::new();
        let mut state = None;
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            let code = line.strip_suffix('\n').unwrap_or(line);
            let code = code.strip_suffix('\r').unwrap_or(code);
            let highlighted = self.highlighter.highlight(language, code, state.as_ref());
            symbols.extend(highlighted.symbols.into_iter().map(|mut symbol| {
                symbol.range = symbol.range.start + start..symbol.range.end + start;
                symbol
            }));
            state = Some(highlighted.state);
            start += line.len();
        }
        Some(symbols)
    }
}

/// The symbols a source found in `text`, the text of the file at
/// `path`: each at the start of its name, at level 1 and with no
/// extent, which is all a source that gives name ranges knows.
pub fn located(path: &str, text: &TextStore, spans: Vec<SymbolSpan>) -> Vec<Symbol> {
    spans
        .into_iter()
        .filter_map(|span| {
            let pos = text.offset_to_pos(span.range.start).ok()?;
            Some(Symbol {
                name: span.name,
                kind: span.kind,
                role: span.role,
                location: Location::new(path, pos),
                extent: None,
                level: 1,
            })
        })
        .collect()
}
