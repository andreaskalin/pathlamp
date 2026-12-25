//! The prompts of the viewer on Windows in a project with names a plain
//! path does not give: `a.`, which Windows reads as `a`, and a project
//! with a long path. These tests only exist on Windows, and run on the
//! Windows CI job.
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_platform::paths;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// How long a test may take: a turn of the loop waits for an event.
const WAIT: Duration = Duration::from_secs(60);

/// Runs `test`, which must end within [`WAIT`].
#[track_caller]
fn bounded(test: impl FnOnce() + Send + 'static) {
    let (sender, receiver) = mpsc::channel();
    let test = thread::spawn(move || {
        // Dropped, and so told, also when the test panics.
        let _sender: mpsc::Sender<()> = sender;
        test();
    });
    match receiver.recv_timeout(WAIT) {
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("it did not end in time"),
        _ => test.join().unwrap(),
    }
}

/// A viewer on the file `main.rs` of a project.
struct Fixture {
    view: EventLoop,
    finished: Receiver<Published>,
    /// The project in the extended form, in which any file can be made.
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Fixture {
    /// A project in the directory `under` of a temporary one, with
    /// `files`, each of which has its name for its text.
    fn new(under: &str, files: &[&str]) -> Fixture {
        let temp = tempfile::Builder::new()
            .prefix("cl-names-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(temp.path()).unwrap().join(under);
        fs::create_dir_all(root.join(".git")).unwrap();
        for file in files.iter().chain(&["main.rs"]) {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file).unwrap();
        }
        let session = Session::with_extensions(&[pathlamp_tui::register]);
        let bus = session.registry().bus();
        let finished = bus.subscribe_in_process("search.finished");
        let size = Size {
            width: 60,
            height: 12,
        };
        let caps = detect(&|_| None, &Overrides::default()).caps;
        let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
        view.open(&canonical(&root.join("main.rs")), Glyphs::Unicode)
            .unwrap();
        view.draw().unwrap();
        Fixture {
            view,
            finished,
            root,
            _temp: temp,
        }
    }

    #[track_caller]
    fn call(&mut self, method: &str, params: Value) -> Value {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
            }
        }
    }

    /// Types `text` into the open prompt.
    fn insert(&mut self, text: &str) {
        self.call("prompt.edit", json!({"action": "insert", "text": text}));
    }

    /// Turns the loop until a search has finished; its result.
    fn finished(&mut self) -> Value {
        loop {
            if let Ok(event) = self.finished.try_recv() {
                return event.data["result"].clone();
            }
            self.view.turn().unwrap();
        }
    }

    /// The path of the file the finder opens for `typed`, and its text.
    fn find(&mut self, typed: &str) -> (String, String) {
        self.call("prompt.open", json!({"kind": "files"}));
        self.finished();
        self.insert(typed);
        self.call("prompt.accept", json!({}));
        let path = self.call("doc.info", json!({}))["path"].clone();
        let text = self.call("doc.text", json!({}))["text"].clone();
        (
            path.as_str().unwrap().to_owned(),
            text.as_str().unwrap().to_owned(),
        )
    }
}

fn canonical(path: &Path) -> String {
    paths::canonicalize(path).unwrap().to_str().unwrap().into()
}

#[test]
fn the_file_finder_opens_the_file_chosen() {
    bounded(|| {
        let mut fixture = Fixture::new("proj", &["a", "a.", r"docs\b.md"]);
        for (typed, file) in [("a.", "a."), ("b.md", r"docs\b.md")] {
            let expected = canonical(&fixture.root.join(file));
            assert_eq!(fixture.find(typed), (expected, file.to_owned()));
        }
    });
}

#[test]
fn the_file_finder_opens_a_file_of_a_project_with_a_long_path() {
    bounded(|| {
        let long = ["d".repeat(150), "e".repeat(150)].join(r"\");
        let mut fixture = Fixture::new(&long, &[r"docs\b.md"]);
        let expected = canonical(&fixture.root.join(r"docs\b.md"));
        assert_eq!(fixture.find("b.md").0, expected);
    });
}

#[test]
fn the_project_prompt_searches_the_directory_of_the_preset() {
    bounded(|| {
        let mut fixture = Fixture::new("proj", &[r"sub\in.md", r"sub.\in.md"]);
        fixture.call("prompt.open", json!({"kind": "project", "path": "sub."}));
        fixture.insert("in.md");
        fixture.call("prompt.accept", json!({}));
        let result = fixture.finished();
        assert_eq!(
            result["files"],
            json!([{"path": "sub./in.md", "matches": 1}])
        );
    });
}
