//! `pane.filter` and `pane.find` on the virtual client, for the
//! directory, table of contents and history panes.
//!
//! The viewer is 80 columns by 15 rows; a pane takes the first 32
//! columns, 31 of them for entries, below its title row.

mod no_watch;

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const DOC: &str = "\
# Plan

intro

## Risks

risk text

### Risk register

register text

## Schedule

dates

# Appendix

## RISK log

log text
";

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn scratch(what: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-tui-pane-filter-{what}-"))
        .tempdir()
        .unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    (tmp, dir)
}

fn start(path: &Path) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 80,
        height: 15,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

/// A markdown document with a few headings.
fn toc_view() -> (EventLoop, tempfile::TempDir) {
    let (tmp, dir) = scratch("toc");
    let path = dir.join("plan.md");
    std::fs::write(&path, DOC).unwrap();
    (start(&path), tmp)
}

/// A directory with `alpha/`, `archive/`, `beta/`, `a.md`, `b.md`,
/// `notes.txt`, viewing `a.md`.
fn dir_view() -> (EventLoop, PathBuf, tempfile::TempDir) {
    let (tmp, root) = scratch("dir");
    for dir in ["alpha", "archive", "beta"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join("x.md"), "# x\n").unwrap();
    }
    for file in ["a.md", "b.md", "notes.txt"] {
        std::fs::write(root.join(file), "text\n").unwrap();
    }
    (start(&root.join("a.md")), root, tmp)
}

