//! The tree-sitter symbol source (`tree-sitter` feature): the tags of
//! a grammar's `tags.scm`, with the extent of each definition.
//!
//! The grammars are generated C, and the files they parse are
//! anyone's: the text goes to the parser as bytes of a `&str`, and of
//! what comes back only ranges inside the text, on its character
//! boundaries, are kept. Nothing here is `unsafe`.

mod registry;

use std::borrow::Cow;
use std::ops::Range;
use std::sync::OnceLock;

use pathlamp_model::{SymbolKind, SymbolRole};
use tree_sitter_tags::{TagsConfiguration, TagsContext};

use crate::source::{Found, SymbolSource};
use crate::{QueryInfo, QueryIssue, SourceName, UserQuery};
use registry::GRAMMARS;

/// Symbols from tree-sitter's tags, in the languages of the registry.
pub struct TreeSitterSource {
    /// Each grammar's compiled query, by the registry's order, compiled
    /// when the first text of its language is put to the source; `None`
    /// for a query the crate rejects.
    configs: Vec<OnceLock<Option<TagsConfiguration>>>,
    /// The user's query in effect for each grammar: its file and text.
    overrides: Vec<Option<(String, String)>>,
    id: String,
}

impl TreeSitterSource {
    /// The source over the shipped queries.
    pub fn shipped() -> Self {
        Self::with_queries(&[]).0
    }

    /// The source over the shipped queries, with the user's `queries`
    /// in place of the shipped query of their language. A query is
    /// taken only if it compiles with every grammar of its language
    /// and captures nothing outside the vocabulary; otherwise it is an
    /// issue, and the shipped query stays.
    pub fn with_queries(queries: &[UserQuery]) -> (Self, Vec<QueryIssue>) {
        let mut issues = Vec::new();
        let mut configs: Vec<OnceLock<Option<TagsConfiguration>>> =
            GRAMMARS.iter().map(|_| OnceLock::new()).collect();
        let mut overrides: Vec<Option<(String, String)>> = vec![None; GRAMMARS.len()];
        let mut taken: Vec<&UserQuery> = Vec::new();
        for query in queries {
            let issue = |reason: String| QueryIssue {
                language: query.language.clone(),
                path: query.path.clone(),
                reason,
            };
            let grammars: Vec<usize> = (0..GRAMMARS.len())
                .filter(|&i| GRAMMARS[i].language == query.language)
                .collect();
            if grammars.is_empty() {
                issues.push(issue(format!(
                    "no tree-sitter grammar for `{}`: the file is ignored",
                    query.language
                )));
                continue;
            }
            let compiled: Result<Vec<TagsConfiguration>, String> = grammars
                .iter()
                .map(|&i| {
                    let config =
                        TagsConfiguration::new(GRAMMARS[i].grammar.into(), &query.text, "")
                            .map_err(|e| format!("does not compile: {e}"))?;
                    if !config.query.capture_names().contains(&"name") {
                        return Err("captures no `@name`".to_owned());
                    }
                    match outside_the_vocabulary(&config) {
                        Some(capture) => Err(format!(
                            "captures `@{capture}`, which is not a kind pathlamp knows"
                        )),
                        None => Ok(config),
                    }
                })
                .collect();
            match compiled {
                Ok(compiled) => {
                    for (i, config) in grammars.into_iter().zip(compiled) {
                        configs[i] = OnceLock::from(Some(config));
                        overrides[i] = Some((query.path.clone(), query.text.clone()));
                    }
                    taken.retain(|earlier| earlier.language != query.language);
                    taken.push(query);
                }
                Err(reason) => issues.push(issue(format!("{reason}: the bundled query stays"))),
            }
        }
        let parts = GRAMMARS
            .iter()
            .flat_map(|grammar| {
                [grammar.crate_name, grammar.version]
                    .into_iter()
                    .chain(grammar.bytes_only.then_some("bytes only"))
                    .chain(grammar.query.iter().copied())
                    .map(str::as_bytes)
            })
            .chain(
                taken
                    .iter()
                    .flat_map(|q| [q.language.as_bytes(), q.text.as_bytes()]),
            );
        let id = format!(
            "tree-sitter/{}/{:016x}",
            env!("CARGO_PKG_VERSION"),
            crate::hash(parts)
        );
        (
            TreeSitterSource {
                configs,
                overrides,
                id,
            },
            issues,
        )
    }

    /// The query in effect for `language`: its text, where it came
    /// from and the grammar it is for.
    pub fn query(&self, language: &str) -> Option<QueryInfo> {
        let i = registry::find(language, "")?;
        let grammar = &GRAMMARS[i];
        let (origin, text) = match &self.overrides[i] {
            Some((path, text)) => (Some(path.clone()), text.clone()),
            None => (None, grammar.query.concat()),
        };
        Some(QueryInfo {
            text,
            origin,
            grammar: format!("{} {}", grammar.crate_name, grammar.version),
        })
    }

