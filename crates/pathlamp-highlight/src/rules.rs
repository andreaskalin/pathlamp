//! Rule files: what a definition and a reference look like in the
//! scopes of one language's syntax, as TOML data. A loader that takes
//! text, and the shipped files embedded in the binary.
//!
//! A file has `[[definition]]` and `[[reference]]` tables of `scope`,
//! `kind` and optional `within`, `after` and `before`, and one
//! `[ignore]` table of `scopes` and `names` (see `rules/rust.toml` for
//! the schema comment).

use std::fmt;
use std::ops::Range;

use pathlamp_model::{SymbolKind, SymbolRole};

use crate::{LanguageId, resolve_language};
use syntect::parsing::Scope;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// One `[[definition]]` or `[[reference]]` table.
#[derive(Debug, Clone)]
struct Rule {
    scope: Scope,
    kind: SymbolKind,
    role: SymbolRole,
    /// Empty, or the rule holds only with one of these on the stack.
    within: Vec<Scope>,
    /// Empty, or the rule holds only when the nearest stretch before
    /// the name that is not white space has one of these texts.
    after: Vec<String>,
    /// The same for the nearest stretch after the name.
    before: Vec<String>,
}

impl Rule {
    fn looks_at_neighbours(&self) -> bool {
        !self.after.is_empty() || !self.before.is_empty()
    }

    /// Whether the neighbours of a stretch, as trimmed text, are the
    /// ones the rule wants.
    fn neighbours_hold(&self, previous: Option<&str>, next: Option<&str>) -> bool {
        let wants = |texts: &[String], neighbour: Option<&str>| {
            texts.is_empty() || neighbour.is_some_and(|n| texts.iter().any(|t| t == n))
        };
        wants(&self.after, previous) && wants(&self.before, next)
    }
}

/// What the scopes of a stretch select, before its neighbours are
/// known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Selection {
    /// A rule that looks at no neighbour.
    Rule(usize),
    /// The rules that hold for the scopes, in file order, the first of
    /// which looks at its neighbours: the neighbours choose.
    Neighbours(Vec<usize>),
}

/// One language's rules, parsed.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// Definitions and references together, in file order.
    rules: Vec<Rule>,
    ignore_scopes: Vec<Scope>,
    ignore_names: Vec<String>,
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
    /// A rule on a base scope, which every stretch of the file has,
    /// with neither `after` nor `before`.
    BaseScope(String),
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
        write!(f, "{}, line {}: {}", self.file, self.line, self.kind)
    }
}

impl fmt::Display for RuleErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleErrorKind::Syntax(e) => write!(f, "invalid TOML: {e}"),
            RuleErrorKind::UnknownKey(key) => write!(f, "unknown key `{key}`"),
            RuleErrorKind::UnknownKind(kind) => write!(f, "unknown kind `{kind}`"),
            RuleErrorKind::BadScope(scope) => write!(f, "`{scope}` is not a scope"),
            RuleErrorKind::BaseScope(scope) => write!(
                f,
                "`{scope}` is on every stretch: the rule needs `after` or `before`"
            ),
            RuleErrorKind::MissingKey(key) => write!(f, "the rule has no `{key}`"),
            RuleErrorKind::BadValue(expected) => write!(f, "expected {expected}"),
        }
    }
}

impl std::error::Error for RuleError {}

/// A failure at a byte range of the file's text.
type At = (Range<usize>, RuleErrorKind);

impl Rules {
    /// What a stretch of text with the scope stack `stack` selects.
    /// The stack is walked innermost out; the first scope that some
    /// rule's `scope` is a prefix of selects, among the rules matching
    /// that scope, the first in file order whose `within` is empty or
    /// has an entry that is a prefix of some scope on the stack, and
    /// whose `after` and `before` hold ([`Rules::choose`]). Nothing
    /// under an ignored scope selects a rule.
    pub(crate) fn select(&self, stack: &[Scope]) -> Option<Selection> {
        let scope = stack
            .iter()
            .rev()
            .find(|scope| self.rules.iter().any(|r| r.scope.is_prefix_of(**scope)))?;
        let on_stack = |prefix: &Scope| stack.iter().any(|s| prefix.is_prefix_of(*s));
        if self.ignore_scopes.iter().any(on_stack) {
            return None;
        }
        let mut holding = (0..self.rules.len()).filter(|&i| {
            let r = &self.rules[i];
            r.scope.is_prefix_of(*scope) && (r.within.is_empty() || r.within.iter().any(on_stack))
        });
        let first = holding.next()?;
        if !self.rules[first].looks_at_neighbours() {
            return Some(Selection::Rule(first));
        }
        Some(Selection::Neighbours(
            std::iter::once(first).chain(holding).collect(),
        ))
    }

    /// The rule a stretch selects, as an index for [`Rules::kind_of`],
    /// given the trimmed texts of the nearest stretches before
    /// (`previous`) and after it (`next`) that are not white space: the
    /// first rule of the selection whose neighbours hold.
    pub(crate) fn choose(
        &self,
        selection: &Selection,
        previous: Option<&str>,
        next: Option<&str>,
    ) -> Option<usize> {
        match selection {
            Selection::Rule(rule) => Some(*rule),
            Selection::Neighbours(rules) => rules
                .iter()
                .copied()
                .find(|&i| self.rules[i].neighbours_hold(previous, next)),
        }
    }

    /// What the symbols of rule `rule` are.
    pub(crate) fn kind_of(&self, rule: usize) -> (SymbolKind, SymbolRole) {
        (self.rules[rule].kind, self.rules[rule].role)
    }

