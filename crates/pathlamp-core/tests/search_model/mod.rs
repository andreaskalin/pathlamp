//! A model of search in one document that keeps the full list of matches,
//! as `Matcher::find`, `first_from`, `step` and `overlapping` of
//! `pathlamp-search` give it, run against a session over random sequences
//! of commands (release 2, search-only-what-is-shown).
//!
//! After each command the session must give the model's answer, have the
//! cursor where the model has it, give the model's matches, and have the
//! history a second session gets that only makes the model's moves.

// Each test that uses this uses a part of it.
#![allow(dead_code)]

use std::path::PathBuf;

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::{Session, repeat_search};
use pathlamp_search::{Direction, Matcher, Mode, Query, first_from, overlapping, step};
use pathlamp_text::{Pos, Range, TextStore};
use proptest::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Nothing;

#[derive(Deserialize, JsonSchema)]
struct RepeatParams {
    backward: bool,
    from: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct Repeated {}

/// Enter on an empty search line, which the client does with a function of
/// the core, as a command of this test.
fn empty_line(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Nothing)?;
    registry.register_with_context(
        CommandSpec::new(
            "test.empty_line",
            Layer::Session,
            Stability::Unstable,
            "Test: Enter on an empty search line.",
        ),
        |context: &mut Context<'_, Nothing>, p: RepeatParams| {
            repeat_search(context.registry_mut(), p.backward, p.from)?;
            Ok::<_, Error>(Repeated {})
        },
    )
}

pub fn session() -> Session {
    Session::with_extensions(&[empty_line])
}

pub fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

pub const PATTERNS: [&str; 14] = [
    "a", "ab", "b a", "é", "A", ".", "a+", "^a", "b$", r"a\nb", r"\s+", "(", "zz", "",
];

#[derive(Debug, Clone)]
pub struct Options {
    pub pattern: usize,
    pub regex: bool,
    pub case: usize,
    pub word: bool,
    pub backward: bool,
}

impl Options {
    fn query(&self) -> Query {
        use pathlamp_search::Case;
        Query {
            pattern: PATTERNS[self.pattern].into(),
            mode: if self.regex { Mode::Regex } else { Mode::Plain },
            case: [Case::Smart, Case::Sensitive, Case::Insensitive][self.case],
            word: self.word,
        }
    }

    fn params(&self) -> Value {
        let case = ["smart", "sensitive", "insensitive"][self.case];
        json!({
            "pattern": PATTERNS[self.pattern],
            "mode": if self.regex { "regex" } else { "plain" },
            "case": case,
            "word": self.word,
            "direction": if self.backward { "backward" } else { "forward" },
        })
    }
}

#[derive(Debug, Clone)]
pub enum Op {
    /// The cursor to a line and column, as far as the document has them.
    Move(usize, usize),
    Start(Options),
    Update(usize),
    Accept,
    Abort,
    Next(usize),
    Prev(usize),
    /// Backward, and the column the cursor had, on the cursor's line.
    EmptyLine(bool, Option<usize>),
    Clear,
    /// The file with another text, or the same, read again.
    Reload(Option<String>),
    CloseAndOpen,
}

pub fn texts() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "a", "a", "b", "ab", "A", " ", "x", "é", "\n", "\n", "\n", "\r\n",
    ]);
    prop::collection::vec(piece, 0..60).prop_map(|pieces| pieces.concat())
}

fn options() -> impl Strategy<Value = Options> {
    (
        0..PATTERNS.len(),
        any::<bool>(),
        0usize..3,
        prop::bool::weighted(0.15),
        any::<bool>(),
    )
        .prop_map(|(pattern, regex, case, word, backward)| Options {
            pattern,
            regex,
            case,
            word,
            backward,
        })
}

fn count() -> impl Strategy<Value = usize> {
    prop_oneof![8 => 0usize..4, 2 => 4usize..100, 1 => Just(usize::MAX)]
}

pub fn ops() -> impl Strategy<Value = Vec<Op>> {
    let op = prop_oneof![
        3 => (1usize..12, 1usize..12).prop_map(|(line, col)| Op::Move(line, col)),
        5 => options().prop_map(Op::Start),
        3 => (0..PATTERNS.len()).prop_map(Op::Update),
        4 => Just(Op::Accept),
        2 => Just(Op::Abort),
        4 => count().prop_map(Op::Next),
        3 => count().prop_map(Op::Prev),
        3 => (any::<bool>(), proptest::option::of(0usize..10))
            .prop_map(|(backward, from)| Op::EmptyLine(backward, from)),
        1 => Just(Op::Clear),
        2 => proptest::option::of(texts()).prop_map(Op::Reload),
        1 => Just(Op::CloseAndOpen),
    ];
    prop::collection::vec(op, 1..30)
}

