//! `search.*`: the incremental search in the current document. The
//! matching and the session's own state are `pathlamp_search`'s; the
//! location to return to is navigation's, so it is captured here and
//! held next to the session in the [`Open`] state.

use std::path::Path;
use std::sync::Arc;

use pathlamp_command::{CommandSpec, Error, Layer, NoParams, RegisterError, Registry, Stability};
use pathlamp_fs::{LinePos, target_of};
use pathlamp_model::{
    Block, Document, DocumentKind, INITIAL_REVISION, Link, LinkKind, Location, Span, SpanKind,
};
use pathlamp_search::{
    Direction, MatchedLine, Matcher, PatternError, Query, Reached, Session, overlapping,
};
use pathlamp_text::{Pos, PosSpec, Range, RangeSpec, TextError, TextStore, sanitise_line};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc;
use super::open::{LiveSearch, Open, Patience, with_patience};
use super::text::{CaseParam, ModeParam, invalid_pattern, query};
use crate::searcher::{Question, What};

/// Which match `search.start` makes current.
#[derive(Deserialize, JsonSchema, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
enum DirectionParam {
    /// The nearest match at or after the cursor.
    #[default]
    Forward,
    /// The nearest match before the cursor.
    Backward,
}

#[derive(Deserialize, JsonSchema)]
struct StartParams {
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
    /// `forward` (the default) or `backward`.
    #[serde(default)]
    direction: DirectionParam,
}

#[derive(Deserialize, JsonSchema)]
struct FilterParams {
    /// The file to filter; the current document when omitted.
    path: Option<String>,
    /// What to look for; an empty pattern matches nothing.
    pattern: String,
    /// `plain` or `regex`; else the search in progress on the file's,
    /// else `plain`.
    mode: Option<ModeParam>,
    /// `smart`, `sensitive` or `insensitive`; else as `mode`, `smart`.
    case: Option<CaseParam>,
    /// Match only on word boundaries; else as `mode`, false.
    word: Option<bool>,
}

/// What `search.filter_lines` returns.
#[derive(Serialize, JsonSchema)]
struct Filtered {
    /// The `results` document: one `line` block per matching line, each
    /// with a link to that line of the source; of a `results` document,
    /// with the link the line has there, when it has one.
    document: Arc<Document>,
}

#[derive(Deserialize, JsonSchema)]
struct UpdateParams {
    /// The pattern as typed so far.
    pattern: String,
}

#[derive(Deserialize, JsonSchema)]
struct StepParams {
    /// How many matches to move; 1 by default.
    #[serde(default = "one")]
    count: usize,
}

fn one() -> usize {
    1
}

#[derive(Deserialize, JsonSchema)]
struct MatchesParams {
    /// Only the matches intersecting this source range; all by default.
    range: Option<RangeSpec>,
    /// Only the matches intersecting one of these source ranges, which are
    /// in order and share no text. Needs `index=false`, and not with `range`.
    ranges: Option<Vec<RangeSpec>>,
    /// `true` (the default): each match has its `index`. `false`: only the
    /// matches in `range` or `ranges` are looked for, and they have no
    /// `index`.
    #[serde(default = "with_index")]
    index: bool,
}

fn with_index() -> bool {
    true
}

