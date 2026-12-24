//! Shared by the tests of several commands in one request: a viewer on a
//! markdown document, the commands sent as one batch array or one request
//! each, and what both must agree on.
//!
//! The viewer is 60 columns by 16 rows. In commands, `$D` stands for the
//! directory of the document.
#![allow(dead_code, unused_imports)]

#[path = "../mouse_common/mod.rs"]
mod mouse_common;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;

pub use mouse_common::{caps, dispatch, no_watch, ok, screen};
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

pub const SIZE: Size = Size {
    width: 60,
    height: 16,
};

pub type Command = (&'static str, Value);

/// Eight sections of six paragraphs that wrap, and a code block with a
/// line wider than the screen.
pub fn text() -> String {
    let sections: String = (1..=8)
        .map(|s| {
            let paragraphs: String = (1..=6)
                .map(|p| format!("para {s}.{p} words {}\n\n", "w ".repeat(40)))
                .collect();
            format!("## Section {s}\n\n{paragraphs}")
        })
        .collect();
    format!(
        "{sections}```\nlet long = \"{}\";\n```\n",
        "long ".repeat(30)
    )
}

/// [`text`] with four lines more above it and a paragraph changed.
pub fn changed() -> String {
    format!(
        "new one\n\nnew two\n\n{}",
        text().replace("para 3.1", "PARA 3.1")
    )
}

/// The directory the documents are in. Two viewers that are compared
/// are on the same one, so that the paths they show are the same, also
/// where the screen has cut them.
pub fn documents() -> Rc<TempDir> {
    Rc::new(
        tempfile::Builder::new()
            .prefix("pathlamp-tui-one-request-")
            .tempdir()
            .unwrap(),
    )
}

/// A viewer on `doc.md`, with `o.json` beside it, and a state directory
/// of its own for bookmarks.
pub struct Viewer {
    pub view: EventLoop,
    pub dir: PathBuf,
    _documents: Rc<TempDir>,
    _state: TempDir,
}

impl Viewer {
    pub fn new(documents: &Rc<TempDir>, text: &str) -> Viewer {
        let session = Session::with_extensions(&[pathlamp_tui::register]);
        Viewer::with(documents, text, session)
    }

    /// As [`new`](Self::new), over a session made by the caller.
    pub fn with(documents: &Rc<TempDir>, text: &str, mut session: Session) -> Viewer {
        let state = tempfile::Builder::new()
            .prefix("pathlamp-tui-one-request-state-")
            .tempdir()
            .unwrap();
        let dir = std::fs::canonicalize(documents.path()).unwrap();
        std::fs::write(dir.join("doc.md"), text).unwrap();
        std::fs::write(dir.join("o.json"), "{\"a\":[1,2,3],\"b\":{\"c\":1}}\n").unwrap();
        session.set_cache_dir(None);
        session.set_state_dir(Some(state.path().to_owned()));
        no_watch::unwatched(&mut session);
        let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
        view.open(dir.join("doc.md").to_str().unwrap(), Glyphs::Unicode)
            .unwrap();
        view.draw().unwrap();
        Viewer {
            view,
            dir,
            _documents: Rc::clone(documents),
            _state: state,
        }
    }

    /// Writes `text` to the document's file.
    pub fn write(&self, text: &str) {
        std::fs::write(self.dir.join("doc.md"), text).unwrap();
    }

    fn here(&self, value: &Value) -> Value {
        let text = value.to_string().replace("$D", self.dir.to_str().unwrap());
        serde_json::from_str(&text).unwrap()
    }

    pub fn request(&self, id: usize, command: &Command) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": command.0,
            "params": self.here(&command.1),
        })
    }

    /// Sends one line and turns the loop once; the response.
    pub fn line(&mut self, line: &Value) -> Value {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Line {
                line: line.to_string(),
                reply,
            })
            .unwrap();
        self.view.turn().unwrap();
        serde_json::from_str(&answer.try_recv().unwrap()).unwrap()
    }

    /// Runs `commands` in requests of the sizes `requests` (a size of 1
    /// is a plain request, more a batch array); the responses in order.
    pub fn run(&mut self, commands: &[Command], requests: &[usize]) -> Vec<Value> {
        assert_eq!(requests.iter().sum::<usize>(), commands.len());
        let mut answers = Vec::new();
        for &size in requests {
            let from = answers.len();
            let request: Vec<Value> = (from..from + size)
                .map(|id| self.request(id, &commands[id]))
                .collect();
            if let [one] = request.as_slice() {
                answers.push(self.line(one));
            } else {
                answers.extend(self.line(&json!(request)).as_array().unwrap().clone());
            }
        }
        answers
    }

    /// The screen, the view, the session's place, and what it has kept
    /// of places.
    pub fn state(&mut self) -> Value {
        let mut state = json!({});
        for (name, method) in [
            ("screen", "view.render"),
            ("view", "view.info"),
            ("cursor", "view.cursor"),
            ("session", "session.info"),
            ("marks", "mark.list"),
            ("bookmarks", "bookmark.list"),
        ] {
            state[name] = match dispatch(&mut self.view, method, json!({})) {
                Ok(value) | Err(value) => value,
            };
        }
        let session = json!({
            "current": state["session"]["current"],
            "location": state["session"]["location"],
        });
        state["session"] = session;
        state
    }
}

