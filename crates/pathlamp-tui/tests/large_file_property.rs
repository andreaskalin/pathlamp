//! Random steps in a large file, with the job that parses it let go
//! somewhere among them, end as in a viewer that parsed the file at once
//! and was sent the same steps (release 5,
//! large-file-parsed-beside-the-loop).
//!
//! A source file has the same rows as its text, so every step is made in it
//! and the whole screen is compared. A table and markdown have other rows
//! than their text, so what a step by rows does there depends on when the
//! file is exchanged, as it should: a scroll, a page, a percent, a wrap of
//! long lines, a resize, a row or a word of the cursor mode, and a search as
//! it is typed (which scrolls when its match is off the screen). In those
//! the steps go to places in the text, and what is compared is where the
//! reader is, the marks, the history, the matches, and the screen after one
//! more jump to a line. That the exchange itself leaves a reader who has
//! scrolled at the same line is a test of its own.
//!
//! Left out for all: what a text has none of (the next block, heading, link
//! or hint, `view.format`, `view.record`, a name looked up), and a reload,
//! which parses at once by itself (`large_file_left.rs` in pathlamp-core).

mod large_file_common;

use std::path::Path;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Event, EventLoop, Size};
use proptest::prelude::*;
use serde_json::{Value, json};

#[derive(Clone, Debug)]
enum Step {
    Key(&'static str),
    Command(&'static str, Value),
    /// `nav.goto` this line of the large file.
    GoTo(usize),
    /// `doc.open` of the other file.
    Other,
    Resize(u16, u16),
}

fn run(view: &mut EventLoop, path: &Path, step: &Step) {
    let send = |view: &mut EventLoop, method: &str, params: Value| {
        let (reply, answer) = std::sync::mpsc::channel();
        view.sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        // It may be refused (nothing to go back to), in both viewers.
        while answer.try_recv().is_err() {
            view.turn().unwrap();
        }
    };
    match step {
        Step::Key(notation) => key(view, notation),
        Step::Command(method, params) => send(view, method, params.clone()),
        Step::GoTo(line) => send(view, "nav.goto", json!({"path": path, "line": line})),
        Step::Other => {
            let other = path.with_file_name("other.md");
            send(view, "doc.open", json!({ "path": other }));
        }
        Step::Resize(width, height) => {
            let size = Size {
                width: *width,
                height: *height,
            };
            view.sender().send(Event::Resize(size)).unwrap();
            view.turn().unwrap();
        }
    }
}

/// `/` and a pattern, then accepted, given up, or left open.
fn typed(patterns: &'static [&'static [&'static str]]) -> impl Strategy<Value = Vec<Step>> {
    let ends = prop_oneof![
        3 => Just(Some("enter")),
        1 => Just(Some("esc")),
        1 => Just(None),
    ];
    (prop::sample::select(patterns), ends).prop_map(|(pattern, end)| {
        let keys = ["/"].into_iter().chain(pattern.iter().copied()).chain(end);
        keys.map(Step::Key).collect()
    })
}

fn one(step: impl Strategy<Value = Step>) -> impl Strategy<Value = Vec<Step>> {
    step.prop_map(|step| vec![step])
}

fn pressed(keys: &'static [&'static str]) -> impl Strategy<Value = Vec<Step>> {
    one(prop::sample::select(keys).prop_map(Step::Key))
}

fn pane() -> impl Strategy<Value = Vec<Step>> {
    let pane = |method, name: &str| Step::Command(method, json!({ "name": name }));
    one(prop::sample::select(vec![
        pane("pane.open", "history"),
        pane("pane.close", "history"),
    ]))
}

/// What is a place in the text whatever its rows are.
fn placed(lines: usize) -> impl Strategy<Value = Vec<Step>> {
    prop_oneof![
        4 => one((1..lines).prop_map(Step::GoTo)),
        2 => Just(vec![Step::Key("m"), Step::Key("a")]),
        1 => Just(vec![Step::Key("m"), Step::Key("B")]),
        2 => Just(vec![Step::Key("'"), Step::Key("a")]),
        1 => Just(vec![Step::Key("'"), Step::Key("B")]),
        2 => one(Just(Step::Command("nav.back", json!({})))),
        1 => one(Just(Step::Command("nav.forward", json!({})))),
        2 => one(Just(Step::Other)),
        1 => pane(),
    ]
}

/// Every step there is in a source file.
fn any(lines: usize) -> impl Strategy<Value = Vec<Step>> {
    const PATTERNS: &[&[&str]] = &[
        &["i", "t", "e", "m", "_", "3"],
        &["c", "a", "l", "l"],
        &["L", "O", "N", "G"],
        &["n", "o", "w", "h", "e", "r", "e"],
    ];
    let size = (30..130u16, 6..24u16);
    prop_oneof![
        4 => placed(lines),
        4 => pressed(&["j", "k", "space", "b", "d", "u", "G", "n", "N"]),
        2 => typed(PATTERNS),
        1 => Just(vec![Step::Key("1"), Step::Key("G")]),
        1 => pressed(&["right", "left"]),
        1 => Just(vec![Step::Key("5"), Step::Key("0"), Step::Key("%")]),
        1 => one(Just(Step::Command("view.wrap", json!({})))),
        2 => size.prop_map(|(width, height)| {
            // Then a move: until one the session has the rows of the window
            // before in the place, and an exchange, as any reload, tells it.
            vec![Step::Resize(width, height), Step::Key("j"), Step::Key("k")]
        }),
        // The cursor mode and a selection, and out of it.
        2 => pressed(&["v", "V", "w", "l", "$", "0", "esc"]),
    ]
}

fn walk(steps: impl Strategy<Value = Vec<Step>>) -> impl Strategy<Value = (Vec<Step>, usize)> {
    let steps = prop::collection::vec(steps, 1..10).prop_map(|steps| steps.concat());
    (steps, any_index()).prop_map(|(steps, at)| {
        let at = at.index(steps.len() + 1);
        (steps, at)
    })
}

fn any_index() -> impl Strategy<Value = prop::sample::Index> {
    proptest::arbitrary::any::<prop::sample::Index>()
}

/// Without the anchors, which a location gets when its text is replaced.
fn but_anchors(value: Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .into_iter()
            .filter(|(name, _)| name != "anchor")
            .map(|(name, value)| (name, but_anchors(value)))
            .collect(),
        Value::Array(values) => values.into_iter().map(but_anchors).collect(),
        value => value,
    }
}

fn asked(view: &mut EventLoop, method: &str) -> Value {
    let (reply, answer) = std::sync::mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params: json!({}),
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        match answer.try_recv() {
            Ok(Ok(value)) => return but_anchors(value),
            Ok(Err(error)) => return json!(error.kind()),
            Err(_) => {}
        }
    }
}

