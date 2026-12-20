//! The place a search began at (search-return-place, release 2), where
//! the acceptance tests do not look: several new layouts while one
//! search is typed, other documents than plain lines, a reload that
//! changes the line itself, and what ends the place.
//!
//! The reference is a viewer with the same changes and no prompt: the
//! place held over new layouts (`relayout_keeps_place.rs`).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::{Event, EventLoop};
use serde_json::{Value, json};

const WIDTH: u16 = 40;
const HEIGHT: u16 = 12;

/// What the reader sees and holds: the cursor, the cell it is drawn in,
/// the top and the rows of the document.
type Seen = (Value, Option<Cell>, Value, Vec<String>);

fn seen(view: &mut EventLoop) -> Seen {
    let cursor = report(view);
    let cell = highlight(view, WIDTH, HEIGHT).first().copied();
    let top = ok(view, "view.info", json!({}))["top"].clone();
    let rows = ok(view, "view.render", json!({}))["lines"].clone();
    let mut rows: Vec<String> = serde_json::from_value(rows).unwrap();
    rows.pop();
    (cursor, cell, top, rows)
}

/// Lines 1 to 60, every third of them long enough for several rows.
fn lines() -> String {
    (1..=60)
        .map(|n| match n % 3 {
            0 => format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5)),
            _ => format!("short {n}\n"),
        })
        .collect()
}

/// Headings, paragraphs of joined lines, a list, a table and code.
fn markdown() -> String {
    (1..=12)
        .map(|n| {
            format!(
                "## Part {n}\n\nalpha {n} beta gamma\ndelta epsilon zeta eta theta\niota kappa\n\n\
                 - item {n} with **bold** words that go on for a while\n\n\
                 | a {n} | b |\n|---|---|\n| one {n} | two three four five six seven eight nine |\n\n\
                 ```rust\nfn f{n}() {{ let long = \"some text that is wide enough to wrap\"; }}\n```\n\n"
            )
        })
        .collect()
}

fn option(view: &mut EventLoop, name: &str, value: Value) {
    ok(view, "config.set", json!({ "name": name, "value": value }));
}

fn path_of(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    info["path"].as_str().unwrap().to_owned()
}

fn rewrite(view: &mut EventLoop, change: impl Fn(&str) -> String) {
    let path = path_of(view);
    let text = change(&std::fs::read_to_string(&path).unwrap());
    std::fs::write(&path, text).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

/// The changes the sweep makes, by a letter.
fn change(view: &mut EventLoop, what: char) {
    match what {
        'n' => option(view, "view.line_numbers", json!(true)),
        'N' => option(view, "view.line_numbers", json!(false)),
        'j' => option(view, "view.join_lines", json!(false)),
        'J' => option(view, "view.join_lines", json!(true)),
        'w' => option(view, "view.wrap", json!(false)),
        'W' => option(view, "view.wrap", json!(true)),
        's' => drop(ok(
            view,
            "view.resize",
            json!({ "width": 25, "height": HEIGHT }),
        )),
        'S' => drop(ok(
            view,
            "view.resize",
            json!({ "width": WIDTH, "height": HEIGHT }),
        )),
        'h' => drop(ok(
            view,
            "view.resize",
            json!({ "width": WIDTH, "height": 7 }),
        )),
        'r' => rewrite(view, |text| {
            format!("new words {}\n\n{text}", "above ".repeat(20))
        }),
        _ => unreachable!("{what}"),
    }
}

fn type_in(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// The places the sweeps begin a search at, a row on from them, and the
/// changes they make while it is typed.
fn fixtures() -> [(&'static str, String, Vec<Pos>); 2] {
    [
        ("a.txt", lines(), vec![(3, 60), (30, 100), (60, 110)]),
        (
            "a.md",
            markdown(),
            vec![(4, 9), (9, 3), (11, 20), (14, 30), (140, 6)],
        ),
    ]
}

const CHANGES: [&str; 10] = [
    "n", "r", "nN", "nsNS", "jw", "jJwW", "nrN", "rsS", "srnS", "rr",
];

/// Runs `before` on a viewer of the fixture, then the changes, then
/// `after`; what is seen then.
fn swept(
    (name, text, (line, col)): (&str, &str, Pos),
    before: impl Fn(&mut EventLoop),
    changes: &str,
    after: impl Fn(&mut EventLoop),
) -> Seen {
    let (mut view, _dir) = selecting(text, name, WIDTH, HEIGHT);
    place(&mut view, line, col);
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 1 }),
    );
    before(&mut view);
    for what in changes.chars() {
        change(&mut view, what);
    }
    after(&mut view);
    let mut seen = seen(&mut view);
    // The breadcrumbs name the temporary directory.
    seen.3.remove(0);
    seen
}