struct Live {
    query: Query,
    direction: Direction,
    origin: Pos,
    cleared: bool,
}

struct Accepted {
    query: Query,
    direction: Direction,
    on: bool,
    revision: u64,
}

struct Model {
    real: Session,
    /// Makes the model's moves and never searches.
    twin: Session,
    dir: TempDir,
    path: PathBuf,
    name: String,
    text: TextStore,
    cursor: Pos,
    live: Option<Live>,
    accepted: Option<Accepted>,
}

fn pos(value: &Value) -> Pos {
    let number = |name: &str| usize::try_from(value[name].as_u64().unwrap()).unwrap();
    Pos {
        offset: number("offset"),
        line: number("line"),
        col: number("col"),
    }
}

fn kind<T>(result: Result<T, Error>) -> Result<T, String> {
    result.map_err(|e| e.kind().to_owned())
}

fn find(text: &TextStore, query: &Query) -> Vec<Range> {
    Matcher::new(query).unwrap().find(text)
}

impl Model {
    fn new(source: &str) -> Model {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-search-model-")
            .tempdir()
            .unwrap();
        let path = std::fs::canonicalize(dir.path()).unwrap().join("f.txt");
        std::fs::write(&path, source).unwrap();
        let name = path.to_string_lossy().into_owned();
        let mut model = Model {
            real: session(),
            twin: Session::new(),
            dir,
            path,
            name,
            text: TextStore::from_bytes(source.as_bytes()),
            cursor: Pos {
                offset: 0,
                line: 1,
                col: 1,
            },
            live: None,
            accepted: None,
        };
        model.both("doc.open", json!({ "path": model.name }));
        model.read_back();
        model
    }

    fn both(&mut self, method: &str, params: Value) {
        call(&mut self.real, method, params.clone());
        call(&mut self.twin, method, params);
    }

    /// What the model does not say: where a document read again or opened
    /// again puts the cursor and the start of the search.
    fn read_back(&mut self) {
        let info = call(&mut self.real, "session.info", json!({}));
        self.cursor = pos(&info["location"]["pos"]);
        let text = call(&mut self.real, "doc.text", json!({}));
        self.text = TextStore::from_bytes(text["text"].as_str().unwrap().as_bytes());
        if let Some(live) = &mut self.live {
            live.origin = self.real.search_start().expect("a search").pos;
        }
    }

    fn revision(&mut self) -> u64 {
        call(&mut self.real, "doc.info", json!({}))["revision"]
            .as_u64()
            .unwrap()
    }

    fn put(&mut self, cursor: Pos) {
        self.cursor = cursor;
        let params = json!({ "line": cursor.line, "col": cursor.col });
        call(&mut self.twin, "nav.update", params);
    }

    /// A jump from `from` to `to`, with a history entry.
    fn jump(&mut self, from: Pos, to: Pos) {
        self.put(from);
        let params = json!({ "path": self.name, "line": to.line, "col": to.col });
        call(&mut self.twin, "nav.goto", params);
        self.cursor = to;
    }

    /// The match of the search in progress, and whether it wrapped.
    fn current(&self) -> (Option<Range>, bool) {
        let live = self.live.as_ref().expect("a search");
        let found = find(&self.text, &live.query);
        match first_from(&found, live.origin.offset, live.direction) {
            Some((index, wrapped)) => (Some(found[index]), wrapped),
            None => (None, false),
        }
    }

    /// What `search.start` and `search.update` answer, and the move.
    fn show(&mut self, answer: &Value, valid: bool) {
        self.live.as_mut().unwrap().cleared = false;
        let (current, wrapped) = self.current();
        let origin = self.live.as_ref().unwrap().origin;
        let at = current.map_or(origin, |found| found.start);
        assert_eq!(answer["match"], json!(current), "match");
        assert_eq!(answer["wrapped"], json!(wrapped), "wrapped");
        assert_eq!(answer["pattern_valid"], json!(valid), "pattern_valid");
        assert_eq!(pos(&answer["location"]["pos"]), at, "location");
        self.put(at);
    }

