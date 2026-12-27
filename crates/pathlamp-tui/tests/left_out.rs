//! The status line says which of a project's settings files was left
//! out, because it is no regular file or too large: once, and after what
//! is told of a walk that is still going on.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, MutexGuard, PoisonError};

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// Wide enough for a message with two paths of a Mac's temp directory.
const SIZE: Size = Size {
    width: 400,
    height: 12,
};

/// What is left out is noted for the process, which has one session but
/// in tests: they run one at a time.
fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A project whose settings files `too_large` are not to be read.
fn project(too_large: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-tui-left-out-")
        .tempdir()
        .unwrap();
    let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("a.md"), "one\n\ntwo\n\nthree\n").unwrap();
    for name in too_large {
        std::fs::write(root.join(name), vec![b'#'; (1 << 20) + 1]).unwrap();
    }
    (temp, root)
}

struct Viewer {
    view: EventLoop,
    finished: Receiver<Published>,
}

fn viewer(root: &Path) -> Viewer {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    let client = Client::new_virtual(detect(&|_| None, &Overrides::default()).caps);
    let mut view = EventLoop::new(session, client, SIZE);
    view.open(root.join("a.md").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Viewer { view, finished }
}

impl Viewer {
    fn run(&mut self, method: &str, params: Value) {
        self.view
            .sender()
            .send(Event::Command {
                method: method.to_owned(),
                params,
                reply: None,
            })
            .unwrap();
        self.view.turn().unwrap();
    }

    /// Turns until the search that was started has finished.
    fn finish_search(&mut self) {
        while self.finished.try_recv().is_err() {
            self.view.turn().unwrap();
        }
        self.view.draw().unwrap();
    }

    fn rows(&mut self) -> String {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: "view.render".to_owned(),
                params: json!({}),
                reply: Some(reply),
            })
            .unwrap();
        self.view.turn().unwrap();
        let screen = answer.recv().unwrap().unwrap();
        let rows: Vec<String> = serde_json::from_value(screen["lines"].clone()).unwrap();
        rows.join("\n")
    }

    #[track_caller]
    fn assert_says(&mut self, message: &str) {
        let rows = self.rows();
        assert!(rows.contains(message), "{rows}");
    }
}

#[test]
fn a_file_left_out_when_the_first_file_is_opened_is_named_until_the_next_key() {
    let _alone = alone();
    let (_temp, root) = project(&[".editorconfig"]);
    let mut viewer = viewer(&root);
    let message = format!(
        ".editorconfig is left out: it is larger than 131072 bytes ({})",
        root.display()
    );
    // The first frame, before the loop has turned.
    let session = viewer.view.session_mut();
    let frame = session.dispatch("view.render", json!({})).unwrap();
    assert!(frame.to_string().contains(&message), "{frame}");
    viewer.assert_says(&message);
    viewer
        .view
        .sender()
        .send(Event::Key(pathlamp_keymap::parse("j").unwrap()))
        .unwrap();
    viewer.view.turn().unwrap();
    assert!(!viewer.rows().contains("left out"), "{}", viewer.rows());
}

#[test]
fn several_files_are_counted() {
    let _alone = alone();
    let (_temp, root) = project(&[".editorconfig", "sub/.editorconfig"]);
    std::fs::write(root.join("sub/b.md"), "b\n").unwrap();
    let mut viewer = viewer(&root);
    viewer.assert_says(".editorconfig is left out: ");
    let (_other, other) = project(&[".editorconfig", "sub/.editorconfig"]);
    std::fs::write(other.join("sub/b.md"), "b\n").unwrap();
    viewer.run("doc.open", json!({ "path": other.join("sub/b.md") }));
    viewer.assert_says("2 files are left out, one is .editorconfig: it is larger than ");
}

#[test]
fn a_file_left_out_by_a_search_is_named_when_the_search_is_done() {
    let _alone = alone();
    let (_temp, root) = project(&["sub/.gitignore"]);
    let mut viewer = viewer(&root);
    viewer.run("search.tree", json!({ "pattern": "two" }));
    viewer.finish_search();
    viewer.assert_says(".gitignore is left out: it is larger than ");
}

#[test]
fn a_file_left_out_by_the_file_finder_is_named_above_it() {
    let _alone = alone();
    let (_temp, root) = project(&["sub/.gitignore"]);
    let mut viewer = viewer(&root);
    viewer.run("prompt.open", json!({ "kind": "files" }));
    viewer.finish_search();
    viewer.assert_says(".gitignore is left out: it is larger than ");
}

#[test]
fn after_ten_files_by_name_the_others_are_only_counted() {
    let _alone = alone();
    let (_temp, root) = project(&[]);
    let mut viewer = viewer(&root);
    for n in 0..12 {
        let dir = root.join(format!("d{n}"));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("b.md"), "b\n").unwrap();
        std::fs::write(dir.join(".editorconfig"), vec![b'#'; (1 << 20) + 1]).unwrap();
        viewer.run("doc.open", json!({ "path": dir.join("b.md") }));
        if n < 10 {
            viewer.assert_says(".editorconfig is left out: ");
        } else {
            viewer.assert_says("1 more file is left out");
            assert!(!viewer.rows().contains(".editorconfig"));
        }
    }
}