/// Five files `f1.txt` .. `f5.txt` in the history, the session at the
/// last; the names `f1` .. `f5` all contain `f`, `f2` and `f4` contain
/// `2` and `4`.
fn history_view() -> (EventLoop, tempfile::TempDir) {
    let (tmp, root) = scratch("history");
    let paths: Vec<PathBuf> = ["f1.txt", "g2.txt", "f3.txt", "g4.txt", "f5.txt"]
        .iter()
        .map(|name| {
            let path = root.join(name);
            std::fs::write(&path, "text\n").unwrap();
            path
        })
        .collect();
    let mut view = start(&paths[0]);
    for path in &paths[1..] {
        ok(&mut view, "nav.goto", json!({"path": path}));
    }
    (view, tmp)
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The pane's entries: its 31 columns below the title, trimmed, empty
/// rows left out.
fn entries(view: &mut EventLoop) -> Vec<String> {
    screen(view)
        .iter()
        .skip(2)
        .take(12)
        .map(|row| row.chars().take(31).collect::<String>().trim().to_owned())
        .filter(|row| !row.is_empty())
        .collect()
}

/// The dir pane's entries as [`entries`] reads them, without the
/// marker (which moves with the cursor) and the fold arrows.
fn dir_entries(view: &mut EventLoop) -> Vec<String> {
    entries(view)
        .iter()
        .map(|row| {
            row.trim_start_matches(['>', ' ', '▼', '▶'])
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn open(view: &mut EventLoop, name: &str) {
    ok(view, "pane.open", json!({"name": name}));
}

fn error_of(result: Result<Value, Value>) -> (i64, String) {
    let error = result.unwrap_err();
    (error["code"].as_i64().unwrap(), error.to_string())
}

#[test]
fn filtering_the_dir_pane_calls_dir_filter_and_narrows_the_listing() {
    let (mut view, _, _tmp) = dir_view();
    open(&mut view, "dir");
    let whole = entries(&mut view);
    assert!(whole.len() >= 6, "{whole:?}");
    ok(&mut view, "pane.filter", json!({"text": "ar"}));
    let narrowed = entries(&mut view);
    assert!(
        narrowed.iter().any(|e| e.contains("archive")),
        "{narrowed:?}"
    );
    assert!(!narrowed.iter().any(|e| e.contains("beta")), "{narrowed:?}");
    assert!(narrowed.len() < whole.len());
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(entries(&mut view), whole);
}

#[test]
fn filtering_the_dir_pane_leaves_fs_list_alone() {
    let (mut view, root, _tmp) = dir_view();
    open(&mut view, "dir");
    let path = root.to_str().unwrap();
    let before = ok(&mut view, "fs.list", json!({"path": path}));
    ok(&mut view, "pane.filter", json!({"text": "ar"}));
    assert_eq!(ok(&mut view, "fs.list", json!({"path": path})), before);
}

#[test]
fn the_dir_pane_must_have_focus_for_filter_and_find() {
    let (mut view, _, _tmp) = dir_view();
    open(&mut view, "dir");
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    for (method, params) in [
        ("pane.filter", json!({"name": "dir", "text": "ar"})),
        (
            "pane.find",
            json!({"name": "dir", "text": "ar", "direction": "next"}),
        ),
    ] {
        let (code, text) = error_of(dispatch(&mut view, method, params));
        assert_eq!(code, 1002, "{method}");
        assert!(text.contains("pane.not_current"), "{text}");
    }
}

#[test]
fn finding_in_the_dir_pane_moves_the_cursor_and_keeps_the_list_whole() {
    let (mut view, _, _tmp) = dir_view();
    open(&mut view, "dir");
    let whole = dir_entries(&mut view);
    let cursor = ok(&mut view, "view.cursor", json!({}));
    let found = ok(
        &mut view,
        "pane.find",
        json!({"text": "archive", "direction": "next"}),
    );
    assert!(found["location"]["pos"]["line"].is_u64(), "{found}");
    assert_ne!(ok(&mut view, "view.cursor", json!({})), cursor);
    assert_eq!(dir_entries(&mut view), whole);
}

#[test]
fn filtering_the_toc_keeps_the_headings_containing_the_text_ignoring_case() {
    let (mut view, _tmp) = toc_view();
    open(&mut view, "toc");
    ok(&mut view, "pane.filter", json!({"text": "risk"}));
    let shown = entries(&mut view);
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown.iter().any(|e| e.ends_with("Risks")));
    assert!(shown.iter().any(|e| e.ends_with("Risk register")));
    assert!(shown.iter().any(|e| e.ends_with("RISK log")));
}

#[test]
fn clearing_the_toc_filter_restores_the_render_and_doc_outline_never_changed() {
    let (mut view, _tmp) = toc_view();
    open(&mut view, "toc");
    let before = screen(&mut view);
    let outline = ok(&mut view, "doc.outline", json!({}));
    ok(&mut view, "pane.filter", json!({"text": "risk"}));
    assert_ne!(screen(&mut view), before);
    assert_eq!(ok(&mut view, "doc.outline", json!({})), outline);
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(screen(&mut view), before);
}

#[test]
fn the_toc_selection_is_the_nearest_visible_heading_before_the_cursor() {
    let (mut view, _tmp) = toc_view();
    open(&mut view, "toc");
    // Under `## Schedule`, which the filter hides.
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 14}),
    );
    ok(&mut view, "pane.filter", json!({"text": "risk"}));
    let marked: Vec<String> = entries(&mut view)
        .into_iter()
        .filter(|e| e.starts_with('>'))
        .collect();
    assert_eq!(marked.len(), 1, "{marked:?}");
    assert!(marked[0].ends_with("Risk register"), "{marked:?}");
}