/// A match of the search.
#[derive(Serialize, JsonSchema)]
struct Match {
    range: Range,
    /// Zero-based index among all the matches of the document; absent with
    /// `index=false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    index: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct Cleared {}

#[derive(Serialize, JsonSchema)]
struct Matches {
    matches: Vec<Match>,
}

/// Where `search.next` or `search.prev` landed.
#[derive(Serialize, JsonSchema)]
struct Stepped {
    #[serde(flatten)]
    location: Location,
    /// Finding the match went past the end of the document (backward:
    /// the start) and on from the other end.
    wrapped: bool,
}

/// Where the search is after `search.start` or `search.update`.
#[derive(Serialize, JsonSchema)]
struct Found {
    /// The current match, `null` when there is none; `end` is exclusive.
    #[serde(rename = "match")]
    current: Option<Range>,
    /// The current location: the start of the match, or where the
    /// search started when there is no match.
    location: Location,
    /// Finding the match went past the end of the document (backward:
    /// the start) and on from the other end.
    wrapped: bool,
    /// The pattern compiled. False only from `search.update`, whose
    /// invalid pattern leaves the last valid one's matches in effect.
    pattern_valid: bool,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "search.start",
            Layer::Session,
            Stability::Unstable,
            "Starts an incremental search for `pattern` in the current \
             document, with `mode`, `case` and `word` as `text.search` \
             takes them, and captures the current location and view to \
             return to. A search already in progress is aborted first, as \
             `search.abort` does. The first match from the cursor is the \
             nearest at or after it (`direction=forward`) or before it \
             (`direction=backward`); the cursor moves to its start, with no \
             history entry. Returns `match` (`null` when there is none), \
             `location`, `wrapped` when finding it went round the end of \
             the document, and `pattern_valid`. A pattern that does not \
             compile is error -32602 `search.invalid_pattern` with the \
             byte `offset` of the fault; no document open, error 1001.",
        ),
        start,
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.update",
            Layer::Session,
            Stability::Unstable,
            "Searches again with `pattern` and the options of \
             `search.start`, from where the search started, and moves the \
             cursor to the first match, or back to the start when there is \
             none; no history entry. A pattern that does not compile is \
             not an error: the last valid pattern's matches stay in effect \
             and `pattern_valid` is false. Returns what `search.start` \
             does. No search in progress: error 1002.",
        ),
        |open: &mut Open, p: UpdateParams| update(open, &p.pattern),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.accept",
            Layer::Session,
            Stability::Unstable,
            "Ends the search at the current match: a jump from where the \
             search started, recorded in the history as `nav.goto` \
             records one, so `nav.back` returns there. No search in \
             progress, or no current match: error 1002, and the search \
             goes on. A file closed and opened again is searched again, \
             as by `doc.reload`, so the match is one of its text now. \
             Returns the location.",
        ),
        |open: &mut Open, _: NoParams| accept(open),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.next",
            Layer::Session,
            Stability::Unstable,
            "Moves the cursor `count` (default 1) matches on from where it \
             is now, in the direction of the last accepted search of the \
             document (backward after `search.start direction=backward` or \
             a `?` prompt), to the start of the match, with no history \
             entry; the direction stays as it is. Uses the pattern and \
             options of the search in progress, which it goes forward in, \
             else of the last accepted one. Going past the end of the \
             document (backward: the start) goes on from the other end, \
             and `wrapped` says so. Makes \
             the matches of that pattern the highlighted ones, as \
             `search.matches` returns them, also after `search.clear`. Returns the location and `wrapped`. No \
             pattern set yet, or no match for \
             it: error 1002; no document open, error 1001.",
        ),
        |open: &mut Open, p: StepParams| step_match(open, open.last_direction(), p.count),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.prev",
            Layer::Session,
            Stability::Unstable,
            "As `search.next`, but against the direction of the last \
             accepted search: backward after a forward one, forward after \
             a backward one, and backward while a search is in progress. \
             The direction stays as it is. Likewise makes the pattern's \
             matches the highlighted ones.",
        ),
        |open: &mut Open, p: StepParams| {
            step_match(open, open.last_direction().reversed(), p.count)
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.matches",
            Layer::Session,
            Stability::Unstable,
            "Returns the matches of the search most recently started or \
             updated, as `matches`: each a `range` and its `index` in the \
             ordered list of all matches, so a client can label \"match 3 \
             of 12\". With `range` only those intersecting it, and those \
             of no character, on an empty line, whose line end starts in it \
             or whose place it is; omitted, all. The `index` counts every match before, so the whole \
             document is searched, also with `range`. With `index=false` \
             only the matches in `range` are looked for, and they have \
             no `index`: for a client that shows a part of a large \
             document. Such a client may give several `ranges` instead of \
             `range`, in order and without text in common; a match in two of \
             them is given once. The matches stay after `search.accept`; with no search, or after \
             `search.clear` until the next `search.next` or `search.prev`, \
             `matches` is empty, not an error; after `search.abort` it is \
             what it was before `search.start`. A search belongs to the document it ran in: in another \
             document `matches` is empty, and `search.next` has no pattern, \
             until `nav.back` returns. A `range` that does not resolve in the current \
             document is error -32602 `doc.invalid_range`, and so are `ranges` \
             of which one does not, that are out of order or overlap, or that \
             come with `range` or without `index=false`.",
        ),
        matches,
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.clear",
            Layer::Session,
            Stability::Unstable,
            "Empties the matches `search.matches` returns, which turns \
             highlighting off until the next `search.start`, `search.update`, \
             `search.next` or `search.prev`; the cursor, the view, and a search in \
             progress are left as they are, and `search.next` and \
             `search.prev` still use the last pattern. The viewer also \
             ends the choice of a link (`view.goto target=link`). Unlike \
             `search.abort`, which also restores where the search \
             started. Nothing to clear is not an error.",
        ),
        |open: &mut Open, _: NoParams| {
            open.clear_search();
            Ok(Cleared {})
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.filter_lines",
            Layer::Session,
            Stability::Unstable,
            "Shows only the lines of the file at `path` (default: the \
             current document) that match `pattern`, as a derived view: \
             a document of kind `results` with one `line` block per \
             matching line, in source order, over text of those lines. \
             Each block has a link span to that line of the file, \
             which `nav.follow` opens. Of a `results` document (a \
             search's hits, `git.status`, a list made by this command) \
             each line keeps the link it had, and a line without one has \
             none. `mode`, `case` and `word` \
             are as `text.search` takes them; omitted, they are those of \
             a search in progress on the file (`mode=regex` for that of \
             an open search prompt), else the defaults. The \
             results document becomes the current document, a jump \
             pushed onto the history, and a new call replaces it. The \
             file is never written. `-` is standard input, read as \
             `doc.text` reads it. A pattern that can match no character, \
             such as `^$` with `mode=regex`, gives the empty lines too, \
             each as an empty line with its link. No line matching is an empty \
             document, not an error. A pattern that does not compile is \
             error -32602 `search.invalid_pattern`; no `path` and no \
             document open, error 1001. Returns the `document`.",
        ),
        |open: &mut Open, p: FilterParams| filter_lines(open, p),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "search.abort",
            Layer::Session,
            Stability::Unstable,
            "Ends the search and restores the location and view captured \
             at `search.start`, exactly, with no history entry; in a \
             directory listed otherwise since, on the entry the search \
             started at; in a file closed and opened again since, or a \
             directory that no longer lists the entry, the nearest place \
             it has. The search given up leaves no trace: `search.next`, \
             `search.prev` and `search.matches` answer as before \
             `search.start`, with the last accepted search of that \
             document. No search in progress: error 1002. Returns the \
             location.",
        ),
        |open: &mut Open, _: NoParams| {
            let live = open.end_search().ok_or_else(no_session)?;
            restore(open, live);
            open.location()
                .cloned()
                .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))
        },
    )
}

