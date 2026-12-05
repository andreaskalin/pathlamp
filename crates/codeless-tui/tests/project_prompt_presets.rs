//! The project prompt with presets: `prompt.open kind=project path=...
//! ignore=...` keeps the `search.tree` options while the prompt is open
//! and hands them to `search.tree` on accept, with the line as the
//! pattern; the prompt line shows them; a key bound to it works.
//!
//! The project is a throwaway tree with a `.git` directory and an
//! `.ignore` file that leaves `untracked/` out: `crates/a/main.rs`
//! matches `fn main` once, `untracked/notes.sql` matches it once, and
//! `crates/c/lib.rs`, the file the viewer shows, not at all.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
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
        "codeless-tui-project-presets-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".git")).unwrap();
    for (file, text) in [
        (".ignore", "untracked/\n"),
        ("crates/a/main.rs", "// a\nfn main() {}\n"),
        ("crates/c/lib.rs", "pub fn c() {}\n"),
        ("untracked/notes.sql", "-- fn main\nselect 1;\n"),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::canonicalize(root).unwrap()
}

struct Fixture {
    root: PathBuf,
    view: EventLoop,
    finished: Receiver<Published>,
}

/// A viewer on `crates/c/lib.rs`, with `config` as the user's
/// configuration file, its `{root}` the project's.
fn viewing(config: &str) -> Fixture {
    let root = project();
    let file = root.join("config.toml");
    std::fs::write(&file, config.replace("{root}", root.to_str().unwrap())).unwrap();
    let session = Session::with_config(
        &[codeless_tui::register],
        load(ConfigSpec {
            file: Some(file),
            ..ConfigSpec::default()
        }),
    );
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
        root,
        view,
        finished,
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

    /// Types `line` into the open prompt and accepts it.
    fn type_and_accept(&mut self, line: &str) {
        ok(
            &mut self.view,
            "prompt.edit",
            json!({"action": "insert", "text": line}),
        );
        ok(&mut self.view, "prompt.accept", json!({}));
    }
}

impl Fixture {
    /// The presets of the story: a relative `path`, which is the
    /// project's `untracked/` although the test's working directory is
    /// not the project root.
    fn preset(&self) -> Value {
        json!({"kind": "project", "path": "untracked", "ignore": false})
    }
}

#[test]
fn the_presets_go_to_search_tree_on_accept() {
    let mut fixture = viewing("");
    let preset = fixture.preset();
    ok(&mut fixture.view, "prompt.open", preset);
    fixture.type_and_accept("fn main");
    let event = fixture.wait_finished();
    assert_eq!(event.data["command"], "search.tree");
    assert_eq!(event.data["result"]["matches"], 1, "{}", event.data);
    let files = event.data["result"]["files"].to_string();
    assert!(files.contains("untracked/notes.sql"), "{files}");
}

#[test]
fn without_presets_the_search_is_as_it_was() {
    let mut fixture = viewing("");
    ok(&mut fixture.view, "prompt.open", json!({"kind": "project"}));
    fixture.type_and_accept("fn main");
    let event = fixture.wait_finished();
    assert_eq!(event.data["result"]["matches"], 1, "{}", event.data);
    let files = event.data["result"]["files"].to_string();
    assert!(files.contains("crates/a/main.rs"), "{files}");
}

#[test]
fn presets_do_not_outlive_their_prompt() {
    let mut fixture = viewing("");
    let preset = fixture.preset();
    ok(&mut fixture.view, "prompt.open", preset);
    ok(&mut fixture.view, "prompt.abort", json!({}));
    ok(&mut fixture.view, "prompt.open", json!({"kind": "project"}));
    fixture.type_and_accept("fn main");
    let files = fixture.wait_finished().data["result"]["files"].to_string();
    assert!(files.contains("crates/a/main.rs"), "{files}");
}

#[test]
fn presets_with_another_kind_are_refused_naming_them() {
    let mut fixture = viewing("");
    for kind in ["command", "search", "find", "filter", "files", "headings"] {
        let error = dispatch(
            &mut fixture.view,
            "prompt.open",
            json!({"kind": kind, "path": "untracked", "ignore": false}),
        )
        .unwrap_err();
        assert_eq!(error["code"], 1002, "{kind}: {error}");
        let message = error["message"].as_str().unwrap();
        assert!(
            message.contains("path") && message.contains("ignore"),
            "{kind}: {message}"
        );
    }
    let closed = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(closed["code"], 1002, "no prompt was opened: {closed}");
}

#[test]
fn the_prompt_line_shows_the_presets() {
    let mut fixture = viewing("");
    let preset = fixture.preset();
    ok(&mut fixture.view, "prompt.open", preset);
    ok(&mut fixture.view, "prompt.abort", json!({}));
    ok(
        &mut fixture.view,
        "prompt.open",
        json!({"kind": "project", "path": "untracked", "ignore": false}),
    );
    let rows = screen(&mut fixture.view);
    assert_eq!(
        rows.last().unwrap().trim(),
        "project (untracked, ignore off):",
        "{rows:#?}"
    );
    ok(&mut fixture.view, "prompt.abort", json!({}));
    ok(&mut fixture.view, "prompt.open", json!({"kind": "project"}));
    assert_eq!(screen(&mut fixture.view).last().unwrap().trim(), "*");
}

#[test]
fn a_key_bound_in_the_configuration_opens_the_preset_prompt() {
    let mut fixture = viewing(
        "[keys.document]\n\"g u\" = \"prompt.open kind=project path=untracked ignore=false\"\n",
    );
    ok(&mut fixture.view, "keys.feed", json!({"keys": "g u"}));
    fixture.type_and_accept("fn main");
    let event = fixture.wait_finished();
    let files = event.data["result"]["files"].to_string();
    assert!(files.contains("untracked/notes.sql"), "{files}");
}

#[test]
fn an_absolute_path_is_passed_as_it_is() {
    let mut fixture = viewing("");
    let path = fixture.root.join("untracked");
    ok(
        &mut fixture.view,
        "prompt.open",
        json!({"kind": "project", "path": path, "ignore": false}),
    );
    fixture.type_and_accept("fn main");
    let files = fixture.wait_finished().data["result"]["files"].to_string();
    assert!(files.contains("untracked/notes.sql"), "{files}");
}