#[test]
fn finding_in_the_toc_moves_the_document_to_the_heading_and_wraps() {
    let (mut view, _tmp) = toc_view();
    open(&mut view, "toc");
    let whole = entries(&mut view);
    let line = |view: &mut EventLoop| ok(view, "view.cursor", json!({}))["line"].as_u64().unwrap();
    ok(
        &mut view,
        "pane.find",
        json!({"text": "risk", "direction": "next"}),
    );
    assert_eq!(line(&mut view), 5);
    ok(
        &mut view,
        "pane.find",
        json!({"text": "risk", "direction": "next"}),
    );
    assert_eq!(line(&mut view), 9);
    ok(
        &mut view,
        "pane.find",
        json!({"text": "risk", "direction": "next"}),
    );
    assert_eq!(line(&mut view), 19);
    ok(
        &mut view,
        "pane.find",
        json!({"text": "risk", "direction": "next"}),
    );
    assert_eq!(line(&mut view), 5);
    ok(
        &mut view,
        "pane.find",
        json!({"text": "risk", "direction": "prev"}),
    );
    assert_eq!(line(&mut view), 19);
    // The list stays whole; only the selection marker moved.
    let unmarked = |rows: Vec<String>| -> Vec<String> {
        rows.iter().map(|r| r.chars().skip(1).collect()).collect()
    };
    assert_eq!(unmarked(entries(&mut view)).len(), whole.len());
}

#[test]
fn finding_nothing_is_a_no_match_error() {
    let (mut view, _tmp) = toc_view();
    open(&mut view, "toc");
    let (code, text) = error_of(dispatch(
        &mut view,
        "pane.find",
        json!({"text": "zzz", "direction": "next"}),
    ));
    assert_eq!(code, 1002);
    assert!(text.contains("pane.no_match"), "{text}");
}

#[test]
fn fuzzy_filtering_the_toc_lists_the_headings_text_fuzzy_keeps_in_document_order() {
    let (mut view, _tmp) = toc_view();
    open(&mut view, "toc");
    let whole = entries(&mut view);
    ok(&mut view, "pane.filter", json!({"text": "rsk"}));
    assert!(entries(&mut view).is_empty());
    ok(
        &mut view,
        "pane.filter",
        json!({"text": "rsk", "mode": "fuzzy"}),
    );
    let shown = entries(&mut view);
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown[0].ends_with("Risks"), "{shown:?}");
    assert!(shown[1].ends_with("Risk register"), "{shown:?}");
    assert!(shown[2].ends_with("RISK log"), "{shown:?}");
    // Smart case: an upper-case letter makes the whole text exact.
    ok(
        &mut view,
        "pane.filter",
        json!({"text": "RSK", "mode": "fuzzy"}),
    );
    let shown = entries(&mut view);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].ends_with("RISK log"), "{shown:?}");
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(entries(&mut view), whole);
}

#[test]
fn a_fuzzy_toc_filter_gives_way_to_a_substring_one() {
    let (mut view, _tmp) = toc_view();
    open(&mut view, "toc");
    ok(
        &mut view,
        "pane.filter",
        json!({"text": "rsk", "mode": "fuzzy"}),
    );
    ok(&mut view, "pane.filter", json!({"text": "plan"}));
    let shown = entries(&mut view);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].ends_with("Plan"), "{shown:?}");
}

#[test]
fn fuzzy_filtering_the_history_keeps_the_rows_text_fuzzy_keeps() {
    let (mut view, _tmp) = history_view();
    open(&mut view, "history");
    let whole = entries(&mut view);
    ok(&mut view, "pane.filter", json!({"text": "2t"}));
    assert!(entries(&mut view).is_empty());
    ok(
        &mut view,
        "pane.filter",
        json!({"text": "2t", "mode": "fuzzy"}),
    );
    assert_eq!(entries(&mut view), ["g2.txt:1"]);
    ok(
        &mut view,
        "pane.filter",
        json!({"text": "gt", "mode": "fuzzy"}),
    );
    assert_eq!(entries(&mut view), ["g2.txt:1", "g4.txt:1"]);
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(entries(&mut view), whole);
}

#[test]
fn fuzzy_filtering_the_dir_pane_narrows_the_directory_as_dir_filter_does() {
    let (mut view, _, _tmp) = dir_view();
    open(&mut view, "dir");
    let whole = entries(&mut view);
    ok(&mut view, "pane.filter", json!({"text": "arv"}));
    assert!(entries(&mut view).is_empty());
    ok(
        &mut view,
        "pane.filter",
        json!({"text": "arv", "mode": "fuzzy"}),
    );
    let narrowed = entries(&mut view);
    assert_eq!(narrowed.len(), 1, "{narrowed:?}");
    assert!(narrowed[0].contains("archive"), "{narrowed:?}");
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(entries(&mut view), whole);
}