fn start(open: &mut Open, p: StartParams) -> Result<Found, Error> {
    let direction = match p.direction {
        DirectionParam::Forward => Direction::Forward,
        DirectionParam::Backward => Direction::Backward,
    };
    let query = query(p.pattern, p.mode, p.case, p.word);
    let begins_at = open.current().zip(open.location_without_search());
    let question = begins_at.map(|(document, location)| Question {
        text: document.text.clone(),
        what: What::Newest {
            queries: vec![query.clone()],
            origin: location.pos.offset,
            direction,
        },
    });
    let found = question.map(|question| open.newest(question)).transpose()?;
    let mut previous = open.end_search();
    let begun_on = previous.as_mut().and_then(|live| live.entry.take());
    let number = previous.and_then(|previous| restore(open, previous));
    let (Some(found), Some(location), Some(kept)) = (found, open.location(), open.leaving()) else {
        return Err(Error::not_found("nav.no_document", "no document is open"));
    };
    if let Some(fault) = found.fault {
        return Err(invalid_pattern(fault));
    }
    let start = location.clone();
    let live = LiveSearch {
        number: number.unwrap_or_else(|| open.next_search()),
        session: Session::new(query, direction, found.current),
        start,
        kept,
        entry: begun_on
            .filter(|_| number.is_some())
            .or_else(|| open.entry_here()),
        cleared: false,
        typed: Vec::new(),
        typed_at: 0,
        fault: None,
        stale: false,
    };
    let location = live.location();
    open.begin_search(live);
    open.move_to_search(location);
    is_at(open)
}