    fn apply(&mut self, op: &Op) {
        match op {
            Op::Move(line, col) => {
                let params = json!({ "line": line, "col": col });
                let real = self.real.dispatch("nav.update", params.clone());
                let twin = self.twin.dispatch("nav.update", params);
                assert_eq!(real.is_ok(), twin.is_ok(), "nav.update");
                let info = call(&mut self.real, "session.info", json!({}));
                self.cursor = pos(&info["location"]["pos"]);
            }
            Op::Start(options) => self.start(options),
            Op::Update(pattern) => {
                let params = json!({ "pattern": PATTERNS[*pattern] });
                let real = kind(self.real.dispatch("search.update", params));
                let Some(live) = &mut self.live else {
                    assert_eq!(real, Err("search.no_session".to_owned()));
                    return;
                };
                let query = Query {
                    pattern: PATTERNS[*pattern].into(),
                    ..live.query.clone()
                };
                let valid = Matcher::new(&query).is_ok();
                if valid {
                    live.query = query;
                }
                self.show(&real.unwrap(), valid);
            }
            Op::Accept => self.accept(),
            Op::Abort => {
                let real = kind(self.real.dispatch("search.abort", json!({})));
                let Some(live) = self.live.take() else {
                    assert_eq!(real, Err("search.no_session".to_owned()));
                    return;
                };
                assert_eq!(pos(&real.unwrap()["pos"]), live.origin, "abort");
                self.put(live.origin);
            }
            Op::Next(count) => self.step("search.next", false, *count),
            Op::Prev(count) => self.step("search.prev", true, *count),
            Op::EmptyLine(backward, from) => self.empty_line(*backward, *from),
            Op::Clear => {
                call(&mut self.real, "search.clear", json!({}));
                if let Some(live) = &mut self.live {
                    live.cleared = true;
                } else if let Some(accepted) = &mut self.accepted {
                    accepted.on = false;
                }
            }
            Op::Reload(source) => {
                if let Some(source) = source {
                    std::fs::write(&self.path, source).unwrap();
                }
                self.both("doc.reload", json!({}));
                self.read_back();
            }
            Op::CloseAndOpen => {
                self.both("doc.close", json!({ "path": self.name }));
                self.both("doc.open", json!({ "path": self.name }));
                self.accepted = None;
                self.read_back();
            }
        }
    }

    fn start(&mut self, options: &Options) {
        let real = kind(self.real.dispatch("search.start", options.params()));
        if let Some(live) = self.live.take() {
            self.put(live.origin);
        }
        let query = options.query();
        if Matcher::new(&query).is_err() {
            assert_eq!(real, Err("search.invalid_pattern".to_owned()));
            return;
        }
        self.live = Some(Live {
            query,
            direction: if options.backward {
                Direction::Backward
            } else {
                Direction::Forward
            },
            origin: self.cursor,
            cleared: false,
        });
        self.show(&real.unwrap(), true);
    }

    fn accept(&mut self) {
        let real = kind(self.real.dispatch("search.accept", json!({})));
        if self.live.is_none() {
            assert_eq!(real, Err("search.no_session".to_owned()));
            return;
        }
        let (Some(found), _) = self.current() else {
            assert_eq!(real, Err("search.no_match".to_owned()));
            return;
        };
        assert_eq!(pos(&real.unwrap()["pos"]), found.start, "accept");
        let live = self.live.take().unwrap();
        self.jump(live.origin, found.start);
        let revision = self.revision();
        self.accepted = Some(Accepted {
            query: live.query,
            direction: live.direction,
            on: !live.cleared,
            revision,
        });
    }

    /// The match `count` on from `from` and whether that wrapped, or why
    /// there is none.
    fn reached(
        &self,
        query: Option<Query>,
        from: usize,
        direction: Direction,
        count: usize,
    ) -> Result<(Range, bool), String> {
        let query = query.ok_or("search.no_pattern")?;
        let found = find(&self.text, &query);
        let (index, wrapped) = step(&found, from, direction, count).ok_or("search.no_match")?;
        Ok((found[index], wrapped))
    }

    fn step(&mut self, method: &str, against: bool, count: usize) {
        let real = kind(self.real.dispatch(method, json!({ "count": count })));
        let accepted = self.accepted.as_ref();
        let query = match &self.live {
            Some(live) => Some(live.query.clone()),
            None => accepted.map(|accepted| accepted.query.clone()),
        };
        let direction = accepted
            .filter(|_| self.live.is_none())
            .map_or(Direction::Forward, |accepted| accepted.direction);
        let direction = if against {
            direction.reversed()
        } else {
            direction
        };
        let (found, wrapped) = match self.reached(query, self.cursor.offset, direction, count) {
            Ok(reached) => reached,
            Err(why) => {
                assert_eq!(real.unwrap_err(), why, "{method}");
                return;
            }
        };
        let real = real.unwrap();
        assert_eq!(pos(&real["pos"]), found.start, "{method}");
        assert_eq!(real["wrapped"], json!(wrapped), "{method} wrapped");
        self.put(found.start);
        let revision = self.revision();
        if let Some(live) = &mut self.live {
            live.cleared = false;
        } else if let Some(accepted) = &mut self.accepted {
            accepted.on = true;
            accepted.revision = revision;
        }
    }