    /// Whether `name` is one of the names that are never symbols.
    pub(crate) fn ignores(&self, name: &str) -> bool {
        self.ignore_names.iter().any(|ignored| ignored == name)
    }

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
    let (mut after, mut before) = (Vec::new(), Vec::new());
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
            "after" => after = parse_texts(value)?,
            "before" => before = parse_texts(value)?,
            other => return Err((key.span(), RuleErrorKind::UnknownKey(other.to_string()))),
        }
    }
    let missing = |key| (table.span(), RuleErrorKind::MissingKey(key));
    let rule = Rule {
        scope: scope.ok_or_else(|| missing("scope"))?,
        kind: kind.ok_or_else(|| missing("kind"))?,
        role,
        within,
        after,
        before,
    };
    let base = rule.scope.build_string();
    if !rule.looks_at_neighbours() && matches!(base.split('.').next(), Some("source" | "text")) {
        return Err((table.span(), RuleErrorKind::BaseScope(base)));
    }
    Ok(rule)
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

/// The texts of `after` or `before`: at least one.
fn parse_texts(value: &Spanned<DeValue<'_>>) -> Result<Vec<String>, At> {
    let texts = strings(value)?;
    if texts.is_empty() {
        return Err((
            value.span(),
            RuleErrorKind::BadValue("a non-empty array of strings"),
        ));
    }
    texts
        .iter()
        .map(|t| string(t).map(str::to_string))
        .collect()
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

/// The shipped files as `(language id, text)`: a file is named after
/// its language, `rust` for `rules/rust.toml`.
const SHIPPED: [(&str, &str); 13] = [
    ("rust", include_str!("../rules/rust.toml")),
    ("python", include_str!("../rules/python.toml")),
    ("typescript", include_str!("../rules/typescript.toml")),
    ("javascript", include_str!("../rules/javascript.toml")),
    ("go", include_str!("../rules/go.toml")),
    ("c", include_str!("../rules/c.toml")),
    ("cpp", include_str!("../rules/cpp.toml")),
    ("java", include_str!("../rules/java.toml")),
    ("csharp", include_str!("../rules/csharp.toml")),
    ("julia", include_str!("../rules/julia.toml")),
    ("shell", include_str!("../rules/shell.toml")),
    ("toml", include_str!("../rules/toml.toml")),
    ("awk", include_str!("../rules/awk.toml")),
];

/// Every shipped rule file as `(language id, text)`.
pub fn shipped_rule_files() -> &'static [(&'static str, &'static str)] {
    &SHIPPED
}

/// The shipped rules of every language that has a file, parsed.
pub fn shipped_rules() -> Vec<(LanguageId, Rules)> {
    SHIPPED
        .iter()
        .map(|(language, text)| {
            let file = format!("rules/{language}.toml");
            let id = resolve_language(language)
                .unwrap_or_else(|| panic!("shipped rule file {file} names no language"));
            let rules = Rules::parse(&file, text)
                .unwrap_or_else(|e| panic!("shipped rule data is invalid: {e}"));
            (id, rules)
        })
        .collect()
}

/// The rule files in effect: the shipped ones, over which the files a
/// user wrote replace the file of their language, or add a language.
#[derive(Debug, Clone)]
pub struct RuleSet {
    files: Vec<RuleFile>,
}

/// One language's file in a [`RuleSet`].
#[derive(Debug, Clone)]
struct RuleFile {
    language: LanguageId,
    text: String,
    /// The user's file, as named when it was given; `None` for a
    /// shipped one.
    origin: Option<String>,
    rules: Rules,
}

impl RuleSet {
    /// The shipped files alone.
    pub fn shipped() -> Self {
        let mut files: Vec<RuleFile> = shipped_rules()
            .into_iter()
            .zip(SHIPPED)
            .map(|((language, rules), (_, text))| RuleFile {
                language,
                text: text.to_string(),
                origin: None,
                rules,
            })
            .collect();
        files.sort_by_key(|file| file.language.as_str());
        RuleSet { files }
    }

    /// Puts the user's file `text`, named `file` in errors and in
    /// [`origin`](RuleSet::origin), in place of `language`'s file, or
    /// as its first. The set is unchanged when the text does not parse.
    pub fn replace(
        &mut self,
        language: LanguageId,
        file: &str,
        text: &str,
    ) -> Result<(), RuleError> {
        let entry = RuleFile {
            language,
            text: text.to_string(),
            origin: Some(file.to_string()),
            rules: Rules::parse(file, text)?,
        };
        match self
            .files
            .binary_search_by_key(&language.as_str(), |f| f.language.as_str())
        {
            Ok(at) => self.files[at] = entry,
            Err(at) => self.files.insert(at, entry),
        }
        Ok(())
    }

    fn file(&self, language: LanguageId) -> Option<&RuleFile> {
        self.files.iter().find(|file| file.language == language)
    }

    /// Whether some file gives `language` rules.
    pub fn has(&self, language: LanguageId) -> bool {
        self.file(language).is_some()
    }

    /// The text of `language`'s file.
    pub fn text(&self, language: LanguageId) -> Option<&str> {
        self.file(language).map(|file| file.text.as_str())
    }

    /// Where `language`'s file came from: the name the user's file was
    /// given, `None` for a shipped one and for a language without.
    pub fn origin(&self, language: LanguageId) -> Option<&str> {
        self.file(language)?.origin.as_deref()
    }

    /// Every file as `(language id, text)`, by language id: what
    /// identifies these rules.
    pub fn files(&self) -> Vec<(&'static str, &str)> {
        self.files
            .iter()
            .map(|file| (file.language.as_str(), file.text.as_str()))
            .collect()
    }

    /// The parsed rules, for [`SyntectHighlighter::with_rules`](crate::SyntectHighlighter::with_rules).
    pub fn rules(&self) -> Vec<(LanguageId, Rules)> {
        self.files
            .iter()
            .map(|file| (file.language, file.rules.clone()))
            .collect()
    }
}