fn update(open: &mut Open, pattern: &str) -> Result<Found, Error> {
    check_searched_is_open(open)?;
    let question = open.update_question(pattern).ok_or_else(no_session)?;
    let found = open.newest(question)?;
    open.type_pattern(pattern);
    open.settle(found);
    is_at(open)
}

/// Error 1002 without a search in progress. One whose document is closed
/// ends.
fn check_searched_is_open(open: &mut Open) -> Result<(), Error> {
    let live = open.live_search().ok_or_else(no_session)?;
    if open.get(&live.start.path).is_some() {
        return Ok(());
    }
    open.end_search();
    Err(Error::not_found(
        "search.document_closed",
        "the document searched is no longer open",
    ))
}

/// `search.update` for a pattern being typed in the client, which needs no
/// answer: the search goes on, and is at the match when that is known. For a
/// command handler of the client. Not part of the command API.
#[doc(hidden)]
pub fn type_search(registry: &mut Registry, pattern: &str) -> Result<(), Error> {
    let open = open_of(registry)?;
    check_searched_is_open(open)?;
    open.type_pattern(pattern);
    open.search_on();
    Ok(())
}

/// What is wrong with the last pattern given to [`type_search`], as
/// `search.start` says it; `None` when it is valid. An error when the
/// command is put back ([`is_put_back`](super::is_put_back)). For a command
/// handler of the client. Not part of the command API.
#[doc(hidden)]
pub fn typed_fault(registry: &mut Registry) -> Result<Option<Error>, Error> {
    let open = open_of(registry)?;
    open.settled()?;
    let fault = open.live_search().and_then(|live| live.fault.clone());
    Ok(fault.map(invalid_pattern))
}

/// What `search.filter_lines` with `params` shows of the document `path`:
/// found, and nothing is changed yet. `None` when it is not open; the
/// pattern compiles then too. For a command handler of the client that has
/// something to do before the list is shown ([`show_lines`], or
/// [`filter_now`] once the document is open). Not part of the command API.
///
/// # Errors
///
/// That of the command for its pattern, `params` that are not its own, and
/// when the command is put back ([`is_put_back`](super::is_put_back)).
#[doc(hidden)]
pub fn find_lines(
    registry: &mut Registry,
    path: &str,
    params: &serde_json::Value,
) -> Result<Option<FoundLines>, Error> {
    let p = FilterParams::deserialize(params)
        .map_err(|e| Error::invalid_params("search.filter_params", e.to_string()))?;
    let open = open_of(registry)?;
    if let Some(document) = open.get(path).cloned() {
        return lines_in(open, &document, p).map(Some);
    }
    Matcher::new(&filter_query(p, Query::default())).map_err(invalid_pattern)?;
    Ok(None)
}

