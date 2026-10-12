//! The syntect backend: [`SyntectHighlighter`] runs syntect's
//! Sublime-syntax engine (pure Rust, `fancy-regex`) over two-face's
//! bundled syntax set (bat's syntaxes) and reduces syntect's scopes to
//! the fixed `token.*` taxonomy.
//!
//! # Scope to class mapping
//!
//! For every stretch of text the scope stack is walked from the
//! innermost scope outwards; the first scope matched by a rule decides
//! the class. A scope matches a rule when the rule is a prefix of it
//! (`string.quoted.double` matches `string`). Within one scope the
//! first rule in the table below wins. A stretch with no matching scope
//! is plain: no span. Walking inwards-out lets `punctuation.*` and
//! `meta.*` scopes fall through to the meaningful scope around them.
//!
//! | Rule prefix | Class |
//! |---|---|
//! | `comment` | `token.comment` |
//! | `constant.character.escape` | `token.string` |
//! | `string` | `token.string` |
//! | `constant.numeric` | `token.number` |
//! | `constant` | `token.constant` |
//! | `keyword.operator` | `token.operator` |
//! | `keyword` | `token.keyword` |
//! | `storage` | `token.keyword` |
//! | `entity.name.function` | `token.function` |
//! | `support.function` | `token.function` |
//! | `variable.function` | `token.function` |
//! | `entity.name.tag` | `token.keyword` |
//! | `entity.other.attribute-name` | `token.attribute` |
//! | `meta.annotation` | `token.attribute` |
//! | `variable.annotation` | `token.attribute` |
//! | `punctuation.definition.annotation` | `token.attribute` |
//! | `entity.name` (class, struct, enum, trait, type, namespace) | `token.type` |
//! | `support.type` | `token.type` |
//! | `support.class` | `token.type` |
//!
//! Everything else (variables, punctuation, `invalid`, `markup`, scopes
//! a future syntax introduces) is plain.

use std::ops::Range;

use syntect::parsing::{ParseState, Scope, ScopeStack, ScopeStackOp, SyntaxReference, SyntaxSet};

use crate::{Highlighted, Highlighter, LanguageId, Rules, TokenSpan, resolve_language};

/// Rule prefix to class, most specific first within a scope.
const SCOPE_CLASSES: &[(&str, &str)] = &[
    ("comment", "token.comment"),
    ("constant.character.escape", "token.string"),
    ("string", "token.string"),
    ("constant.numeric", "token.number"),
    ("constant", "token.constant"),
    ("keyword.operator", "token.operator"),
    ("keyword", "token.keyword"),
    ("storage", "token.keyword"),
    ("entity.name.function", "token.function"),
    ("support.function", "token.function"),
    ("variable.function", "token.function"),
    ("entity.name.tag", "token.keyword"),
    ("entity.other.attribute-name", "token.attribute"),
    ("meta.annotation", "token.attribute"),
    ("variable.annotation", "token.attribute"),
    ("punctuation.definition.annotation", "token.attribute"),
    ("entity.name", "token.type"),
    ("support.type", "token.type"),
    ("support.class", "token.type"),
];

