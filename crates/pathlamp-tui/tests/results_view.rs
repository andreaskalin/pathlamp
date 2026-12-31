//! The results of a project search on the virtual client: what the
//! status line says while the search runs and once it has finished.
//!
//! The project is a throwaway tree with a `.git` directory:
//! `crates/a/main.rs` matches `fn main` on line 2, `crates/b/main.rs`
//! on lines 1 and 4 (at column 3), and `crates/c/lib.rs`, the file the
//! viewer shows first, not at all. A real search is waited for by its
//! `search.finished` on the bus, turning the loop until it has come,
//! never for a time; what a real search of three files cannot be made
//! to show (a search still running, a cancelled one) is told by events
//! published on the session's bus as the loop would publish them,
//! followed by a turn of the loop.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 80,
    height: 12,
};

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

/// The project, made anew for each test.
fn project() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-results-view-")
        .tempdir()
        .unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    for (file, text) in [
        ("crates/a/main.rs", "// a\nfn main() {}\n"),
        (
            "crates/b/main.rs",
            "fn main() {\n    b();\n}\n  fn main() {}\n",
        ),
        ("crates/c/lib.rs", "pub fn c() {}\n"),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let root = std::fs::canonicalize(root).unwrap();
    (tmp, root)
}

struct Fixture {
    view: EventLoop,
    root: PathBuf,
    finished: Receiver<Published>,
    _tmp: tempfile::TempDir,
}

/// A viewer on `crates/c/lib.rs` of a project of its own.
fn viewing() -> Fixture {
    let (tmp, root) = project();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(
        root.join("crates/c/lib.rs").to_str().unwrap(),
        Glyphs::Unicode,
    )
    .unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        root,
        finished,
        _tmp: tmp,
    }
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