/// Shows `found` as `search.filter_lines` does. For a command handler of the
/// client. Not part of the command API.
#[doc(hidden)]
pub fn show_lines(registry: &mut Registry, found: &FoundLines) -> Result<(), Error> {
    show_found(open_of(registry)?, found);
    Ok(())
}

/// Runs `search.filter_lines` with `params` and waits for its answer, also
/// when a key runs it: for one that has changed something already. For a
/// command handler of the client. Not part of the command API.
#[doc(hidden)]
pub fn filter_now(
    registry: &mut Registry,
    params: serde_json::Value,
) -> Result<serde_json::Value, Error> {
    with_patience(registry, Patience::Command, |registry| {
        registry.dispatch("search.filter_lines", params)
    })
}

/// What `p` looks for, with the options of `live` for those it leaves out.
fn filter_query(p: FilterParams, live: Query) -> Query {
    Query {
        pattern: p.pattern,
        mode: p.mode.map_or(live.mode, Into::into),
        case: p.case.map_or(live.case, Into::into),
        word: p.word.unwrap_or(live.word),
    }
}

fn open_of(registry: &mut Registry) -> Result<&mut Open, Error> {
    registry
        .state_mut::<Open>()
        .ok_or_else(|| Error::internal("search.no_state", "the search state is missing"))
}

fn accept(open: &mut Open) -> Result<Location, Error> {
    open.settled()?;
    let live = open.end_search().ok_or_else(no_session)?;
    let found = live.session.current();
    let Some(found) = found.filter(|_| open.get(&live.start.path).is_some()) else {
        open.set_search(live);
        return Err(Error::nothing_to_do(
            "search.no_match",
            "the search has no current match",
        ));
    };
    let destination = Location::new(live.start.path.clone(), found.start);
    let (start, kept) = open.accepted(live);
    open.show_kept(kept, start);
    let location = open.jump_to_accepted(destination).clone();
    open.led_to_match(found.end.offset);
    Ok(location)
}

fn step_match(open: &mut Open, direction: Direction, count: usize) -> Result<Stepped, Error> {
    open.settled()?;
    let place = open.current().zip(open.location());
    let question = step_question(place, open.last_query(), None, direction, count)?;
    let (found, wrapped) = reached(open.step_to(question)?)?;
    let path = open.current().expect("it has the match").path.clone();
    let location = Location::new(path, found.start);
    open.move_cursor(location.clone());
    open.led_to_match(found.end.offset);
    open.highlight(true);
    Ok(Stepped { location, wrapped })
}

/// What finds the match of `query` in the document of `place` that is
/// `count` steps in `direction` from the byte offset `from`, the place's
/// when `None`.
fn step_question(
    place: Option<(&Arc<Document>, &Location)>,
    query: Option<&Query>,
    from: Option<usize>,
    direction: Direction,
    count: usize,
) -> Result<Question, Error> {
    let (document, location) =
        place.ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?;
    let query = query.ok_or_else(|| {
        Error::nothing_to_do("search.no_pattern", "no pattern has been searched for")
    })?;
    Ok(Question {
        text: document.text.clone(),
        what: What::Step {
            query: query.clone(),
            origin: from.unwrap_or(location.pos.offset),
            direction,
            count,
        },
    })
}

/// The match reached, and whether it was reached by wrapping around.
fn reached(answer: Result<Option<Reached>, PatternError>) -> Result<(Range, bool), Error> {
    let reached = answer
        .map_err(invalid_pattern)?
        .ok_or_else(|| Error::nothing_to_do("search.no_match", "the pattern has no match"))?;
    Ok((reached.range, reached.wrapped))
}