    fn empty_line(&mut self, backward: bool, from: Option<usize>) {
        let line = self
            .live
            .as_ref()
            .map_or(self.cursor, |live| live.origin)
            .line;
        // A column the client had, as an offset in the cursor's line.
        let from = from.map(|col| {
            let start = self.text.line_starts()[line - 1];
            (start + col).min(self.text.text().len())
        });
        let params = json!({ "backward": backward, "from": from });
        let real = kind(self.real.dispatch("test.empty_line", params));
        if let Some(live) = self.live.take() {
            self.put(live.origin);
        }
        let direction = if backward {
            Direction::Backward
        } else {
            Direction::Forward
        };
        let from = from
            .filter(|&from| {
                let pos = self.text.offset_to_pos(from);
                pos.is_ok_and(|pos| pos.line == self.cursor.line)
            })
            .unwrap_or(self.cursor.offset);
        let query = self
            .accepted
            .as_ref()
            .map(|accepted| accepted.query.clone());
        let found = match self.reached(query, from, direction, 1) {
            Ok((found, _)) => found,
            Err(why) => {
                assert_eq!(real.unwrap_err(), why, "empty line");
                return;
            }
        };
        real.unwrap();
        self.jump(self.cursor, found.start);
        let revision = self.revision();
        let accepted = self.accepted.as_mut().expect("it had the query");
        accepted.direction = direction;
        accepted.on = true;
        accepted.revision = revision;
    }

    /// The full list of what is highlighted.
    fn highlighted(&mut self) -> Vec<Range> {
        if let Some(live) = &self.live {
            return if live.cleared {
                Vec::new()
            } else {
                find(&self.text, &live.query)
            };
        }
        let revision = self.revision();
        match &self.accepted {
            Some(accepted) if accepted.on && accepted.revision == revision => {
                find(&self.text, &accepted.query)
            }
            _ => Vec::new(),
        }
    }

    /// The cursor, the matches and the history after a command. With
    /// `without_index` the answers of `index=false` are asked first, so
    /// that no full list has been asked for before them.
    fn check(&mut self, span: (usize, usize), without_index: bool) {
        let info = call(&mut self.real, "session.info", json!({}));
        assert_eq!(pos(&info["location"]["pos"]), self.cursor, "the cursor");

        let all = self.highlighted();
        let len = self.text.text().len();
        let (a, b) = (span.0 % (len + 1), span.1 % (len + 1));
        let boundary = |mut at: usize| {
            // A place in the text: not within a letter or a line end.
            while self.text.offset_to_pos(at).is_err() {
                at -= 1;
            }
            at
        };
        let (start, end) = (boundary(a.min(b)), boundary(a.max(b)));
        let range = json!({ "start": { "offset": start }, "end": { "offset": end } });
        let (first, shown) = overlapping(&all, start, end);
        if without_index {
            let ranges = |found: &[Range]| -> Vec<Value> {
                found
                    .iter()
                    .map(|range| json!({ "range": range }))
                    .collect()
            };
            let params = json!({ "range": range, "index": false });
            let got = call(&mut self.real, "search.matches", params);
            assert_eq!(got["matches"], json!(ranges(shown)), "shown {start}..{end}");
            let got = call(&mut self.real, "search.matches", json!({ "index": false }));
            assert_eq!(got["matches"], json!(ranges(&all)), "all, no index");
        }

        // Without the index is what a client asks for, mostly with no full
        // list made before: ask for one only now and then there.
        if !without_index || span.0.is_multiple_of(4) {
            let indexed = |first: usize, found: &[Range]| -> Vec<Value> {
                found
                    .iter()
                    .enumerate()
                    .map(|(i, range)| json!({ "range": range, "index": first + i }))
                    .collect()
            };
            let got = call(&mut self.real, "search.matches", json!({ "range": range }));
            assert_eq!(
                got["matches"],
                json!(indexed(first, shown)),
                "{start}..{end}"
            );
            let got = call(&mut self.real, "search.matches", json!({}));
            assert_eq!(got["matches"], json!(indexed(0, &all)), "all");
        }

        assert_eq!(
            places(&mut self.real),
            places(&mut self.twin),
            "the history"
        );
    }
}

/// The places of the history and where it is at. Not their anchors, which
/// a jump takes and `nav.update` does not.
fn places(session: &mut Session) -> Value {
    let history = call(session, "nav.history", json!({}));
    let entries: Vec<Value> = history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| json!([e["location"]["path"], e["location"]["pos"]]))
        .collect();
    json!([history["index"], entries])
}

/// Runs `ops` on a document of `source`, checking after each.
pub fn run(source: &str, ops: &[Op], spans: &[(usize, usize)], without_index: bool) {
    let mut model = Model::new(source);
    for (i, op) in ops.iter().enumerate() {
        model.apply(op);
        // A full list asked for may be kept: not after every command.
        model.check(spans[i % spans.len()], without_index);
    }
    drop(model.dir);
}

pub fn spans() -> impl Strategy<Value = Vec<(usize, usize)>> {
    prop::collection::vec((0usize..200, 0usize..200), 1..8)
}
