//! Guard (release 2, search-only-what-is-shown): the cells highlighted on
//! the screen are those of the full list of matches, over random moves,
//! scrolls, resizes, wraps, reloads and searches, in short lines and in
//! long ones that wrap or are chopped. Every letter of the document is
//! another one, so a cell says which place in the text it shows.

use std::collections::HashMap;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, String> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| error.kind().to_owned());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({ "keys": keys }));
}

/// Letters one column wide, none of them twice in a text.
fn alphabet() -> impl Iterator<Item = char> {
    [
        '\u{100}'..='\u{17f}',
        'α'..='ω',
        'а'..='џ',
        'Ҋ'..='ӿ',
        '\u{1e00}'..='\u{1e95}',
    ]
    .into_iter()
    .flatten()
}

/// Lines of `lengths` letters, with a space after every fifth.
fn text(lengths: &[usize]) -> String {
    let mut letters = alphabet();
    let mut text = String::new();
    for &length in lengths {
        for (i, letter) in (&mut letters).take(length).enumerate() {
            if i > 0 && i % 5 == 0 {
                text.push(' ');
            }
            text.push(letter);
        }
        text.push('\n');
    }
    text
}

const PATTERNS: [&str; 10] = [
    ".",
    "..",
    r"\S+",
    r"\S \S",
    "^..",
    "..$",
    "[α-ω]{2,}|[ā-ď]",
    r"(?s).\n.",
    " ",
    "zz",
];

#[derive(Debug, Clone)]
enum Op {
    Search(usize, bool),
    /// A search typed and not accepted yet, or given up.
    Typed(usize, bool),
    Next,
    Prev,
    EmptyLine,
    Clear,
    Line(usize),
    /// A place in a line, by its column.
    Place(usize, usize),
    Keys(&'static str),
    Resize(u16, u16),
    Wrap(bool),
    Sideways(usize),
    /// The file with another text, or the same.
    Reload(Option<Vec<usize>>),
}

/// Lines, with the long ones several screens wide and high.
fn lengths() -> impl Strategy<Value = Vec<usize>> {
    let length = prop_oneof![8 => 0usize..30, 1 => 100usize..250];
    prop::collection::vec(length, 1..16).prop_filter("letters for all", |lengths| {
        lengths.iter().sum::<usize>() <= alphabet().count()
    })
}

fn ops() -> impl Strategy<Value = Vec<Op>> {
    let op = prop_oneof![
        4 => (0..PATTERNS.len(), any::<bool>()).prop_map(|(p, back)| Op::Search(p, back)),
        2 => (0..PATTERNS.len(), any::<bool>()).prop_map(|(p, keep)| Op::Typed(p, keep)),
        3 => Just(Op::Next),
        2 => Just(Op::Prev),
        1 => Just(Op::EmptyLine),
        1 => Just(Op::Clear),
        3 => (1usize..20).prop_map(Op::Line),
        3 => (1usize..5, 1usize..300).prop_map(|(line, col)| Op::Place(line, col)),
        3 => prop::sample::select(vec!["j", "k", "space", "b", "G", "g g"]).prop_map(Op::Keys),
        2 => (12u16..50, 4u16..14).prop_map(|(w, h)| Op::Resize(w, h)),
        2 => any::<bool>().prop_map(Op::Wrap),
        2 => (0usize..200).prop_map(Op::Sideways),
        2 => proptest::option::of(lengths()).prop_map(Op::Reload),
    ];
    prop::collection::vec(op, 1..25)
}

/// The viewer looked at, and another that does the same and is the one
/// asked for the full list: the first never is.
struct Twins {
    shown: EventLoop,
    asked: EventLoop,
    path: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

impl Twins {
    fn both(&mut self, run: impl Fn(&mut EventLoop)) {
        run(&mut self.shown);
        run(&mut self.asked);
    }