/// The status line: the last row of the screen.
fn status(view: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

impl Fixture {
    /// Starts a project search of the project for `fn main`.
    fn search(&mut self) -> String {
        let handle = ok(
            &mut self.view,
            "search.tree",
            json!({"pattern": "fn main", "path": self.root}),
        );
        handle["job"].as_str().unwrap().to_owned()
    }

    /// Turns the loop until a `search.finished` has been published.
    fn wait_finished(&mut self) -> Published {
        loop {
            if let Ok(event) = self.finished.try_recv() {
                return event;
            }
            self.view.turn().unwrap();
        }
    }

    /// Publishes `name` with `data` on the session's bus, as the loop
    /// publishes a job's events when it collects them, and turns the
    /// loop once, as it turns after collecting them.
    fn publish(&mut self, name: &str, data: Value) {
        self.view.session_mut().registry().bus().publish(name, data);
        ok(&mut self.view, "view.info", json!({}));
    }
}

// The status line.

#[test]
fn a_search_progressed_says_how_many_files_and_matches_so_far() {
    let mut fixture = viewing();
    fixture.publish(
        "search.progressed",
        json!({"job": "j90", "progress": {"files": 12, "matches": 40, "batch": []}}),
    );
    let line = status(&mut fixture.view);
    assert!(
        line.contains("searching: 12 files, 40 matches"),
        "status line: {line:?}"
    );
}

#[test]
fn a_finished_search_says_how_many_matches_in_how_many_files() {
    let mut fixture = viewing();
    fixture.search();
    fixture.wait_finished();
    let line = status(&mut fixture.view);
    assert!(
        line.contains("3 matches in 2 files"),
        "status line: {line:?}"
    );
}

#[test]
fn a_capped_search_says_where_it_stopped() {
    let mut fixture = viewing();
    ok(
        &mut fixture.view,
        "config.set",
        json!({"name": "search.result_cap", "value": 2}),
    );
    fixture.search();
    let event = fixture.wait_finished();
    assert_eq!(event.data["result"]["capped"], true, "{:?}", event.data);
    let line = status(&mut fixture.view);
    assert!(
        line.contains("capped at 2 matches"),
        "status line: {line:?}"
    );
}

#[test]
fn a_cancelled_search_says_so() {
    let mut fixture = viewing();
    fixture.publish(
        "search.progressed",
        json!({"job": "j90", "progress": {"files": 1, "matches": 2, "batch": []}}),
    );
    status(&mut fixture.view);
    fixture.publish(
        "search.finished",
        json!({"job": "j90", "command": "search.tree", "state": "cancelled"}),
    );
    let line = status(&mut fixture.view);
    assert!(line.contains("search cancelled"), "status line: {line:?}");
}

#[test]
fn the_events_of_a_file_name_search_say_nothing() {
    let mut fixture = viewing();
    fixture.publish(
        "search.progressed",
        json!({"job": "j91", "progress": {"files": 3, "batch": ["a.rs"]}}),
    );
    fixture.publish(
        "search.finished",
        json!({"job": "j91", "command": "search.files", "state": "cancelled"}),
    );
    let line = status(&mut fixture.view);
    assert!(
        !line.contains("search") && !line.contains("files"),
        "status line: {line:?}"
    );
}

#[test]
fn the_message_gives_way_to_a_later_one() {
    let mut fixture = viewing();
    fixture.search();
    fixture.wait_finished();
    assert!(status(&mut fixture.view).contains("3 matches in 2 files"));
    // A key that runs a command, which succeeds, as a key of the reader.
    fixture
        .view
        .sender()
        .send(Event::Key(pathlamp_keymap::parse("j").unwrap()))
        .unwrap();
    let line = status(&mut fixture.view);
    assert!(!line.contains("3 matches"), "status line: {line:?}");
}

// Opening a match, and stepping from one to the next.

/// The viewer with the results of a finished search of the project
/// current, the cursor on its first line.
fn searched() -> Fixture {
    let mut fixture = viewing();
    fixture.search();
    fixture.wait_finished();
    ok(&mut fixture.view, "view.info", json!({}));
    fixture
}

fn current(view: &mut EventLoop) -> String {
    ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The cursor line and the top layout line of the view.
fn cursor_and_top(view: &mut EventLoop) -> (Value, Value) {
    let info = ok(view, "view.info", json!({}));
    (info["cursor"].clone(), info["top"].clone())
}

/// The path, relative to the project, the line and the column of a
/// location as `nav.follow` and `nav.goto` answer it.
fn place(root: &std::path::Path, location: &Value) -> (String, u64, u64) {
    let path = location["path"].as_str().unwrap();
    let relative = path
        .strip_prefix(&format!("{}/", root.display()))
        .unwrap_or(path);
    (
        relative.to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
        location["pos"]["col"].as_u64().unwrap(),
    )
}

fn history(view: &mut EventLoop) -> (usize, u64) {
    let list = ok(view, "nav.history", json!({}));
    (
        list["entries"].as_array().unwrap().len(),
        list["index"].as_u64().unwrap(),
    )
}

fn step(view: &mut EventLoop, params: Value) -> Result<Value, Value> {
    let mut params = params;
    params["target"] = json!("result");
    dispatch(view, "view.goto", params)
}

impl Fixture {
    /// Focuses the first match link of the results (the second link,
    /// after the line naming its file) and follows it.
    fn follow_first_match(&mut self) -> Value {
        for _ in 0..2 {
            ok(
                &mut self.view,
                "view.goto",
                json!({"target": "link", "direction": "next"}),
            );
        }
        ok(&mut self.view, "view.follow", json!({}))
    }

    fn place(&self, location: &Value) -> (String, u64, u64) {
        place(&self.root, location)
    }
}

fn at(path: &str, line: u64, col: u64) -> (String, u64, u64) {
    (path.to_owned(), line, col)
}

#[test]
fn the_links_of_the_open_results_document_are_listed_by_its_id() {
    let mut fixture = searched();
    ok(
        &mut fixture.view,
        "nav.goto",
        json!({"path": fixture.root.join("crates/c/lib.rs")}),
    );
    let links = ok(
        &mut fixture.view,
        "doc.links",
        json!({"path": "results:search.tree"}),
    );
    let targets: Vec<String> = links["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            let target = link["target"].as_str().unwrap();
            target
                .strip_prefix(&format!("{}/", fixture.root.display()))
                .unwrap_or(target)
                .to_owned()
        })
        .collect();
    assert_eq!(
        targets,
        [
            "crates/a/main.rs",
            "crates/a/main.rs:2:1",
            "crates/b/main.rs",
            "crates/b/main.rs:1:1",
            "crates/b/main.rs:4:3",
        ]
    );
}

#[test]
fn following_a_match_opens_its_file_at_the_line_and_back_returns_to_the_list_as_it_was() {
    let mut fixture = searched();
    let followed = fixture.follow_first_match();
    let before = {
        ok(&mut fixture.view, "nav.back", json!({}));
        let kept = cursor_and_top(&mut fixture.view);
        ok(&mut fixture.view, "nav.forward", json!({}));
        kept
    };
    assert_eq!(
        fixture.place(&followed["location"]),
        at("crates/a/main.rs", 2, 1)
    );
    assert!(current(&mut fixture.view).ends_with("crates/a/main.rs"));
    assert_eq!(cursor_and_top(&mut fixture.view).0, 2);
    ok(&mut fixture.view, "nav.back", json!({}));
    assert_eq!(current(&mut fixture.view), "results:search.tree");
    assert_eq!(cursor_and_top(&mut fixture.view), before);
    assert_eq!(before, (json!(2), json!(0)), "the cursor on the match line");
}

#[test]
fn stepping_to_the_next_result_opens_its_file_without_the_list_in_between() {
    let mut fixture = searched();
    fixture.follow_first_match();
    let (length, index) = history(&mut fixture.view);
    let seen = fixture
        .view
        .session_mut()
        .registry()
        .bus()
        .subscribe_in_process("*");
    let next = step(&mut fixture.view, json!({"direction": "next"})).unwrap();
    assert_eq!(fixture.place(&next), at("crates/b/main.rs", 1, 1));
    assert!(current(&mut fixture.view).ends_with("crates/b/main.rs"));
    assert_eq!(cursor_and_top(&mut fixture.view).0, 1);
    assert_eq!(history(&mut fixture.view), (length + 1, index + 1));
    let events: Vec<Published> = seen.try_iter().collect();
    let of_the_list: Vec<&Published> = events
        .iter()
        .filter(|event| {
            (event.name == "doc.opened" || event.name.starts_with("nav."))
                && event.data.to_string().contains("results:search.tree")
        })
        .collect();
    assert!(of_the_list.is_empty(), "{of_the_list:?}");
    // The one entry gained is the match's file, right after the first's.
    let list = ok(&mut fixture.view, "nav.history", json!({}));
    let entries = list["entries"].as_array().unwrap();
    let path = |entry: &Value| fixture.place(&entry["location"]).0;
    assert_eq!(path(&entries[index as usize]), "crates/a/main.rs");
    assert_eq!(path(&entries[index as usize + 1]), "crates/b/main.rs");
}

#[test]
fn prev_goes_back_count_skips_and_next_at_the_last_match_is_refused() {
    let mut fixture = searched();
    fixture.follow_first_match();
    step(&mut fixture.view, json!({"direction": "next"})).unwrap();
    let prev = step(&mut fixture.view, json!({"direction": "prev"})).unwrap();
    assert_eq!(fixture.place(&prev), at("crates/a/main.rs", 2, 1));
    assert!(current(&mut fixture.view).ends_with("crates/a/main.rs"));
    let skipped = step(&mut fixture.view, json!({"direction": "next", "count": 2})).unwrap();
    assert_eq!(fixture.place(&skipped), at("crates/b/main.rs", 4, 3));
    assert_eq!(cursor_and_top(&mut fixture.view).0, 4);
    let beyond = step(&mut fixture.view, json!({"direction": "next"})).unwrap_err();
    assert_eq!(beyond["code"], 1002, "{beyond}");
    assert_eq!(beyond["data"]["kind"], "view.no_result", "{beyond}");
    assert!(current(&mut fixture.view).ends_with("crates/b/main.rs"));
}

#[test]
fn a_count_of_zero_moves_nothing_and_is_no_error() {
    let mut fixture = viewing();
    let before = cursor_and_top(&mut fixture.view);
    let none = step(&mut fixture.view, json!({"direction": "next", "count": 0}));
    let answer = none.unwrap_or_else(|e| panic!("count=0 with nothing recorded: {e}"));
    assert!(answer["line"].is_u64(), "{answer}");
    assert_eq!(cursor_and_top(&mut fixture.view), before);
    let mut fixture = searched();
    fixture.follow_first_match();
    let before = cursor_and_top(&mut fixture.view);
    let (length, index) = history(&mut fixture.view);
    let held = step(&mut fixture.view, json!({"direction": "prev", "count": 0})).unwrap();
    assert!(held["line"].is_u64(), "{held}");
    assert!(current(&mut fixture.view).ends_with("crates/a/main.rs"));
    assert_eq!(cursor_and_top(&mut fixture.view), before);
    assert_eq!(history(&mut fixture.view), (length, index));
}

#[test]
fn prev_at_the_first_match_is_refused() {
    let mut fixture = searched();
    fixture.follow_first_match();
    let before = step(&mut fixture.view, json!({"direction": "prev"})).unwrap_err();
    assert_eq!(before["code"], 1002, "{before}");
    assert_eq!(before["data"]["kind"], "view.no_result", "{before}");
}

#[test]
fn with_no_project_search_run_there_is_no_result_to_step_to() {
    let mut fixture = viewing();
    let none = step(&mut fixture.view, json!({"direction": "next"})).unwrap_err();
    assert_eq!(none["code"], 1002, "{none}");
    assert_eq!(none["data"]["kind"], "view.no_result", "{none}");
}

#[test]
fn with_no_match_followed_next_is_the_first_and_prev_the_last() {
    let mut fixture = searched();
    let first = step(&mut fixture.view, json!({"direction": "next"})).unwrap();
    assert_eq!(fixture.place(&first), at("crates/a/main.rs", 2, 1));
    let mut fixture = searched();
    let last = step(&mut fixture.view, json!({"direction": "prev"})).unwrap();
    assert_eq!(fixture.place(&last), at("crates/b/main.rs", 4, 3));
}

#[test]
fn a_new_search_forgets_the_match_followed_in_the_last() {
    let mut fixture = searched();
    fixture.follow_first_match();
    ok(
        &mut fixture.view,
        "search.tree",
        json!({"pattern": "b()", "path": fixture.root}),
    );
    fixture.wait_finished();
    let first = step(&mut fixture.view, json!({"direction": "next"})).unwrap();
    assert_eq!(fixture.place(&first), at("crates/b/main.rs", 2, 5));
}

#[test]
fn the_refusal_past_either_end_says_which_end() {
    let mut fixture = searched();
    fixture.follow_first_match();
    let before = step(&mut fixture.view, json!({"direction": "prev"})).unwrap_err();
    let message = before["message"].as_str().unwrap();
    assert!(message.contains("no result before this one"), "{before}");
    step(&mut fixture.view, json!({"direction": "next", "count": 2})).unwrap();
    let after = step(&mut fixture.view, json!({"direction": "next"})).unwrap_err();
    let message = after["message"].as_str().unwrap();
    assert!(message.contains("no result after this one"), "{after}");
    let mut fixture = searched();
    let past = step(&mut fixture.view, json!({"direction": "next", "count": 9})).unwrap_err();
    let message = past["message"].as_str().unwrap();
    assert!(message.contains("no result after this one"), "{past}");
}

#[test]
fn follow_on_a_match_line_of_the_results_opens_the_match() {
    let mut fixture = searched();
    // Line 1 names the file, line 2 is its first match.
    ok(&mut fixture.view, "view.cursor", json!({"line": 2}));
    let followed = ok(&mut fixture.view, "view.follow", json!({}));
    let location = &followed["location"];
    assert_eq!(fixture.place(location), at("crates/a/main.rs", 2, 1));
    assert!(current(&mut fixture.view).ends_with("crates/a/main.rs"));
}

// The keys.

/// The command strings `keys` ran in the profile `name`, their words
/// sorted, since `keys.feed` writes the parameters in an order of its
/// own.
fn ran(view: &mut EventLoop, name: &str, keys: &str) -> Vec<Vec<String>> {
    ok(view, "keys.profile", json!({ "name": name }));
    let fed = ok(view, "keys.feed", json!({ "keys": keys, "wait": true }));
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| words(d["command"].as_str().unwrap()))
        .collect()
}