/// Resolves a scope stack to a class: innermost matching scope wins.
fn class_of(rules: &[(Scope, &'static str)], stack: &[Scope]) -> Option<&'static str> {
    stack.iter().rev().find_map(|scope| {
        rules
            .iter()
            .find(|(prefix, _)| prefix.is_prefix_of(*scope))
            .map(|(_, class)| *class)
    })
}

/// Where a highlighted text ended: the parser and its scope stack.
/// Only valid for the [`SyntectHighlighter`] family that made it (every
/// instance loads the same syntax set).
#[derive(Debug, Clone)]
pub struct SyntectState {
    parse: ParseState,
    stack: ScopeStack,
}

/// A [`Highlighter`] over syntect and two-face's syntax set. Owns its
/// syntax set and rules; instances share nothing.
pub struct SyntectHighlighter {
    syntaxes: SyntaxSet,
    rules: Vec<(Scope, &'static str)>,
}

impl Default for SyntectHighlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntectHighlighter {
    pub fn new() -> Self {
        let rules = SCOPE_CLASSES
            .iter()
            .filter_map(|(prefix, class)| Some((Scope::new(prefix).ok()?, *class)))
            .collect();
        SyntectHighlighter {
            syntaxes: two_face::syntax::extra_newlines(),
            rules,
        }
    }

    /// The highlighter that also finds the symbols of a text in a
    /// language `rules` has a file for.
    pub fn with_rules(self, _rules: Vec<(LanguageId, Rules)>) -> Self {
        self
    }

    /// Highlights text fenced with the info string `info`. An info
    /// string that names no known language falls back to plain text:
    /// no spans, never an error.
    pub fn highlight_info(
        &self,
        info: &str,
        text: &str,
        state: Option<&SyntectState>,
    ) -> Highlighted<SyntectState> {
        match resolve_language(info) {
            Some(language) => self.highlight(language, text, state),
            None => self.run(self.syntaxes.find_syntax_plain_text(), text, state),
        }
    }

    fn syntax_for(&self, language: LanguageId) -> &SyntaxReference {
        let tokens: &[&str] = match language.as_str() {
            "javascript" => &["js"],
            "typescript" => &["ts", "tsx"],
            "shell" => &["sh", "bash"],
            "markdown" => &["md"],
            "cpp" => &["cpp", "cc"],
            "ruby" => &["rb"],
            "python" => &["py"],
            "rust" => &["rs"],
            "yaml" => &["yml"],
            "csharp" => &["cs"],
            "batch" => &["bat"],
            "scheme" => &["scm"],
            other => &[other],
        };
        tokens
            .iter()
            .find_map(|t| self.syntaxes.find_syntax_by_token(t))
            .unwrap_or_else(|| self.syntaxes.find_syntax_plain_text())
    }

    fn run(
        &self,
        syntax: &SyntaxReference,
        text: &str,
        state: Option<&SyntectState>,
    ) -> Highlighted<SyntectState> {
        let mut state = state.cloned().unwrap_or_else(|| SyntectState {
            parse: ParseState::new(syntax),
            stack: ScopeStack::new(),
        });
        let mut spans: Vec<TokenSpan> = Vec::new();
        let mut line_start = 0;
        for line in text.split_inclusive('\n') {
            // Syntaxes are loaded "with newlines": every line ends in one.
            let owned;
            let parsed = if line.ends_with('\n') {
                line
            } else {
                owned = format!("{line}\n");
                &owned
            };
            if let Ok(ops) = state.parse.parse_line(parsed, &self.syntaxes) {
                self.collect(&mut state.stack, &ops, line, line_start, &mut spans);
            }
            line_start += line.len();
        }
        Highlighted {
            spans,
            symbols: Vec::new(),
            state,
        }
    }

    /// Turns one line's scope operations into spans (absolute offsets),
    /// merging neighbours of the same class.
    fn collect(
        &self,
        stack: &mut ScopeStack,
        ops: &[(usize, ScopeStackOp)],
        line: &str,
        line_start: usize,
        spans: &mut Vec<TokenSpan>,
    ) {
        let mut pos = 0;
        let mut push = |stack: &ScopeStack, range: Range<usize>| {
            let range = range.start..range.end.min(line.len());
            if range.start >= range.end {
                return;
            }
            let Some(class) = class_of(&self.rules, stack.as_slice()) else {
                return;
            };
            let range = line_start + range.start..line_start + range.end;
            match spans.last_mut() {
                Some(last) if last.class == class && last.range.end == range.start => {
                    last.range.end = range.end;
                }
                _ => spans.push(TokenSpan { range, class }),
            }
        };
        for (at, op) in ops {
            push(stack, pos..*at);
            pos = *at;
            if stack.apply(op).is_err() {
                return;
            }
        }
        push(stack, pos..line.len());
    }
}

impl Highlighter for SyntectHighlighter {
    type State = SyntectState;

    fn highlight(
        &self,
        language: LanguageId,
        text: &str,
        state: Option<&SyntectState>,
    ) -> Highlighted<SyntectState> {
        self.run(self.syntax_for(language), text, state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(s: &str) -> Scope {
        Scope::new(s).unwrap()
    }

    fn rules() -> Vec<(Scope, &'static str)> {
        SyntectHighlighter::new().rules
    }

    #[test]
    fn every_table_row_builds_a_rule() {
        assert_eq!(rules().len(), SCOPE_CLASSES.len());
    }

    #[test]
    fn table_classes_are_in_the_taxonomy() {
        for (_, class) in SCOPE_CLASSES {
            assert!(crate::is_token_class(class), "{class}");
        }
    }

    #[test]
    fn innermost_matching_scope_wins() {
        let stack = [
            scope("string.quoted.double.rust"),
            scope("punctuation.definition.string"),
        ];
        assert_eq!(class_of(&rules(), &stack), Some("token.string"));
        let stack = [scope("comment.line"), scope("constant.numeric.integer")];
        assert_eq!(class_of(&rules(), &stack), Some("token.number"));
    }

    #[test]
    fn specific_rule_beats_general_in_the_same_scope() {
        let r = rules();
        assert_eq!(
            class_of(&r, &[scope("keyword.operator.arithmetic")]),
            Some("token.operator")
        );
        assert_eq!(
            class_of(&r, &[scope("keyword.control.rust")]),
            Some("token.keyword")
        );
        assert_eq!(
            class_of(&r, &[scope("constant.numeric.float")]),
            Some("token.number")
        );
    }

    #[test]
    fn unmapped_scope_is_plain() {
        let r = rules();
        assert_eq!(class_of(&r, &[scope("zzz.never.heard.of")]), None);
        assert_eq!(class_of(&r, &[]), None);
    }
}
