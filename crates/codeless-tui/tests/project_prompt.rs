//! The project prompt on the virtual client: `prompt.open
//! kind=project`, whose `prompt.accept` starts a project search
//! (`search.tree pattern=<line>`, nothing else), and its own history.
//!
//! The project is a throwaway tree with a `.git` directory:
//! `crates/a/main.rs` matches `fn main` on line 2, `crates/b/main.rs`
//! on lines 1 and 4, and `crates/c/lib.rs`, the file the viewer shows,
//! not at all. The tests wait for `search.finished` on the bus, turning
//! the loop until it has come, never for a time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};

use codeless_core::Session;
use codeless_core::command::{CommandSpec, Error, Event as Published, Layer, Registry, Stability};
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, ViewState, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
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
fn project() -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "codeless-tui-project-prompt-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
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
    std::fs::canonicalize(root).unwrap()
}

struct Fixture {
    view: EventLoop,
    finished: Receiver<Published>,
}

/// A viewer on `crates/c/lib.rs` of a project of its own.
fn viewing() -> Fixture {
    let root = project();
    let session = Session::with_extensions(&[codeless_tui::register]);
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
    Fixture { view, finished }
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

fn current(view: &mut EventLoop) -> String {
    ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The `search.tree` jobs `job.list` knows.
fn search_jobs(view: &mut EventLoop) -> Vec<Value> {
    ok(view, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "search.tree")
        .cloned()
        .collect()
}

/// The rows of the screen.
fn screen(view: &mut EventLoop) -> Vec<String> {
    let lines = ok(view, "view.render", json!({}))["lines"].clone();
    serde_json::from_value(lines).unwrap()
}

impl Fixture {
    /// Turns the loop until a `search.finished` has been published.
    fn wait_finished(&mut self) -> Published {
        loop {
            if let Ok(event) = self.finished.try_recv() {
                return event;
            }
            self.view.turn().unwrap();
        }
    }

    /// Opens the project prompt, types `line` and accepts it.
    fn search(&mut self, line: &str) -> Result<Value, Value> {
        ok(&mut self.view, "prompt.open", json!({"kind": "project"}));
        if !line.is_empty() {
            ok(
                &mut self.view,
                "prompt.edit",
                json!({"action": "insert", "text": line}),
            );
        }
        dispatch(&mut self.view, "prompt.accept", json!({}))
    }
}

#[test]
fn accepting_the_project_prompt_starts_a_project_search_whose_results_are_current_at_once() {
    let mut fixture = viewing();
    fixture.search("fn main").unwrap();
    let jobs = search_jobs(&mut fixture.view);
    assert_eq!(jobs.len(), 1, "one search.tree job: {jobs:?}");
    assert_eq!(current(&mut fixture.view), "results:search.tree");
    let finished = fixture.wait_finished();
    assert_eq!(finished.data["job"], jobs[0]["job"]);
    let rows = screen(&mut fixture.view);
    let listed: Vec<&str> = rows[1..6].iter().map(|row| row.trim_end()).collect();
    assert_eq!(
        listed,
        [
            "crates/a/main.rs",
            "  2: fn main() {}",
            "crates/b/main.rs",
            "  1: fn main() {",
            "  4:   fn main() {}",
        ],
        "{rows:#?}"
    );
}

#[test]
fn accepting_the_project_prompt_answers_the_job_that_job_list_shows() {
    let mut fixture = viewing();
    let answer = fixture.search("fn main").unwrap();
    let jobs = search_jobs(&mut fixture.view);
    assert_eq!(jobs.len(), 1, "one search.tree job: {jobs:?}");
    assert_eq!(answer["job"], jobs[0]["job"], "{answer}");
    assert!(answer["job"].is_string(), "{answer}");
    let finished = fixture.wait_finished();
    assert_eq!(finished.data["job"], answer["job"]);
}

#[test]
fn the_other_prompts_answer_no_job() {
    let mut fixture = viewing();
    ok(&mut fixture.view, "prompt.open", json!({"kind": "command"}));
    ok(
        &mut fixture.view,
        "prompt.edit",
        json!({"action": "insert", "text": "view.info"}),
    );
    let answer = ok(&mut fixture.view, "prompt.accept", json!({}));
    assert!(answer.get("job").is_none(), "{answer}");
    let empty = fixture.search("").unwrap();
    assert!(empty.get("job").is_none(), "{empty}");
}

#[test]
fn the_search_is_of_the_pattern_typed_with_the_defaults() {
    let mut fixture = viewing();
    fixture.search("fn main").unwrap();
    let event = fixture.wait_finished();
    assert_eq!(event.data["command"], "search.tree");
    assert_eq!(event.data["result"]["matches"], 3);
    let history = ok(&mut fixture.view, "search.history", json!({}));
    let newest = &history["entries"][0];
    assert_eq!(newest["pattern"], "fn main", "{history}");
    assert_eq!(newest["mode"], "plain", "{history}");
    assert_eq!(newest["scope"], "subtree", "{history}");
}

#[test]
fn accepting_an_empty_line_closes_the_prompt_and_starts_nothing() {
    let mut fixture = viewing();
    fixture.search("").unwrap();
    assert!(search_jobs(&mut fixture.view).is_empty());
    assert!(current(&mut fixture.view).ends_with("crates/c/lib.rs"));
    let again = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(again["code"], 1002, "the prompt is closed: {again}");
}

#[test]
fn aborting_the_project_prompt_closes_it_and_starts_nothing() {
    let mut fixture = viewing();
    ok(&mut fixture.view, "prompt.open", json!({"kind": "project"}));
    ok(
        &mut fixture.view,
        "prompt.edit",
        json!({"action": "insert", "text": "fn main"}),
    );
    ok(&mut fixture.view, "prompt.abort", json!({}));
    assert!(search_jobs(&mut fixture.view).is_empty());
    assert!(current(&mut fixture.view).ends_with("crates/c/lib.rs"));
    let again = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(again["code"], 1002, "the prompt is closed: {again}");
}

#[test]
fn the_project_prompt_is_drawn_with_its_lead() {
    let mut fixture = viewing();
    ok(&mut fixture.view, "prompt.open", json!({"kind": "project"}));
    ok(
        &mut fixture.view,
        "prompt.edit",
        json!({"action": "insert", "text": "fn main"}),
    );
    let rows = screen(&mut fixture.view);
    let last = rows.last().unwrap().trim();
    assert_eq!(last, "*fn main", "{rows:#?}");
}

#[test]
fn the_line_accepted_is_recalled_from_the_project_ring_and_not_from_the_search_ring() {
    let mut fixture = viewing();
    fixture.search("fn main").unwrap();
    fixture.wait_finished();
    ok(&mut fixture.view, "prompt.open", json!({"kind": "project"}));
    let recalled = ok(
        &mut fixture.view,
        "prompt.edit",
        json!({"action": "history", "direction": "back"}),
    );
    assert_eq!(recalled["text"], "fn main");
    ok(&mut fixture.view, "prompt.abort", json!({}));
    ok(
        &mut fixture.view,
        "prompt.open",
        json!({"kind": "search", "direction": "forward"}),
    );
    let recalled = ok(
        &mut fixture.view,
        "prompt.edit",
        json!({"action": "history", "direction": "back"}),
    );
    assert_eq!(recalled["text"], "", "the search ring holds nothing");
}

/// A `search.tree` that refuses every search as one of a `path` that
/// does not exist does: a project search cannot be made to fail from
/// the prompt's line alone, whose pattern is plain text.
fn refusing_search(registry: &mut Registry) {
    registry
        .register(
            CommandSpec::new(
                "search.tree",
                Layer::Primitive,
                Stability::Unstable,
                "Refuses: the root does not exist.",
            ),
            |_: Value| -> Result<Value, Error> {
                Err(Error::not_found(
                    "search.root_not_found",
                    "cannot search `/nowhere`: No such file or directory",
                ))
            },
        )
        .unwrap();
}

#[test]
fn a_refused_search_leaves_the_prompt_open_with_the_message_on_the_status_line() {
    let mut registry = Registry::new();
    codeless_tui::register(&mut registry).unwrap();
    refusing_search(&mut registry);
    registry.state_mut::<ViewState>().unwrap().attach(Size {
        width: 60,
        height: 6,
    });
    registry
        .dispatch("prompt.open", json!({"kind": "project"}))
        .unwrap();
    registry
        .dispatch(
            "prompt.edit",
            json!({"action": "insert", "text": "fn main"}),
        )
        .unwrap();
    let refused = registry.dispatch("prompt.accept", json!({})).unwrap_err();
    assert_eq!(refused.kind(), "search.root_not_found");
    let rows: Vec<String> = serde_json::from_value(
        registry.dispatch("view.render", json!({})).unwrap()["lines"].clone(),
    )
    .unwrap();
    let message = &rows[rows.len() - 2];
    assert!(
        message.contains("cannot search `/nowhere`"),
        "the message is above the prompt: {rows:#?}"
    );
    assert_eq!(rows.last().unwrap().trim(), "*fn main", "{rows:#?}");
    registry
        .dispatch("prompt.abort", json!({}))
        .expect("the prompt is still open");
}
