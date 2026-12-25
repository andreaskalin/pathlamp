//! `text.*`: pure queries on the text of a file, or of standard input.

use pathlamp_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_search::{Case, Mode, PatternError, Query};
use pathlamp_text::Range;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc;
use super::open::Open;

/// How the pattern is read.
#[derive(Deserialize, JsonSchema, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub(super) enum ModeParam {
    /// Literal text.
    #[default]
    Plain,
    /// A regular expression.
    Regex,
}

/// How letter case is treated.
#[derive(Deserialize, JsonSchema, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub(super) enum CaseParam {
    /// Insensitive unless the pattern has an upper-case letter.
    #[default]
    Smart,
    Sensitive,
    Insensitive,
}

#[derive(Deserialize, JsonSchema)]
struct SearchParams {
    /// The file to search; `-` is standard input, as `doc.text` reads it.
    path: String,
    /// What to look for; an empty pattern matches nothing.
    pattern: String,
    /// `plain` (the default) or `regex`.
    #[serde(default)]
    mode: ModeParam,
    /// `smart` (the default), `sensitive` or `insensitive`.
    #[serde(default)]
    case: CaseParam,
    /// Match only on word boundaries.
    #[serde(default)]
    word: bool,
}

#[derive(Serialize, JsonSchema)]
struct SearchResult {
    /// Every match, in order; `end` is exclusive. For a match of no
    /// character, on an empty line, `start` and `end` are the same.
    ranges: Vec<Range>,
}

#[derive(Deserialize, JsonSchema)]
struct FuzzyParams {
    /// The characters to find, in order; smart case. An empty pattern
    /// matches every candidate.
    pattern: String,
    /// The strings to rank.
    candidates: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct FuzzyResult {
    /// The candidates that match, best first, ties in input order.
    matches: Vec<FuzzyHit>,
}

#[derive(Serialize, JsonSchema)]
struct FuzzyHit {
    /// Position of the candidate in `candidates`.
    index: usize,
    score: i64,
    /// Indices of the matched characters (not bytes), strictly increasing.
    positions: Vec<usize>,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "text.fuzzy",
            Layer::Primitive,
            Stability::Unstable,
            "Ranks `candidates` by how well they fuzzy-match `pattern`: \
             every character of the pattern must occur in the candidate, \
             in order. `matches` lists `index`, `score` and the matched \
             character `positions`, best first, ties in input order. \
             Smart case: insensitive unless the pattern has an upper-case \
             letter. An empty pattern gives every candidate with score 0.",
        ),
        |p: FuzzyParams| {
            let matches = pathlamp_search::fuzzy::fuzzy_match(
                &p.pattern,
                p.candidates.iter().map(String::as_str),
            )
            .into_iter()
            .map(|m| FuzzyHit {
                index: m.index,
                score: m.score,
                positions: m.positions,
            })
            .collect();
            Ok::<FuzzyResult, Error>(FuzzyResult { matches })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "text.search",
            Layer::Primitive,
            Stability::Unstable,
            "Finds the matches of `pattern` in the file at `path`, as \
             `ranges` over its decoded text. `mode=plain` reads the \
             pattern literally; `mode=regex` compiles it, and a pattern \
             that does not compile is error -32602 `search.invalid_pattern` \
             with the byte `offset` of the fault. The syntax is that of the \
             Rust `regex` crate, but these are text: a `*`, `+` \
             or `?` with nothing before it to repeat, a `{` that begins no \
             repetition (`{2}`, `{2,}` or `{2,5}` after something to repeat), \
             `{0}` and `{1}` after a character typed as itself, and an \
             empty `()`. A match stays within its line, which ends \
             at LF, CRLF or a lone CR, unless the pattern names a line end: \
             `\\n` or `\\r`, also in a class, `(?s)` with a dot, or a class of every \
             character, `[\\s\\S]`. A pattern that can match no \
             character, such as `^$` or `x*`, finds each empty line, at \
             its start; on a line with text such a match does not count. \
             `case=smart` is insensitive unless the pattern has an \
             upper-case letter. `word=true` requires word boundaries around \
             the match, so that no empty line is found.",
        ),
        |open: &mut Open, p: SearchParams| {
            let text = doc::read(open, &p.path)?;
            let query = query(p.pattern, p.mode, p.case, p.word);
            let ranges = pathlamp_search::find(&text, &query).map_err(invalid_pattern)?;
            Ok::<SearchResult, Error>(SearchResult { ranges })
        },
    )
}

/// The matcher's query from the parameters every search command shares.
pub(super) fn query(pattern: String, mode: ModeParam, case: CaseParam, word: bool) -> Query {
    Query {
        pattern,
        mode: mode.into(),
        case: case.into(),
        word,
    }
}

impl From<ModeParam> for Mode {
    fn from(mode: ModeParam) -> Mode {
        match mode {
            ModeParam::Plain => Mode::Plain,
            ModeParam::Regex => Mode::Regex,
        }
    }
}

impl From<CaseParam> for Case {
    fn from(case: CaseParam) -> Case {
        match case {
            CaseParam::Smart => Case::Smart,
            CaseParam::Sensitive => Case::Sensitive,
            CaseParam::Insensitive => Case::Insensitive,
        }
    }
}

/// -32602 `search.invalid_pattern`, with the byte `offset` of the fault.
pub(super) fn invalid_pattern(e: PatternError) -> Error {
    Error::invalid_params("search.invalid_pattern", e.to_string())
        .with_data("offset", e.offset.into())
}
