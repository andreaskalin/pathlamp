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
//!
//! # Symbols
//!
//! The same pass finds the symbols of the text when the highlighter
//! was given a rule file for the language ([`Rules`]): every stretch's
//! scope stack, before it is reduced to a class, is put to the rules.
//! Touching stretches of one line that select the same rule are one
//! name (a syntax may split a name at punctuation). A rule that looks
//! at the neighbours of a name (`after`, `before`) is put to the
//! stretches of the whole line, which are therefore kept until the
//! line ends. A name and its neighbours never cross a line, so a text
//! highlighted line by line has the symbols of the text highlighted
//! whole.

use std::ops::Range;

use syntect::parsing::{ParseState, Scope, ScopeStack, ScopeStackOp, SyntaxReference, SyntaxSet};

use crate::rules::Selection;
use crate::{Highlighted, Highlighter, LanguageId, Rules, SymbolSpan, TokenSpan, resolve_language};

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
    /// The symbol rules, per language that has a rule file.
    symbol_rules: Vec<(LanguageId, Rules)>,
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
            symbol_rules: Vec::new(),
        }
    }

    /// The highlighter that also finds the symbols of a text in a
    /// language `rules` has a file for.
    pub fn with_rules(mut self, rules: Vec<(LanguageId, Rules)>) -> Self {
        self.symbol_rules = rules;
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
            None => self.run(self.syntaxes.find_syntax_plain_text(), None, text, state),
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
        symbol_rules: Option<&Rules>,
        text: &str,
        state: Option<&SyntectState>,
    ) -> Highlighted<SyntectState> {
        let mut state = state.cloned().unwrap_or_else(|| SyntectState {
            parse: ParseState::new(syntax),
            stack: ScopeStack::new(),
        });
        let mut spans: Vec<TokenSpan> = Vec::new();
        let mut symbols: Vec<SymbolSpan> = Vec::new();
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
                let mut out = Line {
                    text: line,
                    start: line_start,
                    spans: &mut spans,
                    symbols: &mut symbols,
                    stretches: Vec::new(),
                };
                self.collect(&mut state.stack, &ops, symbol_rules, &mut out);
            }
            line_start += line.len();
        }
        Highlighted {
            spans,
            symbols,
            state,
        }
    }

    /// Turns one line's scope operations into spans, merging neighbours
    /// of the same class, and into symbols when the language has rules.
    fn collect(
        &self,
        stack: &mut ScopeStack,
        ops: &[(usize, ScopeStackOp)],
        symbol_rules: Option<&Rules>,
        line: &mut Line,
    ) {
        let end = line.text.len();
        let mut stretch = |stack: &ScopeStack, range: Range<usize>| {
            let range = range.start..range.end.min(end);
            if range.start >= range.end {
                return;
            }
            if let Some(rules) = symbol_rules {
                line.stretches
                    .push((range.clone(), rules.select(stack.as_slice())));
            }
            if let Some(class) = class_of(&self.rules, stack.as_slice()) {
                line.class_stretch(class, range);
            }
        };
        let mut pos = 0;
        let mut applied = true;
        for (at, op) in ops {
            stretch(stack, pos..*at);
            pos = *at;
            if stack.apply(op).is_err() {
                applied = false;
                break;
            }
        }
        if applied {
            stretch(stack, pos..end);
        }
        if let Some(rules) = symbol_rules {
            line.find_names(rules);
        }
    }
}

/// One line of the text being highlighted, and what has been found.
struct Line<'a> {
    text: &'a str,
    /// Where the line starts in the text: spans and symbols are
    /// relative to the text.
    start: usize,
    spans: &'a mut Vec<TokenSpan>,
    symbols: &'a mut Vec<SymbolSpan>,
    /// Every stretch of the line, with what its scopes select.
    stretches: Vec<(Range<usize>, Option<Selection>)>,
}

impl Line<'_> {
    fn class_stretch(&mut self, class: &'static str, range: Range<usize>) {
        let range = self.start + range.start..self.start + range.end;
        match self.spans.last_mut() {
            Some(last) if last.class == class && last.range.end == range.start => {
                last.range.end = range.end;
            }
            _ => self.spans.push(TokenSpan { range, class }),
        }
    }

    /// Puts the line's stretches to the rules: touching stretches that
    /// select the same rule are one name.
    fn find_names(&mut self, rules: &Rules) {
        let text = self.text;
        let stretches = std::mem::take(&mut self.stretches);
        let trimmed = |range: &Range<usize>| text[range.clone()].trim();
        let mut name: Option<(usize, Range<usize>)> = None;
        for (at, (range, selection)) in stretches.iter().enumerate() {
            let rule = selection.as_ref().and_then(|selection| {
                // White space is no name, and has no neighbours to speak of.
                if trimmed(range).is_empty() && matches!(selection, Selection::Neighbours(_)) {
                    return None;
                }
                let previous = stretches[..at].iter().rev().map(|(r, _)| trimmed(r));
                let next = stretches[at + 1..].iter().map(|(r, _)| trimmed(r));
                rules.choose(
                    selection,
                    previous.into_iter().find(|t| !t.is_empty()),
                    next.into_iter().find(|t| !t.is_empty()),
                )
            });
            match (&mut name, rule) {
                (Some((open, name)), Some(rule)) if *open == rule && name.end == range.start => {
                    name.end = range.end;
                }
                _ => {
                    if let Some((rule, name)) = name.take() {
                        self.emit_name(rules, rule, name);
                    }
                    name = rule.map(|rule| (rule, range.clone()));
                }
            }
        }
        if let Some((rule, name)) = name {
            self.emit_name(rules, rule, name);
        }
    }

    /// A name read under `rule`, at `range` in the line: its text,
    /// trimmed, is a symbol unless it is empty, holds whitespace or is
    /// one of the ignored names.
    fn emit_name(&mut self, rules: &Rules, rule: usize, range: Range<usize>) {
        let text = &self.text[range.clone()];
        let name = text.trim();
        if name.is_empty() || name.contains(char::is_whitespace) || rules.ignores(name) {
            return;
        }
        let start = self.start + range.start + (text.len() - text.trim_start().len());
        let (kind, role) = rules.kind_of(rule);
        self.symbols.push(SymbolSpan {
            name: name.to_string(),
            kind,
            role,
            range: start..start + name.len(),
        });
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
        let rules = self
            .symbol_rules
            .iter()
            .find(|(id, _)| *id == language)
            .map(|(_, rules)| rules);
        self.run(self.syntax_for(language), rules, text, state)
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
