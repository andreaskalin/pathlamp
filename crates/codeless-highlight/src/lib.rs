//! The highlighting interface: a [`Highlighter`] trait, language
//! resolution from fence info strings, and checks on a highlighter's
//! output. Pure: no I/O, no process-global state; every highlighter
//! instance owns its own state. Highlighters produce token classes from
//! the fixed taxonomy (`codeless_model::TOKEN_CLASSES`), never colours.
//!
//! The scope tier of symbols lives here too: a highlighter given rule
//! files ([`Rules`], [`shipped_rules`]) returns the definitions and
//! references of a text beside its spans, from the same pass. Raw
//! scopes never leave this crate.

mod language;
mod lazy;
mod rules;
mod syntect;

pub use codeless_model::{SymbolKind, SymbolRole, TOKEN_CLASSES, is_token_class};
pub use language::{LanguageId, resolve_language};
pub use lazy::{CHECKPOINT_INTERVAL, Checkpointed, HighlightedLine, chunk_lines, viewport_order};
pub use rules::{RuleError, RuleErrorKind, RuleSet, Rules, shipped_rule_files, shipped_rules};
pub use syntect::{SyntectHighlighter, SyntectState};

use std::ops::Range;

/// The licence of every syntax definition the build embeds, as
/// markdown: for each one its path in the upstream bundle and its full
/// licence text, from two-face's own listing so that no syntax can be
/// left out and an upgrade of two-face changes the output by itself.
pub fn syntax_acknowledgements() -> String {
    let listing = two_face::acknowledgement::listing();
    let mut markdown = String::new();
    for licence in listing.for_syntaxes() {
        licence.write_md(&mut markdown);
    }
    markdown
}

/// A classed byte range of the highlighted text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpan {
    /// Byte range in the text given to [`Highlighter::highlight`].
    pub range: Range<usize>,
    /// A class from the token taxonomy, e.g. `token.keyword`.
    pub class: &'static str,
}

/// A name the text defines or uses, found from the highlighter's scopes
/// by the language's rule file. The caller, which knows the path, makes
/// a `codeless_model::Symbol` of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolSpan {
    pub name: String,
    pub kind: SymbolKind,
    pub role: SymbolRole,
    /// Byte range of the name in the text given to
    /// [`Highlighter::highlight`].
    pub range: Range<usize>,
}

/// The result of one call: the spans, the symbols, and the state to
/// resume from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Highlighted<S> {
    pub spans: Vec<TokenSpan>,
    /// In source order; empty for a backend or a language without
    /// rules.
    pub symbols: Vec<SymbolSpan>,
    /// Pass this to the next call to continue where this text ended.
    pub state: S,
}

/// A highlighting backend.
pub trait Highlighter {
    /// What a stateful backend carries from the end of one call to the
    /// start of the next. A stateless backend uses `()`.
    type State;

    /// Classes `text` as `language`. `state` is `None` at the start of a
    /// block or file, or the state returned by the previous call to
    /// resume mid-file. Text not covered by a span is plain.
    fn highlight(
        &self,
        language: LanguageId,
        text: &str,
        state: Option<&Self::State>,
    ) -> Highlighted<Self::State>;
}

/// Why a highlighter's output is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidSpan {
    /// The class is not in the token taxonomy.
    UnknownClass(String),
    /// The range is empty, reversed, out of bounds or not on character
    /// boundaries.
    BadRange(Range<usize>),
}

/// Checks that every span has a taxonomy class and a valid range in `text`.
pub fn validate_spans(text: &str, spans: &[TokenSpan]) -> Result<(), InvalidSpan> {
    for span in spans {
        if !is_token_class(span.class) {
            return Err(InvalidSpan::UnknownClass(span.class.to_string()));
        }
        let r = &span.range;
        let ok = r.start < r.end
            && r.end <= text.len()
            && text.is_char_boundary(r.start)
            && text.is_char_boundary(r.end);
        if !ok {
            return Err(InvalidSpan::BadRange(r.clone()));
        }
    }
    Ok(())
}

/// Why a highlighter's symbols are invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidSymbol {
    /// The range is empty, reversed, out of bounds or not on character
    /// boundaries.
    BadRange(Range<usize>),
    /// The text of the range is not the symbol's name.
    NotTheName(Range<usize>),
    /// The symbol starts before the one before it.
    OutOfOrder(Range<usize>),
    /// The definition overlaps the definition before it.
    Overlap(Range<usize>),
}

/// Checks that every symbol has a valid range in `text` whose text is
/// its name, that the symbols are in source order, and that no two
/// definitions overlap.
pub fn validate_symbols(text: &str, symbols: &[SymbolSpan]) -> Result<(), InvalidSymbol> {
    let mut last_start = 0;
    let mut definitions_end = 0;
    for symbol in symbols {
        let r = &symbol.range;
        let ok = r.start < r.end
            && r.end <= text.len()
            && text.is_char_boundary(r.start)
            && text.is_char_boundary(r.end);
        if !ok {
            return Err(InvalidSymbol::BadRange(r.clone()));
        }
        if text[r.clone()] != symbol.name {
            return Err(InvalidSymbol::NotTheName(r.clone()));
        }
        if r.start < last_start {
            return Err(InvalidSymbol::OutOfOrder(r.clone()));
        }
        last_start = r.start;
        if symbol.role == SymbolRole::Definition {
            if r.start < definitions_end {
                return Err(InvalidSymbol::Overlap(r.clone()));
            }
            definitions_end = r.end;
        }
    }
    Ok(())
}

#[cfg(test)]
mod acknowledgement_tests {
    use super::syntax_acknowledgements;

    #[test]
    fn every_syntax_in_the_listing_is_named_with_its_licence_text() {
        let text = syntax_acknowledgements();
        let listing = two_face::acknowledgement::listing();
        assert!(!listing.for_syntaxes().is_empty());
        for licence in listing.for_syntaxes() {
            let name = licence.rel_path.display().to_string();
            assert!(text.contains(&name), "{name} is missing");
            assert!(
                text.contains(licence.text.trim()),
                "the licence text of {name} is missing"
            );
        }
    }

    #[test]
    fn the_acknowledgements_do_not_end_without_a_newline() {
        assert!(syntax_acknowledgements().ends_with('\n'));
    }
}