/// Every fixture, place and change for which `check` says two different
/// things.
fn sweep(check: impl Fn((&str, &str, Pos), &str) -> (Seen, Seen)) {
    for (name, text, places) in &fixtures() {
        for &at in places {
            for changes in CHANGES {
                let (now, wanted) = check((name, text, at), changes);
                assert_eq!(now, wanted, "{name} {at:?} {changes:?}");
            }
        }
    }
}

#[test]
fn escape_after_any_new_layouts_is_where_they_alone_leave_the_reader() {
    sweep(|at, changes| {
        let typed = if changes.len() % 2 == 0 { "a" } else { "qqq" };
        let prompt = |view: &mut EventLoop| {
            key(view, "/");
            type_in(view, typed);
        };
        let now = swept(at, prompt, changes, |view| key(view, "esc"));
        (now, swept(at, |_| (), changes, |_| ()))
    });
}

/// The last character is a key, which also clears the message of a
/// reload on the row above the prompt.
#[test]
fn a_character_typed_after_any_new_layouts_goes_on_as_if_they_were_made_first() {
    sweep(|at, changes| {
        let (first, last) = if at.0 == "a.md" {
            ("Part 1", "1")
        } else {
            ("short 4", "9")
        };
        let typed = |view: &mut EventLoop| {
            key(view, "/");
            type_in(view, first);
        };
        let now = swept(at, typed, changes, |view| key(view, last));
        let whole = |view: &mut EventLoop| {
            key(view, "/");
            type_in(view, &format!("{first}{last}"));
        };
        (now, swept(at, |_| (), changes, whole))
    });
}

/// The commands in one request, which the view catches up with once.
fn batch(view: &mut EventLoop, commands: &[(&str, Value)]) {
    let request: Vec<Value> = (0..)
        .zip(commands)
        .map(|(id, (method, params))| {
            json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
        })
        .collect();
    let (reply, answer) = std::sync::mpsc::channel();
    let line = json!(request).to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    view.turn().unwrap();
    let answered: Value = serde_json::from_str(&answer.try_recv().unwrap()).unwrap();
    for response in answered.as_array().unwrap() {
        assert!(response.get("error").is_none(), "{commands:?}: {answered}");
    }
}

#[test]
fn a_reload_and_the_end_of_the_search_in_one_request_do_what_they_do_in_two() {
    let insert = |text: &str| ("prompt.edit", json!({ "action": "insert", "text": text }));
    for (name, text, places) in &fixtures() {
        for &at in places {
            for last in [insert("9"), ("prompt.abort", json!({}))] {
                let typed = |view: &mut EventLoop| {
                    key(view, "/");
                    type_in(view, if at.0 % 2 == 0 { "short 4" } else { "Part " });
                };
                let end = |together: bool| {
                    let last = last.clone();
                    move |view: &mut EventLoop| {
                        let path = path_of(view);
                        let text = std::fs::read_to_string(&path).unwrap();
                        std::fs::write(&path, format!("{}\n{text}", "above ".repeat(20))).unwrap();
                        let reload = ("doc.reload", json!({ "path": path }));
                        if together {
                            batch(view, &[reload, last.clone()]);
                        } else {
                            batch(view, &[reload]);
                            batch(view, &[last.clone()]);
                        }
                    }
                };
                let wanted = swept((name, text, at), typed, "", end(false));
                let now = swept((name, text, at), typed, "", end(true));
                assert_eq!(now, wanted, "{name} {at:?} {last:?}");
            }
        }
    }
}