/// Gives up the search in progress, as `search.abort` does, and repeats the
/// last one accepted in the current document: a jump from there to the next
/// match in the direction given, which is then that of `search.next`. `from`
/// is the byte offset the cursor had when the client began the search at
/// another place in the same line; it counts while it is in that line. With
/// no match, or no search to repeat, the error of `search.next`, and nothing
/// but the search given up is changed. For a command handler of the client.
/// Not part of the command API.
#[doc(hidden)]
pub fn repeat_search(
    registry: &mut Registry,
    backward: bool,
    from: Option<usize>,
) -> Result<(), Error> {
    let open = open_of(registry)?;
    let direction = if backward {
        Direction::Backward
    } else {
        Direction::Forward
    };
    let place = open.current().zip(open.location_without_search());
    let from = from.filter(|&from| {
        place.is_some_and(|(document, location)| {
            let pos = document.text.offset_to_pos(from);
            pos.is_ok_and(|pos| pos.line == location.pos.line)
        })
    });
    let question = step_question(place, open.accepted_query(), from, direction, 1);
    let answer = match question {
        Ok(question) => reached(open.step_to(question)?),
        Err(error) => Err(error),
    };
    if let Some(live) = open.end_search() {
        restore(open, live);
    }
    let (found, _) = answer?;
    let path = open.current().expect("it has the match").path.clone();
    open.repeated(direction);
    open.jump_to_accepted(Location::new(path, found.start));
    open.led_to_match(found.end.offset);
    Ok(())
}

/// Where the match highlighted in the current document starts that is `at` a
/// byte offset, when that is in the bytes `range`, else the first that starts
/// in `range`; `None` without one. Unlike `search.matches` it looks for no
/// other match. An error when the command is put back
/// ([`is_put_back`](super::is_put_back)). For a command handler of the client.
/// Not part of the command API.
#[doc(hidden)]
pub fn highlight_starting_in(
    registry: &mut Registry,
    range: std::ops::Range<usize>,
    at: Option<usize>,
) -> Result<Option<usize>, Error> {
    open_of(registry)?.highlight_starting_in(range, at)
}

/// [`highlight_starting_in`] one of `ranges`, looked for in their order.
#[doc(hidden)]
pub fn highlight_starting_in_any(
    registry: &mut Registry,
    ranges: Vec<std::ops::Range<usize>>,
    at: Option<usize>,
) -> Result<Option<usize>, Error> {
    open_of(registry)?.highlight_starting_in_any(ranges, at)
}

fn matches(open: &mut Open, p: MatchesParams) -> Result<Matches, Error> {
    if p.ranges.is_some() && (p.index || p.range.is_some()) {
        return Err(Error::invalid_params(
            "doc.invalid_range",
            "`ranges` needs `index=false` and no `range`",
        ));
    }
    let all = 0..open.current().map_or(0, |d| d.text.text().len());
    let ranges = match p.ranges.or_else(|| Some(vec![p.range?])) {
        None => vec![all.clone()],
        Some(specs) => {
            let document = open
                .current()
                .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?;
            resolve_ranges(&document.text, &specs)?
        }
    };
    let (first, found) = if p.index {
        let range = &ranges[0];
        let (first, found) = overlapping(open.highlights(all)?, range.start, range.end);
        (Some(first), found)
    } else {
        (None, open.highlights_in(ranges)?)
    };
    Ok(Matches {
        matches: found
            .iter()
            .enumerate()
            .map(|(i, &range)| Match {
                range,
                index: first.map(|first| first + i),
            })
            .collect(),
    })
}

/// The byte ranges `specs` are in `text`, in order and without a byte in
/// common. An offset is counted on from the one before, so that many in one
/// long line cost what the line does.
fn resolve_ranges(
    text: &TextStore,
    specs: &[RangeSpec],
) -> Result<Vec<std::ops::Range<usize>>, Error> {
    let invalid = |e| Error::invalid_params("doc.invalid_range", format!("invalid range: {e}"));
    let mut known = Pos {
        offset: 0,
        line: 1,
        col: 1,
    };
    let mut resolve = |spec: PosSpec| {
        let pos = match spec.offset {
            Some(offset) if spec == PosSpec::at_offset(offset) => {
                text.offset_to_pos_from(known, offset)
            }
            _ => text.resolve(&spec),
        };
        known = pos.map_err(invalid)?;
        Ok(known.offset)
    };
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::with_capacity(specs.len());
    for spec in specs {
        let range = resolve(spec.start)?..resolve(spec.end)?;
        if range.start > range.end {
            return Err(invalid(TextError::ReversedRange));
        }
        if ranges.last().is_some_and(|last| range.start < last.end) {
            return Err(Error::invalid_params(
                "doc.invalid_range",
                "`ranges` are in order and do not overlap",
            ));
        }
        ranges.push(range);
    }
    Ok(ranges)
}

