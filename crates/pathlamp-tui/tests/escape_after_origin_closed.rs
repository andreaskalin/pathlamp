//! Escape from the command prompt and the finders after a script closed
//! the document the prompt was opened in (story escape-after-origin-closed,
//! P106 in `docs/decisions.md`): it leaves the prompt and nothing more.
//! While that document is open, or open again, Escape goes back to where
//! the prompt was opened.
//!
//! The viewer is 80 columns by 15 rows. The history is `f1.txt` ..
//! `f5.txt` of sixty lines, oldest first, each left with its cursor on
//! line `10 * n`; the session is at the last. `g.txt` is a sixth file
//! that is in no history entry. The directory has a `.git` directory, so
//! that it is a project for the file finder.

mod no_watch;

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

struct Fixture {
    view: EventLoop,
    dir: PathBuf,
    paths: Vec<PathBuf>,
    other: PathBuf,
    _tmp: tempfile::TempDir,
}

/// The directory and its files, and the viewer on `f1.txt`, with an
/// empty history.
fn opened() -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-origin-closed-")
        .tempdir()
        .unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let text: String = (1..=60).map(|n| format!("row {n}\n")).collect();
    let paths: Vec<PathBuf> = (1..=5)
        .map(|n| {
            let path = dir.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path
        })
        .collect();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let other = dir.join("g.txt");
    std::fs::write(&other, &text).unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 80,
        height: 15,
    };
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(paths[0].to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        dir,
        paths,
        other,
        _tmp: tmp,
    }
}

/// [`opened`], with the history of the five files.
fn viewing() -> Fixture {
    let mut f = opened();
    for (n, path) in f.paths.iter().enumerate() {
        let line = 10 * (n + 1);
        if n > 0 {
            ok(&mut f.view, "nav.goto", json!({"path": path, "line": line}));
        }
        ok(
            &mut f.view,
            "nav.update",
            json!({"line": line, "top_line": line - 1}),
        );
    }
    f
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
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
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

/// The top rows of the screen, above where a finder lists its
/// candidates.
fn top_rows(view: &mut EventLoop) -> Vec<String> {
    let lines = ok(view, "view.render", json!({}))["lines"].clone();
    let mut rows: Vec<String> = serde_json::from_value(lines).unwrap();
    rows.truncate(8);
    rows
}

/// The whole screen.
fn screen(view: &mut EventLoop) -> Value {
    ok(view, "view.render", json!({}))["lines"].clone()
}

/// The path and line the session is at.
fn shown(view: &mut EventLoop) -> (String, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn at(path: &Path, line: u64) -> (String, u64) {
    (path.to_str().unwrap().to_owned(), line)
}

/// The entries of the history as (path, line), and the index it is at.
fn history(view: &mut EventLoop) -> (Vec<(String, u64)>, u64) {
    let list = ok(view, "nav.history", json!({}));
    let entries = list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["location"]["path"].as_str().unwrap().to_owned(),
                e["location"]["pos"]["line"].as_u64().unwrap(),
            )
        })
        .collect();
    (entries, list["index"].as_u64().unwrap())
}

fn open_paths(view: &mut EventLoop) -> Vec<String> {
    ok(view, "doc.list", json!({}))["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_owned())
        .collect()
}

fn current_path(view: &mut EventLoop) -> String {
    ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Presses Escape and checks that nothing but the prompt went: the
/// place, the text shown, the open documents and the history.
fn escape_stays(view: &mut EventLoop, context: &str) {
    let place = shown(view);
    let rows = top_rows(view);
    let documents = open_paths(view);
    let entries = history(view);

    ok(view, "prompt.abort", json!({}));

    assert_eq!(shown(view), place, "{context}: the place shown stays");
    assert_eq!(top_rows(view), rows, "{context}: the text shown stays");
    assert_eq!(open_paths(view), documents, "{context}: nothing opened");
    assert_eq!(
        history(view),
        entries,
        "{context}: the history is as it was"
    );
    let again = dispatch(view, "prompt.abort", json!({}));
    assert!(again.is_err(), "{context}: the prompt is closed: {again:?}");
}

// The file the prompt was opened in was closed.

fn closed(kind: &str) {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "prompt.open", json!({"kind": kind}));
    ok(view, "doc.close", json!({"path": f.paths[4]}));

    escape_stays(view, kind);

    // The entry of `f5` stays (P103), and Back gets to it from a place
    // jumped to from here.
    ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
    ok(view, "nav.back", json!({}));
    ok(view, "nav.back", json!({}));
    assert_eq!(shown(view), at(&f.paths[4], 50), "{kind}: Back opens f5");
}

fn closed_then_a_jump(kind: &str) {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "prompt.open", json!({"kind": kind}));
    ok(view, "doc.close", json!({"path": f.paths[4]}));
    let left = shown(view);
    ok(view, "nav.goto", json!({"path": f.other, "line": 3}));

    escape_stays(view, kind);

    assert_eq!(shown(view), at(&f.other, 3), "{kind}");
    ok(view, "nav.back", json!({}));
    assert_eq!(shown(view), left, "{kind}: the place the script left");
    ok(view, "nav.back", json!({}));
    assert_eq!(shown(view), at(&f.paths[4], 50), "{kind}: Back opens f5");
}