/// Runs `setup` one request each, writes `rewrite` to the file, then
/// runs `commands` split as `requests`; the answers and the state.
pub fn outcome(
    documents: &Rc<TempDir>,
    setup: &[Command],
    rewrite: Option<&str>,
    commands: &[Command],
    requests: &[usize],
) -> (Value, Value) {
    let mut viewer = Viewer::new(documents, &text());
    for response in viewer.run(setup, &vec![1; setup.len()]) {
        assert!(response.get("error").is_none(), "setup: {response}");
    }
    if let Some(rewrite) = rewrite {
        viewer.write(rewrite);
    }
    let answers = viewer.run(commands, requests);
    (json!(answers), viewer.state())
}

/// How `commands` in one request differ from one request each; `None`
/// when they do not.
pub fn difference(
    setup: &[Command],
    rewrite: Option<&str>,
    commands: &[Command],
) -> Option<String> {
    let documents = documents();
    let alone = outcome(
        &documents,
        setup,
        rewrite,
        commands,
        &vec![1; commands.len()],
    );
    let together = outcome(&documents, setup, rewrite, commands, &[commands.len()]);
    let mut parts = Vec::new();
    if alone.0 != together.0 {
        parts.push("answers");
    }
    for name in ["screen", "view", "cursor", "session", "marks", "bookmarks"] {
        if alone.1[name] != together.1[name] {
            parts.push(name);
        }
    }
    let named: Vec<String> = commands
        .iter()
        .map(|(method, params)| format!("{method} {params}"))
        .collect();
    (!parts.is_empty()).then(|| format!("{}: {}", named.join(", "), parts.join(", ")))
}

/// Every one of `cases` gives the same in one request as one by one; all
/// that do not are told at once.
pub fn assert_all_as_one_by_one(
    setup: &[Command],
    rewrite: Option<&str>,
    cases: impl IntoIterator<Item = Vec<Command>>,
) {
    let different: Vec<String> = cases
        .into_iter()
        .filter_map(|commands| difference(setup, rewrite, &commands))
        .collect();
    assert!(
        different.is_empty(),
        "in one request and one by one differ in:\n{}",
        different.join("\n")
    );
}

pub fn path() -> Value {
    json!("$D/doc.md")
}

pub fn goto(line: usize) -> Command {
    ("nav.goto", json!({"path": path(), "line": line}))
}

pub fn scroll_page() -> Command {
    ("view.scroll", json!({"unit": "page", "count": 1}))
}

/// The view commands of the story, each with something to do.
pub fn view_commands() -> Vec<Command> {
    vec![
        ("view.goto", json!({"target": "line", "value": 40})),
        (
            "view.goto",
            json!({"target": "heading", "direction": "next"}),
        ),
        ("view.goto", json!({"target": "percent", "value": 50})),
        ("view.goto", json!({"target": "block", "direction": "next"})),
        ("view.goto", json!({"target": "bottom"})),
        ("view.cursor", json!({})),
        ("view.cursor", json!({"line": 41})),
        ("view.scroll", json!({"unit": "page", "count": 1})),
        ("view.info", json!({})),
        ("view.render", json!({})),
        ("view.hscroll", json!({"count": 5})),
        ("view.format", json!({})),
        ("view.wrap", json!({})),
        ("view.wrap", json!({"enabled": false})),
    ]
}

/// Line 40, two rows scrolled.
pub fn reading() -> Vec<Command> {
    vec![
        goto(40),
        ("view.scroll", json!({"unit": "line", "count": 2})),
    ]
}