/// What the id of a list made by `search.filter_lines` begins with,
/// before the path of what was filtered.
const FILTERED: &str = "results:filter_lines:";

/// The targets of the links of `document`, line by line, when it is a
/// `results` document: a list of its lines links where they do, and a
/// line without a link has none.
fn listed_targets(document: &Document) -> Option<Vec<Option<String>>> {
    let target = |block: &Block| {
        let link = block.spans.iter().find_map(|span| span.link.as_ref());
        link.map(|link| link.target.clone())
    };
    let listed = document.kind == DocumentKind::Results;
    listed.then(|| document.blocks.iter().map(target).collect())
}

/// The lines that a filter has found, of the document or file at `path`.
#[doc(hidden)]
pub struct FoundLines {
    path: String,
    lines: Vec<MatchedLine>,
    /// Those of [`listed_targets`].
    targets: Option<Vec<Option<String>>>,
}

fn filter_lines(open: &mut Open, p: FilterParams) -> Result<Filtered, Error> {
    let document = match &p.path {
        Some(given) => doc::open_document(open, given),
        None => Some(
            open.current()
                .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?,
        ),
    };
    let found = if let Some(document) = document.cloned() {
        lines_in(open, &document, p)?
    } else {
        let path = doc::resolve(p.path.as_deref().unwrap_or_default())?;
        let text = doc::read(open, &path)?;
        FoundLines {
            lines: matching_lines(open, &path, text, false, p)?,
            path,
            targets: None,
        }
    };
    Ok(Filtered {
        document: show_found(open, &found),
    })
}

/// What `p` shows of the open `document`.
fn lines_in(open: &mut Open, document: &Document, p: FilterParams) -> Result<FoundLines, Error> {
    let path = document.path.clone();
    Ok(FoundLines {
        lines: matching_lines(open, &path, document.text.clone(), true, p)?,
        path,
        targets: listed_targets(document),
    })
}

/// The lines that `p` looks for in `text`, that of `path`, which `is_open` or
/// was read for it.
fn matching_lines(
    open: &mut Open,
    path: &str,
    text: TextStore,
    is_open: bool,
    p: FilterParams,
) -> Result<Vec<MatchedLine>, Error> {
    let live = open
        .live_search()
        .filter(|live| live.start.path == path)
        .map(|live| live.session.query().clone())
        .unwrap_or_default();
    let what = What::Lines(filter_query(p, live));
    let lines = open.lines(Question { text, what }, is_open)?;
    lines.map_err(invalid_pattern)
}

/// Makes the list of the lines `found` the current document.
fn show_found(open: &mut Open, found: &FoundLines) -> Arc<Document> {
    let FoundLines {
        path,
        lines,
        targets,
    } = found;
    let entries: Vec<Entry> = lines
        .iter()
        .map(|l| Entry {
            text: l.text.clone(),
            target: match targets {
                Some(listed) => listed.get(l.line - 1).cloned().flatten(),
                None => Some(target_of(
                    path,
                    Some(LinePos {
                        line: l.line,
                        col: 1,
                    }),
                )),
            },
        })
        .collect();
    let document = results_document(format!("{FILTERED}{path}"), &entries);
    // The lines of a generated document are those of what it was made for,
    // and the links kept from a list are the words of whoever made that.
    let source = open.get(path).filter(|_| targets.is_some());
    let by_reader = source.is_some_and(|source| open.written(source).by_reader());
    let project = open.project_of(path).or_else(|| Path::new(path).parent());
    match project.map(Path::to_path_buf) {
        _ if by_reader => open.jump_named(document),
        Some(project) => open.jump_derived_for(document, &project),
        None => open.jump_derived(document),
    };
    let document = open.current().expect("a jump makes the document current");
    Arc::clone(document)
}