fn closed_then_back(kind: &str) {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "prompt.open", json!({"kind": kind}));
    ok(view, "doc.close", json!({"path": f.paths[4]}));
    ok(view, "nav.back", json!({}));
    assert_eq!(shown(view), at(&f.paths[3], 40), "{kind}");

    escape_stays(view, kind);
}

/// The history is at the entry of the closed `f2.txt` and `f1.txt` is
/// shown; the prompt is opened there, a script jumps to `g.txt` and
/// closes `f1.txt`.
fn closed_with_the_history_at_another_closed_file(kind: &str) {
    let mut f = viewing();
    let view = &mut f.view;
    for path in [&f.paths[4], &f.paths[3], &f.paths[2]] {
        ok(view, "doc.close", json!({"path": path}));
    }
    ok(view, "nav.jump", json!({"index": 1}));
    ok(view, "doc.close", json!({"path": f.paths[1]}));
    assert_eq!(shown(view), at(&f.paths[0], 1), "{kind}");
    ok(view, "prompt.open", json!({"kind": kind}));
    ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
    ok(view, "doc.close", json!({"path": f.paths[0]}));

    escape_stays(view, kind);
}

// The file is open.

fn still_open(kind: &str) {
    let mut f = viewing();
    let view = &mut f.view;
    let rows = top_rows(view);
    ok(view, "prompt.open", json!({"kind": kind}));
    ok(view, "doc.close", json!({"path": f.paths[1]}));
    ok(view, "view.scroll", json!({"count": -5, "unit": "line"}));
    assert_ne!(top_rows(view), rows, "{kind}: it scrolled");

    ok(view, "prompt.abort", json!({}));

    assert_eq!(shown(view), at(&f.paths[4], 50), "{kind}");
    assert_eq!(top_rows(view), rows, "{kind}: the view as it was");
}

fn still_open_after_a_jump(kind: &str) {
    let mut f = viewing();
    let view = &mut f.view;
    let rows = top_rows(view);
    ok(view, "prompt.open", json!({"kind": kind}));
    ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
    let entries = history(view).0;

    ok(view, "prompt.abort", json!({}));

    assert_eq!(shown(view), at(&f.paths[4], 50), "{kind}");
    assert_eq!(top_rows(view), rows, "{kind}");
    assert_eq!(history(view), (entries, 4), "{kind}: none added or lost");
}

fn closed_and_opened_again(kind: &str) {
    for then_jump in [false, true] {
        let context = format!("{kind}, then a jump: {then_jump}");
        let mut f = viewing();
        let view = &mut f.view;
        ok(view, "prompt.open", json!({"kind": kind}));
        ok(view, "doc.close", json!({"path": f.paths[4]}));
        ok(view, "doc.open", json!({"path": f.paths[4]}));
        assert_eq!(current_path(view), f.paths[4].to_str().unwrap());
        if then_jump {
            ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
        }
        let entries = history(view).0;

        ok(view, "prompt.abort", json!({}));

        assert_eq!(shown(view), at(&f.paths[4], 50), "{context}");
        assert_eq!(history(view).0, entries, "{context}");
    }
}

// The file was the only document.

/// Closes `f1.txt`, the only document, under the prompt, and presses
/// Escape: the viewer goes on showing no document.
fn escape_with_nothing_open(view: &mut EventLoop, f1: &Path, context: &str) {
    ok(view, "doc.close", json!({"path": f1}));
    assert_eq!(open_paths(view), Vec::<String>::new(), "{context}");
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let rows = top_rows(view);
    let entries = ok(view, "nav.history", json!({}));

    ok(view, "prompt.abort", json!({}));

    assert_eq!(open_paths(view), Vec::<String>::new(), "{context}");
    let after = ok(view, "session.info", json!({}))["location"].clone();
    assert_eq!(after, location, "{context}");
    assert_eq!(top_rows(view), rows, "{context}");
    assert_eq!(ok(view, "nav.history", json!({})), entries, "{context}");
}

fn closed_the_only_document(kind: &str) {
    let mut f = opened();
    let view = &mut f.view;
    ok(view, "nav.goto", json!({"path": f.paths[0], "line": 30}));
    ok(view, "prompt.open", json!({"kind": kind}));

    escape_with_nothing_open(view, &f.paths[0], kind);
}

fn closed_the_only_document_with_no_history(kind: &str) {
    let mut f = opened();
    let view = &mut f.view;
    ok(view, "prompt.open", json!({"kind": kind}));

    escape_with_nothing_open(view, &f.paths[0], kind);
}

// A document that is no file.