    fn config(&self, grammar: usize) -> Option<&TagsConfiguration> {
        self.configs[grammar]
            .get_or_init(|| {
                let grammar = &GRAMMARS[grammar];
                TagsConfiguration::new(grammar.grammar.into(), &grammar.query.concat(), "").ok()
            })
            .as_ref()
    }
}

impl SymbolSource for TreeSitterSource {
    /// `tree-sitter`, this crate's version, and a hash of the grammar
    /// crates' names and versions and of the queries.
    fn id(&self) -> String {
        self.id.clone()
    }

    fn symbols(&self, path: &str, language: &str, text: &str) -> Option<Vec<Found>> {
        let grammar = registry::find(language, path)?;
        let config = self.config(grammar)?;
        if GRAMMARS[grammar].bytes_only {
            tags(config, text, &within_a_byte(text))
        } else {
            tags(config, text, text)
        }
    }

    fn which(&self, language: &str) -> Option<SourceName> {
        registry::find(language, "").map(|_| SourceName::TreeSitter)
    }
}

/// The first capture of `config` that is neither a kind of the
/// vocabulary nor one of the query's own (`name`, `doc`, `ignore`...).
fn outside_the_vocabulary(config: &TagsConfiguration) -> Option<String> {
    config.query.capture_names().iter().find_map(|capture| {
        let (role, name) = capture
            .strip_prefix("definition.")
            .map(|name| (SymbolRole::Definition, name))
            .or_else(|| {
                capture
                    .strip_prefix("reference.")
                    .map(|name| (SymbolRole::Reference, name))
            })?;
        kind(name, role).is_none().then(|| (*capture).to_owned())
    })
}

/// The symbols of `text` by `config`, in source order; `None` where
/// the parser cannot be given the grammar. The parser reads `parsed`,
/// which is `text` or a text with the same byte offsets.
fn tags(config: &TagsConfiguration, text: &str, parsed: &str) -> Option<Vec<Found>> {
    let mut context = TagsContext::new();
    let (tags, _) = context
        .generate_tags(config, parsed.as_bytes(), None)
        .ok()?;
    let mut found: Vec<Found> = tags
        .filter_map(Result::ok)
        .filter_map(|tag| {
            let range = tag.name_range;
            let inside = |r: &Range<usize>| {
                r.start <= r.end
                    && r.end <= text.len()
                    && text.is_char_boundary(r.start)
                    && text.is_char_boundary(r.end)
            };
            // First: an `@ignore`d name can come out of the crate as a
            // tag with no range and no syntax type.
            if range.is_empty() || !inside(&range) || !inside(&tag.range) {
                return None;
            }
            let role = if tag.is_definition {
                SymbolRole::Definition
            } else {
                SymbolRole::Reference
            };
            let syntax_type = config.syntax_type_name(tag.syntax_type_id);
            let kind = kind(syntax_type, role)?;
            // A query may tag a part beside the name (a call's
            // arguments): the extent covers both.
            let extent = tag.range.start.min(range.start)..tag.range.end.max(range.end);
            let (name, range) = if syntax_type == LABELLED {
                let range = extent.start..range.end;
                (label(&text[range.clone()]), range)
            } else {
                (text[range.clone()].to_owned(), range)
            };
            Some(Found {
                name,
                kind,
                role,
                range,
                extent: Some(extent),
            })
        })
        .collect();
    found.sort_by_key(|found| found.range.start);
    methods(&mut found);
    Some(found)
}

/// `text` with each code point above U+00FF as as many DEL bytes as
/// it has, for a grammar whose scanner reads code points with C's
/// `<ctype.h>`: `isdigit` and the others are defined for a byte, and
/// glibc's look a code point up past the end of a table. DEL is read
/// by such a grammar as it reads a code point above U+00FF: a word
/// character to its lexer (all from `~` on are), and to `iswalpha`,
/// `iswspace` and the others in the C locale none of their classes.
/// The ranges stay the text's, and one inside a code point is no
/// symbol.
fn within_a_byte(text: &str) -> Cow<'_, str> {
    if text.chars().all(|c| u32::from(c) <= 0xFF) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if u32::from(c) <= 0xFF {
            out.push(c);
        } else {
            out.extend(std::iter::repeat_n('\x7f', c.len_utf8()));
        }
    }
    Cow::Owned(out)
}

/// The capture of a definition named by its text from its start to
/// the end of its name, a Rust `impl` block's: `impl Display for
/// Point`, not `Point` (P80).
const LABELLED: &str = "impl";