/// Where the reader is and what the session has kept, without the rows.
fn places(view: &mut EventLoop) -> Value {
    let location = asked(view, "session.info")["location"].clone();
    let without_view = |mut location: Value| {
        if let Some(fields) = location.as_object_mut() {
            fields.remove("view");
        }
        location
    };
    let mut history = asked(view, "nav.history");
    for entry in history["entries"].as_array_mut().unwrap() {
        entry["location"] = without_view(entry["location"].take());
    }
    let mut marks = asked(view, "mark.list");
    for mark in marks["marks"].as_array_mut().unwrap() {
        mark["location"] = without_view(mark["location"].take());
    }
    json!({
        "location": without_view(location),
        "history": history,
        "marks": marks,
    })
}

/// Both viewers after `steps`; the first had its file exchanged before the
/// step `at`.
fn walked(path: &Path, steps: &[Step], at: usize) -> [EventLoop; 2] {
    let (mut view, held) = held(path, WIDE, Glyphs::Unicode);
    for (n, step) in steps.iter().enumerate() {
        if n == at {
            release(&mut view, &held);
        }
        run(&mut view, path, step);
    }
    release(&mut view, &held);
    let mut expected = at_once(path, WIDE, Glyphs::Unicode);
    for step in steps {
        run(&mut expected, path, step);
    }
    [view, expected].map(|mut view| {
        quiet(&mut view);
        view
    })
}

