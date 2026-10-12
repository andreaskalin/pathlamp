//! Rule files: what a definition and a reference look like in the
//! scopes of one language's syntax, as TOML data. A loader that takes
//! text, and the shipped files embedded in the binary.
//!
//! A file has `[[definition]]` and `[[reference]]` tables of `scope`,
//! `kind` and an optional `within`, and one `[ignore]` table of
//! `scopes` and `names` (see `rules/rust.toml` for the schema comment).

use std::fmt;
use std::ops::Range;

use codeless_model::{SymbolKind, SymbolRole};

use crate::LanguageId;
use syntect::parsing::Scope;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// One `[[definition]]` or `[[reference]]` table.
#[derive(Debug, Clone)]
pub(crate) struct Rule {
    pub(crate) scope: Scope,
    pub(crate) kind: SymbolKind,
    pub(crate) role: SymbolRole,
    /// Empty, or the rule holds only with one of these on the stack.
    pub(crate) within: Vec<Scope>,
}

/// One language's rules, parsed.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// Definitions and references together, in file order.
    pub(crate) rules: Vec<Rule>,
    pub(crate) ignore_scopes: Vec<Scope>,
    pub(crate) ignore_names: Vec<String>,
}

/// Why a rule file did not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleErrorKind {
    /// The text is not valid TOML.
    Syntax(String),
    /// A key the format does not have.
    UnknownKey(String),
    /// A `kind` outside the symbol vocabulary.
    UnknownKind(String),
    /// A `scope`, `within` or `ignore.scopes` entry that is no scope.
    BadScope(String),
    /// A rule lacks its `scope` or its `kind`.
    MissingKey(&'static str),
    /// A value is not of the type named.
    BadValue(&'static str),
}

/// A parse failure, naming the file and the 1-based line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleError {
    pub file: String,
    pub line: usize,
    pub kind: RuleErrorKind,
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, line {}: ", self.file, self.line)?;
        match &self.kind {
            RuleErrorKind::Syntax(e) => write!(f, "invalid TOML: {e}"),
            RuleErrorKind::UnknownKey(key) => write!(f, "unknown key `{key}`"),
            RuleErrorKind::UnknownKind(kind) => write!(f, "unknown kind `{kind}`"),
            RuleErrorKind::BadScope(scope) => write!(f, "`{scope}` is not a scope"),
            RuleErrorKind::MissingKey(key) => write!(f, "the rule has no `{key}`"),
            RuleErrorKind::BadValue(expected) => write!(f, "expected {expected}"),
        }
    }
}

impl std::error::Error for RuleError {}

/// A failure at a byte range of the file's text.
type At = (Range<usize>, RuleErrorKind);

impl Rules {
    /// Parses rule file `text`. `file` names it in errors.
    pub fn parse(file: &str, text: &str) -> Result<Rules, RuleError> {
        parse(text).map_err(|(span, kind)| RuleError {
            file: file.to_string(),
            line: 1 + text[..span.start.min(text.len())].matches('\n').count(),
            kind,
        })
    }
}

fn parse(text: &str) -> Result<Rules, At> {
    let table = DeTable::parse(text).map_err(|e| {
        (
            e.span().unwrap_or(0..0),
            RuleErrorKind::Syntax(e.message().to_string()),
        )
    })?;
    let mut rules = Rules::default();
    // Each rule with where its table starts, to put the two arrays
    // back into file order.
    let mut placed: Vec<(usize, Rule)> = Vec::new();
    for (key, value) in table.get_ref() {
        let role = match key.get_ref().as_ref() {
            "definition" => SymbolRole::Definition,
            "reference" => SymbolRole::Reference,
            "ignore" => {
                parse_ignore(value, &mut rules)?;
                continue;
            }
            other => return Err((key.span(), RuleErrorKind::UnknownKey(other.to_string()))),
        };
        let DeValue::Array(tables) = value.get_ref() else {
            return Err((value.span(), RuleErrorKind::BadValue("an array of tables")));
        };
        for table in tables {
            placed.push((table.span().start, parse_rule(table, role)?));
        }
    }
    placed.sort_by_key(|(start, _)| *start);
    rules.rules = placed.into_iter().map(|(_, rule)| rule).collect();
    Ok(rules)
}

fn parse_rule(table: &Spanned<DeValue<'_>>, role: SymbolRole) -> Result<Rule, At> {
    let DeValue::Table(entries) = table.get_ref() else {
        return Err((table.span(), RuleErrorKind::BadValue("an array of tables")));
    };
    let (mut scope, mut kind, mut within) = (None, None, Vec::new());
    for (key, value) in entries {
        match key.get_ref().as_ref() {
            "scope" => scope = Some(parse_scope(value)?),
            "kind" => {
                let name = string(value)?;
                let known = SymbolKind::from_name(name)
                    .ok_or_else(|| (value.span(), RuleErrorKind::UnknownKind(name.to_string())))?;
                kind = Some(known);
            }
            "within" => within = parse_scopes(value)?,
            other => return Err((key.span(), RuleErrorKind::UnknownKey(other.to_string()))),
        }
    }
    let missing = |key| (table.span(), RuleErrorKind::MissingKey(key));
    Ok(Rule {
        scope: scope.ok_or_else(|| missing("scope"))?,
        kind: kind.ok_or_else(|| missing("kind"))?,
        role,
        within,
    })
}

fn parse_ignore(table: &Spanned<DeValue<'_>>, rules: &mut Rules) -> Result<(), At> {
    let DeValue::Table(entries) = table.get_ref() else {
        return Err((table.span(), RuleErrorKind::BadValue("a table")));
    };
    for (key, value) in entries {
        match key.get_ref().as_ref() {
            "scopes" => rules.ignore_scopes = parse_scopes(value)?,
            "names" => {
                rules.ignore_names = strings(value)?
                    .iter()
                    .map(|name| string(name).map(str::to_string))
                    .collect::<Result<_, _>>()?;
            }
            other => return Err((key.span(), RuleErrorKind::UnknownKey(other.to_string()))),
        }
    }
    Ok(())
}

fn string<'a>(value: &'a Spanned<DeValue<'_>>) -> Result<&'a str, At> {
    value
        .get_ref()
        .as_str()
        .ok_or_else(|| (value.span(), RuleErrorKind::BadValue("a string")))
}

fn strings<'a, 'i>(value: &'a Spanned<DeValue<'i>>) -> Result<&'a [Spanned<DeValue<'i>>], At> {
    match value.get_ref() {
        DeValue::Array(entries) if entries.iter().all(|e| e.get_ref().is_str()) => Ok(entries),
        _ => Err((value.span(), RuleErrorKind::BadValue("an array of strings"))),
    }
}

fn parse_scopes(value: &Spanned<DeValue<'_>>) -> Result<Vec<Scope>, At> {
    strings(value)?.iter().map(parse_scope).collect()
}

/// A scope is dot-separated atoms, none empty, without whitespace, and
/// no more of them than syntect holds.
fn parse_scope(value: &Spanned<DeValue<'_>>) -> Result<Scope, At> {
    let text = string(value)?;
    let bad = || (value.span(), RuleErrorKind::BadScope(text.to_string()));
    if text
        .split('.')
        .any(|atom| atom.is_empty() || atom.contains(char::is_whitespace))
    {
        return Err(bad());
    }
    Scope::new(text).map_err(|_| bad())
}

/// The shipped rules of every language that has a file, parsed.
pub fn shipped_rules() -> Vec<(LanguageId, Rules)> {
    Vec::new()
}