fn words(command: &str) -> Vec<String> {
    let mut words: Vec<String> = command.split(' ').map(str::to_owned).collect();
    words.sort_unstable();
    words
}

#[test]
fn the_keys_open_the_project_prompt_and_step_through_the_results() {
    for (name, prefix) in [("vi", "g"), ("emacs", "g"), ("less", "esc")] {
        let mut fixture = searched();
        let view = &mut fixture.view;
        // In less a lone `esc` runs at once, before the sequence it begins.
        let after_esc = |command: &str| {
            let first = (name == "less").then(|| words("view.clear_link"));
            first
                .into_iter()
                .chain([words(command)])
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ran(view, name, &format!("{prefix} /")),
            after_esc("prompt.open kind=project"),
            "{name}"
        );
        ok(view, "prompt.abort", json!({}));
        assert_eq!(
            ran(view, name, &format!("{prefix} n")),
            after_esc("view.goto target=result direction=next"),
            "{name}"
        );
        assert!(current(view).ends_with("crates/a/main.rs"), "{name}");
        assert_eq!(
            ran(view, name, &format!("{prefix} p")),
            after_esc("view.goto target=result direction=prev"),
            "{name}"
        );
    }
}

#[test]
fn keys_lint_is_clean_in_the_three_profiles_with_the_new_labels() {
    let mut fixture = viewing();
    for name in ["vi", "emacs", "less"] {
        let report = ok(
            &mut fixture.view,
            "keys.lint",
            json!({ "profiles": [name] }),
        );
        assert_eq!(report["errors"], json!([]), "{name}");
    }
    assert_eq!(
        ok(&mut fixture.view, "keys.lint", json!({}))["errors"],
        json!([])
    );
}