/// One line of a `results` document.
pub(super) struct Entry {
    /// The line as it was read.
    pub(super) text: String,
    /// Where the line's link goes, as `nav.follow` reads a target;
    /// `None` for a line that is no link.
    pub(super) target: Option<String>,
}

/// `text` on one row and safe to show: control characters are
/// replaced, so a line stays on its row, and bidi controls as
/// everywhere.
pub(super) fn flat(text: &str) -> String {
    sanitise_line(text)
}

/// The `results` document `id` of `entries`: their texts, one per
/// line, each block linking to its entry's target if it has one.
pub(super) fn results_document(id: String, entries: &[Entry]) -> Document {
    let shown: Vec<String> = entries.iter().map(|entry| flat(&entry.text)).collect();
    let mut lines = shown.join("\n");
    // What follows the last line end is no line.
    if shown.last().is_some_and(String::is_empty) {
        lines.push('\n');
    }
    let text = TextStore::from_bytes(lines.as_bytes());
    let mut blocks = Document::from_text(&id, text.clone()).blocks;
    blocks.truncate(entries.len());
    for ((block, entry), shown) in blocks.iter_mut().zip(entries).zip(shown) {
        if let Some(target) = &entry.target {
            let link = Link::new(target.clone(), LinkKind::Explicit);
            block.spans.push(
                Span::new(SpanKind::Link, block.source, shown)
                    .with_class("results.link")
                    .with_link(link),
            );
        }
    }
    Document::new(
        id.clone(),
        DocumentKind::Results,
        id,
        INITIAL_REVISION,
        text,
        blocks,
    )
}

/// Where the search in progress is.
fn is_at(open: &Open) -> Result<Found, Error> {
    let live = open.live_search().ok_or_else(no_session)?;
    Ok(Found {
        current: live.session.current(),
        location: live.location(),
        wrapped: live.session.wrapped(),
        pattern_valid: live.fault.is_none(),
    })
}

/// Returns to where the search `live` began, the location captured at
/// `search.start`, when its document is still the current one; its
/// number then.
fn restore(open: &mut Open, live: LiveSearch) -> Option<u64> {
    let current = open.current().is_some_and(|d| d.path == live.start.path);
    current.then(|| {
        let number = live.number;
        open.return_from(live);
        open.gave_up_search();
        number
    })
}

fn no_session() -> Error {
    Error::nothing_to_do("search.no_session", "no search is in progress")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_results_document_has_a_block_with_its_link_for_each_entry() {
        for texts in [
            &[][..],
            &["a"],
            &[""],
            &["", ""],
            &["a", ""],
            &["", "a"],
            &["a", "", ""],
        ] {
            let target = |line: usize| format!("/f:{line}");
            let entries: Vec<Entry> = texts
                .iter()
                .enumerate()
                .map(|(line, text)| Entry {
                    text: (*text).to_owned(),
                    target: Some(target(line)),
                })
                .collect();

            let document = results_document("results:x".to_owned(), &entries);

            let links: Vec<&str> = document.links().map(|link| link.target.as_str()).collect();
            let wanted: Vec<String> = (0..texts.len()).map(target).collect();
            assert_eq!(links, wanted, "{texts:?}");
            assert_eq!(document.blocks.len(), texts.len(), "{texts:?}");
            let lines: Vec<_> = (1..=texts.len())
                .map(|line| document.text.line_text(line).unwrap())
                .collect();
            assert_eq!(lines, texts, "{texts:?}");
        }
    }
}