/// The revision of the large file, open whatever is shown.
fn revision(view: &mut EventLoop, path: &Path) -> Value {
    ok(view, "doc.info", json!({ "path": path }))["revision"].clone()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn any_steps_in_source_end_on_the_same_screen((steps, at) in walk(any(1000))) {
        let (_tmp, path) = project("big.rs", &source());
        let mut views = walked(&path, &steps, at);
        prop_assert_eq!(revision(&mut views[0], &path), json!(2), "not exchanged");
        let [view, expected] = &mut views;
        for what in ["view.render", "view.cursor", "sel.get"] {
            let (got, wanted) = (asked(view, what), asked(expected, what));
            prop_assert_eq!(got, wanted, "{}, exchanged before step {}", what, at);
        }
        prop_assert_eq!(places(view), places(expected));
    }

    #[test]
    fn steps_to_places_in_a_table_end_at_the_same_places(
        (steps, at) in walk(placed(1500)),
        last in 1..1500usize,
    ) {
        same_places("big.csv", &csv(), &steps, at, last)?;
    }

    #[test]
    fn steps_to_places_in_markdown_end_at_the_same_places(
        (steps, at) in walk(placed(9000)),
        last in 1..900usize,
    ) {
        // The heading of a part, which is drawn.
        same_places("big.md", &markdown(), &steps, at, last * 10 + 1)?;
    }
}

/// Ways to scroll, which go by the rows of the text.
fn scrolled() -> impl Strategy<Value = Vec<Step>> {
    let percent =
        |value: usize| Step::Command("view.goto", json!({"target": "percent", "value": value}));
    prop_oneof![
        2 => one((1..100usize).prop_map(percent)),
        3 => pressed(&["j", "k", "space", "b", "d", "u", "G"]),
        1 => one((30..130u16, 8..24u16).prop_map(|(width, height)| Step::Resize(width, height))),
        1 => one((1..900usize).prop_map(Step::GoTo)),
    ]
}

/// The line of the text that the reader's line is of.
fn line(view: &mut EventLoop) -> usize {
    let line = &asked(view, "view.cursor")["line"];
    usize::try_from(line.as_u64().unwrap()).unwrap()
}

/// Wherever the reader has scrolled to in the text, the exchange itself
/// moves nothing: the reader's line is the same, or the nearest that is
/// drawn, and what it says is on the screen.
fn stays(name: &str, text: &str, steps: &[Step]) -> Result<(), TestCaseError> {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    for step in steps {
        run(&mut view, &path, step);
    }
    let before = line(&mut view);
    release(&mut view, &held);
    prop_assert_eq!(revision(&mut view, &path), json!(2), "not exchanged");
    let after = line(&mut view);
    prop_assert!(
        after.abs_diff(before) <= 2,
        "from line {} to {}",
        before,
        after
    );
    let said = text.lines().nth(after - 1).unwrap();
    // The number of its record or part; a blank line and a fence have none.
    let said = said
        .split(|c: char| !c.is_ascii_digit())
        .find(|digits| !digits.is_empty());
    let said = said.unwrap_or_default();
    let screen = rows(&mut view);
    prop_assert!(
        screen.iter().any(|row| row.contains(said)),
        "{said:?}: {screen:#?}"
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn the_exchange_leaves_the_reader_at_the_line_scrolled_to(
        steps in prop::collection::vec(scrolled(), 1..6),
        table in proptest::bool::ANY,
    ) {
        let steps = steps.concat();
        if table {
            stays("big.csv", &csv(), &steps)?;
        } else {
            stays("big.md", &markdown(), &steps)?;
        }
    }
}

/// `steps` end at the same places, and a jump to line `last` after them on
/// the same screen.
fn same_places(
    name: &str,
    text: &str,
    steps: &[Step],
    at: usize,
    last: usize,
) -> Result<(), TestCaseError> {
    let (_tmp, path) = project(name, text);
    let mut views = walked(&path, steps, at);
    prop_assert_eq!(revision(&mut views[0], &path), json!(2), "not exchanged");
    let [view, expected] = &mut views;
    prop_assert_eq!(
        places(view),
        places(expected),
        "exchanged before step {}",
        at
    );
    for view in [&mut *view, &mut *expected] {
        run(view, &path, &Step::GoTo(last));
    }
    prop_assert_eq!(places(view), places(expected));
    prop_assert_eq!(rows(view), rows(expected));
    Ok(())
}