/// A directory keeps its entries as a file does (P103), and is not
/// listed again by Escape.
fn closed_directory(kind: &str) {
    for then_jump in [false, true] {
        let context = format!("{kind}, then a jump: {then_jump}");
        let mut f = viewing();
        let view = &mut f.view;
        ok(view, "dir.open", json!({"path": f.dir}));
        let listing = current_path(view);
        let opened_at = shown(view);
        ok(view, "prompt.open", json!({"kind": kind}));
        ok(view, "doc.close", json!({"path": listing}));
        if then_jump {
            ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
        }

        escape_stays(view, &context);

        assert!(history(view).0.contains(&opened_at), "{context}");
    }
}

/// Opens the help or a results list of `f4.txt`; returns its path.
fn derived(f: &mut Fixture, document: &str) -> String {
    match document {
        "help" => ok(&mut f.view, "help.open", json!({})),
        _ => ok(
            &mut f.view,
            "search.filter_lines",
            json!({"path": f.paths[3], "pattern": "row"}),
        ),
    };
    current_path(&mut f.view)
}

/// The help and a results list leave the history when closed (P103):
/// Escape stays where the close, or the script after it, went.
fn closed_derived_document(kind: &str) {
    for document in ["help", "results"] {
        for then_jump in [false, true] {
            let context = format!("{kind} over {document}, then a jump: {then_jump}");
            let mut f = viewing();
            let id = derived(&mut f, document);
            let view = &mut f.view;
            ok(view, "prompt.open", json!({"kind": kind}));
            ok(view, "doc.close", json!({"path": id}));
            if then_jump {
                ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
            }

            escape_stays(view, &context);
        }
    }
}

/// A results list filtered again is the same document, still open:
/// Escape goes to the entry the prompt was opened at, which is within the
/// new list.
fn replaced_results_list(kind: &str) {
    let mut f = viewing();
    let id = derived(&mut f, "results");
    let view = &mut f.view;
    ok(view, "nav.update", json!({"line": 50}));
    ok(view, "prompt.open", json!({"kind": kind}));
    ok(
        view,
        "search.filter_lines",
        json!({"path": f.paths[3], "pattern": "row 7"}),
    );
    assert_eq!(current_path(view), id, "{kind}: the same list");

    ok(view, "prompt.abort", json!({}));

    assert_eq!(shown(view), (id, 1), "{kind}");
}

macro_rules! for_the_prompt {
    ($module:ident, $kind:literal) => {
        mod $module {
            #[test]
            fn escape_after_the_file_was_closed_stays() {
                super::closed($kind);
            }

            #[test]
            fn escape_after_the_file_was_closed_and_a_script_jumped_stays() {
                super::closed_then_a_jump($kind);
            }

            #[test]
            fn escape_after_the_file_was_closed_and_a_script_went_back_stays() {
                super::closed_then_back($kind);
            }

            #[test]
            fn escape_after_a_close_with_the_history_at_another_closed_file_stays() {
                super::closed_with_the_history_at_another_closed_file($kind);
            }

            #[test]
            fn escape_with_the_file_open_goes_back_where_it_was_opened() {
                super::still_open($kind);
            }

            #[test]
            fn escape_with_the_file_open_goes_back_after_a_script_jump() {
                super::still_open_after_a_jump($kind);
            }

            #[test]
            fn escape_goes_back_to_a_file_closed_and_opened_again() {
                super::closed_and_opened_again($kind);
            }

            #[test]
            fn escape_after_the_only_document_was_closed_opens_nothing() {
                super::closed_the_only_document($kind);
            }

            #[test]
            fn escape_after_the_only_document_was_closed_with_no_history_opens_nothing() {
                super::closed_the_only_document_with_no_history($kind);
            }

            #[test]
            fn escape_after_the_directory_was_closed_stays() {
                super::closed_directory($kind);
            }

            #[test]
            fn escape_after_the_help_or_a_results_list_was_closed_stays() {
                super::closed_derived_document($kind);
            }

            #[test]
            fn escape_after_a_results_list_was_replaced_goes_back_into_it() {
                super::replaced_results_list($kind);
            }
        }
    };
}

for_the_prompt!(command_prompt, "command");
for_the_prompt!(file_finder, "files");
for_the_prompt!(heading_finder, "headings");

/// The search prompt has its own way back (`search.abort`), which goes
/// only to a document that is shown.
#[test]
fn escape_from_the_search_prompt_after_the_file_was_closed_stays() {
    for then_jump in [false, true] {
        let context = format!("search, then a jump: {then_jump}");
        let mut f = viewing();
        let view = &mut f.view;
        ok(view, "prompt.open", json!({"kind": "search"}));
        ok(
            view,
            "prompt.edit",
            json!({"action": "insert", "text": "row 55"}),
        );
        ok(view, "doc.close", json!({"path": f.paths[4]}));
        if then_jump {
            ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
        }
        let before = (shown(view), open_paths(view), history(view));

        ok(view, "prompt.abort", json!({}));

        let after = (shown(view), open_paths(view), history(view));
        assert_eq!(after, before, "{context}");
        assert!(!screen(view).to_string().contains("f5.txt"), "{context}");
    }
}
