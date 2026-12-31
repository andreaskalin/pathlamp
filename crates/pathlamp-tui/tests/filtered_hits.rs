//! A list of hits narrowed with `&` of the less profile, by keys on the
//! virtual client: its entries still open their hits, an empty `&` goes
//! back to the list that was narrowed, and the next and previous result
//! are those the narrowed list shows.
//!
//! The viewer is 60 columns by 12 rows.

#![cfg(unix)]

#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use git_support::Repo;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(20);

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

/// A viewer in the less profile on the file at `path`.
fn viewing(path: &str) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let size = Size {
        width: 60,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "keys.profile", json!({"name": "less"}));
    view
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
    dispatch(view, method, params.clone())
        .unwrap_or_else(|error| panic!("{method} {params}: {error}"))
}

fn key(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys, "wait": true}))
}

/// Turns the loop until the job that `method` starts is done.
fn job(view: &mut EventLoop, method: &str, params: Value) {
    let handle = ok(view, method, params);
    let id = handle["job"].as_str().unwrap().to_owned();
    let give_up = Instant::now() + TIMEOUT;
    loop {
        let status = ok(view, "job.status", json!({ "job": id }));
        if status["state"] != "running" {
            assert_eq!(status["state"], "done", "{method}: {status}");
            return;
        }
        assert!(Instant::now() < give_up, "{method} did not end: {status}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The path of the current document and the line the reader is at.
fn at(view: &mut EventLoop) -> (String, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

/// The lines of the current document.
fn lines(view: &mut EventLoop) -> Vec<String> {
    let text = ok(view, "doc.text", json!({}));
    text["text"]
        .as_str()
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Narrows the current list to the lines that match `pattern`, which is
/// typed as keys, and returns them.
fn narrow(view: &mut EventLoop, pattern: &str) -> Vec<String> {
    let typed: Vec<String> = pattern.chars().map(String::from).collect();
    key(view, &format!("& {} enter", typed.join(" ")));
    let (path, _) = at(view);
    assert!(
        path.starts_with("results:filter_lines:results:"),
        "no narrowed list: {path}"
    );
    lines(view)
}

/// Puts the cursor on the line of the current document that holds `text`
/// for the `nth` time (counted from 0), and returns its number.
fn cursor_on(view: &mut EventLoop, text: &str, nth: usize) -> u64 {
    let listed = lines(view);
    let line = listed
        .iter()
        .enumerate()
        .filter(|(_, line)| line.contains(text))
        .nth(nth)
        .unwrap_or_else(|| panic!("no `{text}` in {listed:#?}"))
        .0
        + 1;
    ok(view, "view.goto", json!({"target": "line", "value": line}));
    ok(view, "view.render", json!({}));
    let cursor = ok(view, "view.cursor", json!({}))["line"].as_u64().unwrap();
    assert_eq!(cursor, line as u64, "the cursor is on the entry");
    cursor
}

/// A project with three files that hold `needle`, two of its lines also
/// `apple`, and two lines that are the same.
fn project() -> (TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-filtered-hits-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir(root.join(".git")).unwrap();
    for (file, text) in [
        ("a.txt", "one\napple needle\ntwo\npear needle\n"),
        ("b.txt", "pear needle\nx\ny\nneedle apple\n"),
        ("start.txt", "nothing here\n"),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    (tmp, root)
}

/// A viewer on the list of a project search for `needle`.
fn searched() -> (EventLoop, TempDir, PathBuf) {
    let (tmp, root) = project();
    let mut view = viewing(root.join("start.txt").to_str().unwrap());
    job(
        &mut view,
        "search.tree",
        json!({"pattern": "needle", "path": root}),
    );
    assert_eq!(at(&mut view).0, "results:search.tree");
    (view, tmp, root)
}

fn file(root: &std::path::Path, name: &str) -> String {
    root.join(name).to_str().unwrap().to_owned()
}

#[test]
fn enter_on_an_entry_of_a_narrowed_search_list_opens_the_hit() {
    let (mut view, _tmp, root) = searched();
    let shown = narrow(&mut view, "apple");
    assert_eq!(shown.len(), 2, "{shown:#?}");
    cursor_on(&mut view, "needle apple", 0);
    key(&mut view, "enter");
    assert_eq!(at(&mut view), (file(&root, "b.txt"), 4));
}

#[test]
fn enter_on_an_entry_of_a_list_narrowed_twice_opens_the_hit() {
    let (mut view, _tmp, root) = searched();
    narrow(&mut view, "apple");
    narrow(&mut view, "needle.a");
    cursor_on(&mut view, "needle apple", 0);
    key(&mut view, "enter");
    assert_eq!(at(&mut view), (file(&root, "b.txt"), 4));
}

/// The two entries `pear needle` are alike: the one the cursor is on is
/// the one that is opened.
#[test]
fn entries_that_are_alike_open_each_its_own_hit() {
    for (nth, name, line) in [(0, "a.txt", 4), (1, "b.txt", 1)] {
        let (mut view, _tmp, root) = searched();
        narrow(&mut view, "pear");
        cursor_on(&mut view, "pear needle", nth);
        key(&mut view, "enter");
        assert_eq!(at(&mut view), (file(&root, name), line));
    }
}

#[test]
fn enter_on_an_entry_of_narrowed_references_opens_the_use() {
    let (_tmp, root) = project();
    std::fs::write(
        root.join("lib.rs"),
        "fn needle_word() {}\n\nfn other() {\n    needle_word(); // apple\n}\n",
    )
    .unwrap();
    let mut view = viewing(&file(&root, "start.txt"));
    job(&mut view, "sym.index", json!({"path": root}));
    ok(&mut view, "sym.references", json!({"name": "needle_word"}));
    let shown = narrow(&mut view, "apple");
    assert_eq!(shown.len(), 1, "{shown:#?}");
    cursor_on(&mut view, "apple", 0);
    key(&mut view, "enter");
    assert_eq!(at(&mut view), (file(&root, "lib.rs"), 4));
}

#[test]
fn enter_on_an_entry_of_a_narrowed_git_status_opens_the_file() {
    let mut repo = Repo::new("filtered-status");
    repo.write("apple.txt", b"one\n");
    repo.write("pear.txt", b"one\n");
    repo.commit("Add fruit");
    repo.write("apple.txt", b"two\n");
    repo.write("pear.txt", b"two\n");
    let mut view = viewing(&repo.path("apple.txt"));
    job(&mut view, "git.status", json!({}));
    assert_eq!(at(&mut view).0, "results:git.status");
    let shown = narrow(&mut view, "pear");
    assert_eq!(shown.len(), 1, "{shown:#?}");
    cursor_on(&mut view, "pear", 0);
    key(&mut view, "enter");
    assert_eq!(at(&mut view).0, repo.path("pear.txt"));
}

#[test]
fn an_empty_filter_line_goes_back_to_the_search_list_at_the_entry() {
    for narrowings in [vec!["pear"], vec!["pear", "needle"]] {
        let (mut view, _tmp, _root) = searched();
        let second = cursor_on(&mut view, "pear needle", 1);
        for pattern in &narrowings {
            narrow(&mut view, pattern);
        }
        cursor_on(&mut view, "pear needle", 1);
        key(&mut view, "& enter");
        assert_eq!(
            at(&mut view),
            ("results:search.tree".to_owned(), second),
            "after {narrowings:?}"
        );
    }
}

/// The line of a file's name has a link too, to the file.
#[test]
fn an_empty_filter_line_on_a_file_name_goes_back_to_it() {
    let (mut view, _tmp, _root) = searched();
    let second = cursor_on(&mut view, "b.txt", 0);
    narrow(&mut view, "txt");
    cursor_on(&mut view, "b.txt", 0);
    key(&mut view, "& enter");
    assert_eq!(at(&mut view), ("results:search.tree".to_owned(), second));
}

/// The match of the search that `view.goto target=result` goes to by
/// `keys`, as the file's name and the line.
fn step(view: &mut EventLoop, root: &std::path::Path, keys: &str) -> (String, u64) {
    key(view, keys);
    let (path, line) = at(view);
    let name = std::path::Path::new(&path).strip_prefix(root);
    let name = name.map_or(path.clone(), |name| name.to_string_lossy().into_owned());
    (name, line)
}

fn hit(name: &str, line: u64) -> (String, u64) {
    (name.to_owned(), line)
}

#[test]
fn the_next_and_previous_result_are_those_the_narrowed_list_shows() {
    let (mut view, _tmp, root) = searched();
    narrow(&mut view, "apple");
    assert_eq!(step(&mut view, &root, "esc n"), hit("a.txt", 2));
    assert_eq!(step(&mut view, &root, "esc n"), hit("b.txt", 4));
    assert_eq!(step(&mut view, &root, "esc n"), hit("b.txt", 4), "the last");
    assert_eq!(step(&mut view, &root, "esc p"), hit("a.txt", 2));
}

#[test]
fn a_hit_opened_from_a_narrowed_list_is_where_the_steps_go_on_from() {
    let (mut view, _tmp, root) = searched();
    narrow(&mut view, "pear");
    cursor_on(&mut view, "pear needle", 0);
    key(&mut view, "enter");
    assert_eq!(step(&mut view, &root, "esc n"), hit("b.txt", 1));
}

#[test]
fn the_whole_list_again_is_stepped_through_whole() {
    let (mut view, _tmp, root) = searched();
    narrow(&mut view, "apple");
    key(&mut view, "& enter");
    assert_eq!(step(&mut view, &root, "esc n"), hit("a.txt", 2));
    assert_eq!(step(&mut view, &root, "esc n"), hit("a.txt", 4));
}

#[test]
fn a_new_search_is_stepped_through_and_not_the_list_narrowed_before() {
    let (mut view, _tmp, root) = searched();
    narrow(&mut view, "apple");
    assert_eq!(step(&mut view, &root, "esc n"), hit("a.txt", 2));
    job(
        &mut view,
        "search.tree",
        json!({"pattern": "pear", "path": root}),
    );
    // The hit gone to is not one of this search's: from before its first.
    assert_eq!(step(&mut view, &root, "esc n"), hit("a.txt", 4));
    assert_eq!(step(&mut view, &root, "esc n"), hit("b.txt", 1));
}

#[test]
fn a_narrowed_list_with_no_match_says_so_and_goes_nowhere() {
    let (mut view, _tmp, _root) = searched();
    narrow(&mut view, "txt");
    let fed = key(&mut view, "esc n");
    // `esc` runs a command of its own first.
    let error = &fed["dispatched"][1]["error"];
    assert_eq!(error["message"], "no match in the narrowed list", "{fed}");
    assert!(at(&mut view).0.starts_with("results:filter_lines:"));
}

/// The list was made anew since it was narrowed, and another file has
/// gained a line that reads as the entry does: the hit is told from it by
/// where it leads.
#[test]
fn an_empty_filter_line_on_a_list_made_anew_goes_to_the_entry_of_the_same_hit() {
    let (mut view, _tmp, root) = searched();
    let shown = narrow(&mut view, "1:.pear");
    assert_eq!(shown.len(), 1, "{shown:#?}");
    std::fs::write(
        root.join("a.txt"),
        "pear needle\napple needle\ntwo\npear needle\n",
    )
    .unwrap();
    job(
        &mut view,
        "search.tree",
        json!({"pattern": "needle", "path": root}),
    );
    ok(&mut view, "nav.back", json!({}));
    assert!(at(&mut view).0.starts_with("results:filter_lines:"));
    cursor_on(&mut view, "pear needle", 0);
    key(&mut view, "& enter");
    let (list, line) = at(&mut view);
    assert_eq!(list, "results:search.tree");
    let listed = lines(&mut view);
    let second = listed
        .iter()
        .enumerate()
        .filter(|(_, text)| **text == shown[0])
        .nth(1)
        .unwrap_or_else(|| panic!("no two alike in {listed:#?}"));
    assert_eq!(line, second.0 as u64 + 1, "{listed:#?}");
}