    fn apply(&mut self, op: &Op) {
        match op {
            Op::Typed(pattern, keep) => {
                self.both(|view| prompt(view, *pattern, false));
                self.assert_marks("typing");
                self.both(|view| {
                    if *keep {
                        let _ = dispatch(view, "prompt.accept", json!({}));
                    } else {
                        ok(view, "prompt.abort", json!({}));
                    }
                });
            }
            Op::Reload(lengths) => {
                if let Some(lengths) = lengths {
                    std::fs::write(&self.path, text(lengths)).unwrap();
                }
                self.both(|view| drop(ok(view, "doc.reload", json!({}))));
            }
            _ => self.both(|view| act(view, op)),
        }
    }
}

fn prompt(view: &mut EventLoop, pattern: usize, back: bool) {
    let direction = if back { "backward" } else { "forward" };
    ok(
        view,
        "prompt.open",
        json!({ "kind": "search", "direction": direction }),
    );
    let params = json!({ "action": "insert", "text": PATTERNS[pattern] });
    ok(view, "prompt.edit", params);
}

/// What one viewer does. A step with nothing to step to is refused: that
/// too changes nothing.
fn act(view: &mut EventLoop, op: &Op) {
    match op {
        Op::Search(pattern, back) => {
            prompt(view, *pattern, *back);
            // With no match the prompt closes all the same.
            let _ = dispatch(view, "prompt.accept", json!({}));
        }
        Op::Next => drop(dispatch(view, "search.next", json!({}))),
        Op::Prev => drop(dispatch(view, "search.prev", json!({}))),
        Op::EmptyLine => {
            ok(view, "prompt.open", json!({ "kind": "search" }));
            let _ = dispatch(view, "prompt.accept", json!({}));
        }
        Op::Clear => drop(ok(view, "search.clear", json!({}))),
        Op::Line(line) => drop(dispatch(view, "view.cursor", json!({ "line": line }))),
        Op::Place(line, col) => {
            let params = json!({ "line": line, "col": col });
            drop(dispatch(view, "view.cursor", params));
            drop(dispatch(view, "view.column", json!({ "enabled": false })));
        }
        Op::Keys(keys) => key(view, keys),
        Op::Resize(width, height) => {
            view.sender()
                .send(Event::Resize(Size {
                    width: *width,
                    height: *height,
                }))
                .unwrap();
            view.turn().unwrap();
        }
        Op::Wrap(wrap) => {
            let params = json!({ "name": "view.wrap", "value": wrap });
            ok(view, "config.set", params);
        }
        Op::Sideways(offset) => {
            drop(dispatch(view, "view.hscroll", json!({ "offset": offset })));
        }
        Op::Typed(..) | Op::Reload(_) => unreachable!("of both viewers"),
    }
}

impl Twins {
    /// Each letter on the screen is highlighted when it is in a match of the
    /// full list, and not else. Returns how many are highlighted.
    fn assert_marks(&mut self, after: &str) -> usize {
        self.asked.draw().unwrap();
        let found = ok(&mut self.asked, "search.matches", json!({}));
        let view = &mut self.shown;
        view.draw().unwrap();
        let screen = ok(view, "view.render", json!({}));
        let rows: Vec<String> = serde_json::from_value(screen["lines"].clone()).unwrap();
        let document = ok(view, "doc.text", json!({}));
        let offsets: HashMap<char, usize> = document["text"]
            .as_str()
            .unwrap()
            .char_indices()
            .filter(|(_, c)| !c.is_whitespace())
            .map(|(offset, c)| (c, offset))
            .collect();
        let matches: Vec<std::ops::Range<u64>> = found["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                m["range"]["start"]["offset"].as_u64().unwrap()
                    ..m["range"]["end"]["offset"].as_u64().unwrap()
            })
            .collect();

        let (mut wrong, mut marked) = (Vec::new(), 0);
        // The breadcrumbs bar is row 0 and the status line the last one.
        for (y, row) in rows.iter().enumerate().take(rows.len() - 1).skip(1) {
            for (x, letter) in row.chars().enumerate() {
                let Some(&offset) = offsets.get(&letter) else {
                    continue;
                };
                let (x16, y16) = (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
                let shown = view.front_end().style_at(x16, y16).unwrap().reverse;
                let offset = u64::try_from(offset).unwrap();
                let wanted = matches.iter().any(|m| m.contains(&offset));
                marked += usize::from(shown);
                if shown != wanted {
                    wrong.push((x, y, letter, shown));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "after {after}, (x, y, letter, highlighted): {wrong:?}\n{}",
            rows.join("\n")
        );
        marked
    }
}

fn viewers(source: &str) -> Twins {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-shown-marks-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("f.txt");
    std::fs::write(&path, source).unwrap();
    let opened = || {
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        // The file is reloaded by the test only: a watcher would do it again,
        // at its own time.
        session.set_watcher_factory(Box::new(|_| Err(std::io::Error::other("not watched"))));
        let size = Size {
            width: 30,
            height: 9,
        };
        let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        view
    };
    Twins {
        shown: opened(),
        asked: opened(),
        path,
        _dir: tmp,
    }
}

/// So that the guard is not passed by a screen that shows nothing.
#[test]
fn a_match_on_every_letter_highlights_them_all() {
    let mut viewers = viewers(&text(&[20, 200, 5]));
    viewers.apply(&Op::Search(0, false));

    assert!(viewers.assert_marks("a search") > 100);
    viewers.apply(&Op::Wrap(false));
    viewers.apply(&Op::Line(2));
    viewers.apply(&Op::Sideways(90));
    assert!(viewers.assert_marks("scrolled sideways") > 20);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn the_highlighted_cells_are_those_of_the_full_list(
        lengths in lengths(),
        ops in ops(),
    ) {
        let mut viewers = viewers(&text(&lengths));
        for (i, op) in ops.iter().enumerate() {
            viewers.apply(op);
            viewers.assert_marks(&format!("op {i}, {op:?}"));
        }
    }
}