/// The kind of a tag captured as `@definition.<name>` or
/// `@reference.<name>`; `None` for a name outside the vocabulary. A
/// reference may also be a `call` (of a function) or an
/// `implementation` (of an interface), and a definition an `impl`, a
/// class by its label.
fn kind(name: &str, role: SymbolRole) -> Option<SymbolKind> {
    match (name, role) {
        ("call", SymbolRole::Reference) => Some(SymbolKind::Function),
        ("implementation", SymbolRole::Reference) => Some(SymbolKind::Interface),
        (LABELLED, SymbolRole::Definition) => Some(SymbolKind::Class),
        _ => SymbolKind::from_name(name),
    }
}

/// A label as written, without its comments and with each run of
/// white space one space: a header written over several lines, or with
/// a remark in it, is one line of code in an outline.
fn label(written: &str) -> String {
    uncommented(written)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` with each `//` comment up to its line's end and each `/* */`
/// comment, nested ones included, as one space. A Rust `impl` header
/// holds no string or character literal that could hold `//` or `/*`.
fn uncommented(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('/') {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        if after.starts_with("//") {
            out.push(' ');
            rest = after.find('\n').map_or("", |end| &after[end..]);
        } else if after.starts_with("/*") {
            out.push(' ');
            let mut depth = 0_usize;
            let mut i = 0;
            rest = "";
            while i < after.len() {
                if after[i..].starts_with("/*") {
                    depth += 1;
                    i += 2;
                } else if after[i..].starts_with("*/") {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        rest = &after[i..];
                        break;
                    }
                } else {
                    i += after[i..].chars().next().map_or(1, char::len_utf8);
                }
            }
        } else {
            out.push('/');
            rest = &after[1..];
        }
    }
    out.push_str(rest);
    out
}

/// A function defined directly in a class or an interface is a method,
/// where the query does not tell them apart (Python's, C++'s).
fn methods(found: &mut [Found]) {
    let kinds: Vec<(Range<usize>, SymbolKind)> = found
        .iter()
        .filter(|f| f.role == SymbolRole::Definition)
        .filter_map(|f| Some((f.extent.clone()?, f.kind)))
        .collect();
    for symbol in found.iter_mut() {
        if symbol.role != SymbolRole::Definition || symbol.kind != SymbolKind::Function {
            continue;
        }
        let Some(extent) = &symbol.extent else {
            continue;
        };
        let around = kinds
            .iter()
            .filter(|(outer, _)| {
                outer.start <= extent.start && extent.end <= outer.end && outer != extent
            })
            .min_by_key(|(outer, _)| outer.end - outer.start);
        if let Some((_, SymbolKind::Class | SymbolKind::Interface)) = around {
            symbol.kind = SymbolKind::Method;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tree-sitter-tags 0.27.1 hands out the last `@ignore`d name it
    /// queued as a tag with no range and syntax type 0, which a query
    /// with no other capture does not have.
    #[test]
    fn an_ignored_name_is_no_symbol() {
        let config = TagsConfiguration::new(
            tree_sitter_rust::LANGUAGE.into(),
            "(identifier) @ignore\n",
            "",
        )
        .unwrap();
        let text = "fn skipped() {}\n";
        assert_eq!(tags(&config, text, text), Some(Vec::new()));
    }

    fn found(kind: SymbolKind, role: SymbolRole, extent: Range<usize>) -> Found {
        Found {
            name: "x".to_owned(),
            kind,
            role,
            range: extent.clone(),
            extent: Some(extent),
        }
    }

    fn kinds(found: &[Found]) -> Vec<SymbolKind> {
        found.iter().map(|f| f.kind).collect()
    }

    use SymbolKind::{Class, Function, Method};
    use SymbolRole::{Definition, Reference};

    /// Only a function definition turns into a method.
    #[test]
    fn a_class_in_a_class_and_a_reference_in_a_class_stay_what_they_are() {
        let mut all = [
            found(Class, Definition, 0..100),
            found(Class, Definition, 10..50),
            found(Function, Reference, 60..70),
            found(Function, Definition, 80..90),
        ];
        methods(&mut all);
        assert_eq!(kinds(&all), [Class, Class, Function, Method]);
    }

    /// A function in a function in a class is a function: the class
    /// to look at is the innermost, the smallest around it.
    #[test]
    fn the_innermost_enclosing_definition_decides() {
        let mut all = [
            // By the sum of its ends the class is the smaller...
            found(Class, Definition, 10..100),
            found(Function, Definition, 60..90),
            found(Function, Definition, 70..80),
            // ...by the quotient of its ends the two are alike.
            found(Class, Definition, 200..210),
            found(Function, Definition, 201..206),
            found(Function, Definition, 202..204),
        ];
        methods(&mut all);
        assert_eq!(
            kinds(&all),
            [Class, Method, Function, Class, Method, Function]
        );
    }
}
