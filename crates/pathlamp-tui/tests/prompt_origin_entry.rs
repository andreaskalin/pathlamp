//! Escape from the command prompt and the file finder goes to the entry
//! of the history the prompt was opened at, whatever a script did to the
//! numbers of the entries, or to entries that look the same, meanwhile.

mod no_watch;

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// How many entries the history holds (`pathlamp_nav::CAPACITY`).
const FULL: u64 = 1000;

/// Files `f0.txt` .. `f3.txt` of sixty lines, in a project.
fn files() -> (tempfile::TempDir, Vec<PathBuf>) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-origin-entry-")
        .tempdir()
        .unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir(dir.join(".git")).unwrap();
    let text: String = (1..=60).map(|n| format!("row {n}\n")).collect();
    let paths = (0..4)
        .map(|n| {
            let path = dir.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path
        })
        .collect();
    (tmp, paths)
}

/// The viewer on `path`, after `commands` in its session.
fn viewing(path: &Path, commands: impl Iterator<Item = (&'static str, Value)>) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    for (method, params) in commands {
        session.dispatch(method, params).unwrap();
    }
    let size = Size {
        width: 80,
        height: 15,
    };
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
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
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// The path and line the session is at, and the entry of the history.
fn place(view: &mut EventLoop) -> (Value, Value, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let index = ok(view, "nav.history", json!({}))["index"].as_u64();
    (
        location["path"].clone(),
        location["pos"]["line"].clone(),
        index.unwrap(),
    )
}

#[test]
fn escape_goes_to_the_entry_the_prompt_was_opened_at_not_to_an_older_one_like_it() {
    for kind in ["command", "files"] {
        let (_tmp, paths) = files();
        let mut view = viewing(&paths[0], std::iter::empty());
        let view = &mut view;
        let help = {
            ok(view, "help.open", json!({}));
            ok(view, "doc.info", json!({}))["path"].clone()
        };
        ok(view, "nav.goto", json!({"path": paths[0], "line": 1}));
        ok(view, "nav.back", json!({}));
        ok(view, "nav.forward", json!({}));
        ok(view, "nav.update", json!({"line": 30}));
        ok(view, "prompt.open", json!({"kind": kind}));

        ok(view, "nav.update", json!({"line": 40}));
        ok(view, "nav.goto", json!({"path": paths[1], "line": 5}));
        ok(view, "doc.close", json!({"path": help}));
        ok(view, "prompt.abort", json!({}));

        assert_eq!(place(view), (json!(paths[0]), json!(30), 1), "{kind}");
    }
}

#[test]
fn escape_goes_back_also_when_a_jump_evicted_the_oldest_entry_of_a_full_history() {
    for kind in ["command", "files"] {
        let (_tmp, paths) = files();
        // Neighbours in different files and lines: none are joined.
        let jumps = (1..FULL).map(|n| {
            let path = &paths[usize::try_from(n % 2).unwrap()];
            ("nav.goto", json!({"path": path, "line": 1 + n % 50}))
        });
        let mut view = viewing(&paths[2], jumps);
        let view = &mut view;
        assert_eq!(place(view), (json!(paths[2]), json!(1), FULL - 1));
        ok(view, "prompt.open", json!({"kind": kind}));

        ok(view, "nav.goto", json!({"path": paths[3], "line": 5}));
        ok(view, "prompt.abort", json!({}));

        let opened_at = (json!(paths[2]), json!(1), FULL - 2);
        assert_eq!(place(view), opened_at, "{kind}");
    }
}

/// The viewer on `f0` with an empty history: the entry of `f0` was
/// discarded by a jump from the help, the first entry, to a results list,
/// and both of these were then closed.
fn viewing_with_an_empty_history(paths: &[PathBuf]) -> EventLoop {
    let mut view = viewing(&paths[0], std::iter::once(("help.open", json!({}))));
    ok(&mut view, "nav.back", json!({}));
    let help = ok(&mut view, "doc.info", json!({}))["path"].clone();
    let filter = json!({"path": paths[3], "pattern": "row"});
    ok(&mut view, "search.filter_lines", filter);
    let list = ok(&mut view, "doc.info", json!({}))["path"].clone();
    for path in [list, help] {
        ok(&mut view, "doc.close", json!({"path": path}));
    }
    let entries = ok(&mut view, "nav.history", json!({}))["entries"].clone();
    assert_eq!(entries, json!([]));
    assert_eq!(place(&mut view), (json!(paths[0]), json!(1), 0));
    view
}

#[test]
fn escape_goes_back_after_a_jump_also_when_the_history_was_empty() {
    for kind in ["command", "files"] {
        let (_tmp, paths) = files();
        let mut view = viewing_with_an_empty_history(&paths);
        let view = &mut view;
        ok(view, "prompt.open", json!({"kind": kind}));

        ok(view, "nav.goto", json!({"path": paths[2], "line": 5}));
        ok(view, "prompt.abort", json!({}));

        assert_eq!(place(view), (json!(paths[0]), json!(1), 0), "{kind}");
    }
}

#[test]
fn escape_puts_a_scrolled_view_back_also_when_the_history_is_empty() {
    for kind in ["command", "files"] {
        let (_tmp, paths) = files();
        let mut view = viewing_with_an_empty_history(&paths);
        let view = &mut view;
        let screen = |view: &mut EventLoop| ok(view, "view.render", json!({}))["lines"].clone();
        let before = screen(view);
        ok(view, "prompt.open", json!({"kind": kind}));

        ok(view, "view.scroll", json!({"count": 20, "unit": "line"}));
        assert_ne!(screen(view)[1], before[1], "{kind}: it scrolled");
        ok(view, "prompt.abort", json!({}));

        // The walk for the file names may be told of a moment longer. Not
        // `turn`, which waits for an event when the walk has just ended.
        let started = std::time::Instant::now();
        let mut after = screen(view);
        while after.to_string().contains("walking:") && started.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            after = screen(view);
        }
        assert_eq!(after, before, "{kind}");
    }
}
