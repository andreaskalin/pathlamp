//! Where symbols come from: the [`SymbolSource`] interface and the
//! scope tier behind it.

use std::ops::Range;
use std::sync::OnceLock;

use pathlamp_highlight::{Highlighter, LanguageId, RuleSet, SyntectHighlighter, resolve_language};
use pathlamp_model::{Location, Symbol, SymbolKind, SymbolRole};
use pathlamp_text::TextStore;

use crate::SourceName;

pub use pathlamp_highlight::SymbolSpan;

/// A symbol as a source finds it in a text: what it is, the byte range
/// of its name, and the byte range of the whole definition (or use)
/// when the source knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub kind: SymbolKind,
    pub role: SymbolRole,
    /// Byte range of the name in the text.
    pub range: Range<usize>,
    /// Byte range of the whole definition or use; `None` at the scope
    /// tier, which knows names only.
    pub extent: Option<Range<usize>>,
}

impl From<SymbolSpan> for Found {
    /// A scope symbol: no extent.
    fn from(span: SymbolSpan) -> Self {
        Found {
            name: span.name,
            kind: span.kind,
            role: span.role,
            range: span.range,
            extent: None,
        }
    }
}

/// Something that finds the symbols of a text in the languages it
/// covers. The scope tier is one; a tree-sitter source is another.
pub trait SymbolSource: Send + Sync {
    /// What a cache of this source's symbols is valid for: the source,
    /// its version and its rules. Another id means other symbols.
    fn id(&self) -> String;

    /// The definitions and references of `text`, the text of the file
    /// at `path`, in source order, each with the byte range of its name
    /// and, where the source knows it, of its extent; `None` for a
    /// `language` (as `pathlamp_source::detect_language` names it) the
    /// source does not cover. `path` is for a source that tells
    /// dialects of one language apart by extension (TSX beside
    /// TypeScript); the scope tier ignores it.
    fn symbols(&self, path: &str, language: &str, text: &str) -> Option<Vec<Found>>;

    /// The name of the source that reads a text in `language`, as
    /// [`symbols`](Self::symbols) would; `None` for a language it does
    /// not cover. What an index records for each file.
    fn which(&self, language: &str) -> Option<SourceName>;
}

/// The scope tier: symbols from the highlighter's scopes, by the rule
/// file of the language.
pub struct ScopeSource {
    /// Loaded when the first text is put to the source: the id of a
    /// source that reads nothing costs no syntax set.
    highlighter: OnceLock<SyntectHighlighter>,
    rules: RuleSet,
    /// The languages that have a rule file.
    covered: Vec<LanguageId>,
    id: String,
}

impl ScopeSource {
    /// The source over the shipped rule files.
    pub fn shipped() -> Self {
        Self::with_rules(RuleSet::shipped())
    }

    /// The source over `rules`: the shipped files, or the user's over
    /// them.
    pub fn with_rules(rules: RuleSet) -> Self {
        let files = rules.files();
        let texts = files
            .iter()
            .flat_map(|(language, text)| [language.as_bytes(), text.as_bytes()]);
        ScopeSource {
            highlighter: OnceLock::new(),
            covered: files
                .iter()
                .filter_map(|(language, _)| resolve_language(language))
                .collect(),
            id: format!(
                "scopes/{}/{:016x}",
                env!("CARGO_PKG_VERSION"),
                crate::hash(texts)
            ),
            rules,
        }
    }
}

impl SymbolSource for ScopeSource {
    /// `scopes`, this crate's version, and a hash of the rule files.
    fn id(&self) -> String {
        self.id.clone()
    }

    fn which(&self, language: &str) -> Option<SourceName> {
        resolve_language(language)
            .filter(|id| self.covered.contains(id))
            .map(|_| SourceName::Scopes)
    }

    /// Each line goes to the highlighter without its line ending, as
    /// the viewer gives it the lines of an open document.
    fn symbols(&self, _path: &str, language: &str, text: &str) -> Option<Vec<Found>> {
        let language = resolve_language(language).filter(|id| self.covered.contains(id))?;
        let highlighter = self
            .highlighter
            .get_or_init(|| SyntectHighlighter::new().with_rules(self.rules.rules()));
        let mut symbols = Vec::new();
        let mut state = None;
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            let code = line.strip_suffix('\n').unwrap_or(line);
            let code = code.strip_suffix('\r').unwrap_or(code);
            let highlighted = highlighter.highlight(language, code, state.as_ref());
            symbols.extend(highlighted.symbols.into_iter().map(|mut symbol| {
                symbol.range = symbol.range.start + start..symbol.range.end + start;
                Found::from(symbol)
            }));
            state = Some(highlighted.state);
            start += line.len();
        }
        Some(symbols)
    }
}

/// The symbols a source found in `text`, the text of the file at
/// `path`: each at the start of its name, with its extent where the
/// source knows one, and at the level its extent gives it: one more
/// than the number of definitions whose extents strictly contain it
/// (an equal extent does not), and 1 with no extent.
///
/// The extents of one parse nest or are apart, as a syntax tree's
/// nodes do; the levels are counted for that shape.
pub fn located(path: &str, text: &TextStore, found: Vec<Found>) -> Vec<Symbol> {
    let levels = levels(&found);
    found
        .into_iter()
        .zip(levels)
        .filter_map(|(found, level)| {
            let pos = text.offset_to_pos(found.range.start).ok()?;
            let extent = match found.extent {
                Some(extent) => Some(pathlamp_text::Range {
                    start: text.offset_to_pos(extent.start).ok()?,
                    end: text.offset_to_pos(extent.end).ok()?,
                }),
                None => None,
            };
            Some(Symbol {
                name: found.name,
                kind: found.kind,
                role: found.role,
                location: Location::new(path, pos),
                extent,
                level,
                stale: None,
            })
        })
        .collect()
}

/// The level of each of `found`, in its order: a sweep in order of
/// extent (start first, the longer of two at one start first) with a
/// stack of the definitions that contain the current one.
fn levels(found: &[Found]) -> Vec<u8> {
    let mut order: Vec<(usize, &Range<usize>)> = found
        .iter()
        .enumerate()
        .filter_map(|(i, found)| found.extent.as_ref().map(|extent| (i, extent)))
        .collect();
    order.sort_by_key(|(_, extent)| (extent.start, std::cmp::Reverse(extent.end)));
    let mut levels = vec![1_u8; found.len()];
    let mut around: Vec<&Range<usize>> = Vec::new();
    for (i, extent) in order {
        while around.last().is_some_and(|outer| outer.end < extent.end) {
            around.pop();
        }
        let equal = around
            .iter()
            .rev()
            .take_while(|outer| **outer == extent)
            .count();
        let depth = around.len() - equal;
        levels[i] = u8::try_from(depth + 1).unwrap_or(u8::MAX);
        if found[i].role == SymbolRole::Definition {
            around.push(extent);
        }
    }
    levels
}