#[test]
fn fuzzy_filtering_the_dir_pane_needs_focus_as_substring_does() {
    let (mut view, _, _tmp) = dir_view();
    open(&mut view, "dir");
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    let (code, text) = error_of(dispatch(
        &mut view,
        "pane.filter",
        json!({"name": "dir", "text": "arv", "mode": "fuzzy"}),
    ));
    assert_eq!(code, 1002);
    assert!(text.contains("pane.not_current"), "{text}");
}

#[test]
fn the_pane_defaults_to_the_focused_one_and_the_errors_are_the_pane_ones() {
    let (mut view, _tmp) = toc_view();
    let (code, text) = error_of(dispatch(&mut view, "pane.filter", json!({"text": "a"})));
    assert_eq!(code, 1002);
    assert!(text.contains("pane.no_focus"), "{text}");
    let (code, text) = error_of(dispatch(
        &mut view,
        "pane.find",
        json!({"text": "a", "direction": "next"}),
    ));
    assert_eq!(code, 1002);
    assert!(text.contains("pane.no_focus"), "{text}");
    let (code, text) = error_of(dispatch(
        &mut view,
        "pane.filter",
        json!({"text": "a", "name": "toc"}),
    ));
    assert_eq!(code, -32602);
    assert!(text.contains("pane.not_open"), "{text}");
    open(&mut view, "results");
    let (code, text) = error_of(dispatch(&mut view, "pane.filter", json!({"text": "a"})));
    assert_eq!(code, 1002);
    assert!(text.contains("pane.no_list"), "{text}");
}

#[test]
fn filtering_the_history_narrows_the_rows_and_snaps_the_cursor() {
    let (mut view, _tmp) = history_view();
    open(&mut view, "history");
    let whole = entries(&mut view);
    assert_eq!(whole.len(), 5, "{whole:?}");
    ok(&mut view, "pane.filter", json!({"text": "G"}));
    assert_eq!(entries(&mut view), ["g2.txt:1", "g4.txt:1"]);
    // The cursor was on the last entry (f5), so it snaps to g4.
    assert_eq!(
        ok(&mut view, "pane.move", json!({"direction": "next"}))["index"],
        3
    );
    assert_eq!(
        ok(&mut view, "pane.move", json!({"direction": "prev"}))["index"],
        1
    );
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(entries(&mut view), whole);
}

#[test]
fn clearing_the_history_filter_puts_the_cursor_back_on_the_entry_it_was_on() {
    let (mut view, _tmp) = history_view();
    open(&mut view, "history");
    ok(&mut view, "pane.move", json!({"index": 2}));
    ok(&mut view, "pane.filter", json!({"text": "g"}));
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(
        ok(
            &mut view,
            "pane.move",
            json!({"direction": "next", "count": 0})
        )["index"],
        2
    );
}

#[test]
fn finding_in_the_history_moves_the_cursor_and_leaves_the_list_whole() {
    let (mut view, _tmp) = history_view();
    open(&mut view, "history");
    let whole = entries(&mut view);
    let found = ok(
        &mut view,
        "pane.find",
        json!({"text": "g", "direction": "next"}),
    );
    assert_eq!(found["index"], 1);
    let found = ok(
        &mut view,
        "pane.find",
        json!({"text": "g", "direction": "prev"}),
    );
    assert_eq!(found["index"], 3);
    assert_eq!(entries(&mut view), whole);
    let (code, text) = error_of(dispatch(
        &mut view,
        "pane.find",
        json!({"text": "zzz", "direction": "next"}),
    ));
    assert_eq!(code, 1002);
    assert!(text.contains("pane.no_match"), "{text}");
}
