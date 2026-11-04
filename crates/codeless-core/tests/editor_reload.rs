//! `user.open_editor` reloads the document after the editor returns,
//! when the file changed and only then: through `dispatch` on a session
//! with no change poster (as `codeless run` is), the editor a stub that
//! rewrites, deletes or leaves the fixture file.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use codeless_core::command::Event;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_core::{EditorEnv, Session};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A foreground run ignores `SIGINT` and `SIGQUIT` and then restores
/// them, which is the process's: the tests take turns.
static FOREGROUND: Mutex<()> = Mutex::new(());

/// A directory with the fixture document, removed on drop; it holds
/// the turn for as long as it lives.
struct Fixture {
    dir: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let turn = FOREGROUND.lock().unwrap_or_else(|e| e.into_inner());
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-edrl-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let fixture = Fixture {
            dir: fs::canonicalize(dir).unwrap(),
            _turn: turn,
        };
        fs::write(fixture.document(), original()).unwrap();
        fixture
    }

    fn document(&self) -> String {
        self.dir.join("notes.txt").display().to_string()
    }

    /// An executable stub editor running `body` with the file as `$f`
    /// (its last argument); its absolute path.
    fn stub(&self, body: &str) -> String {
        let path = self.dir.join("stub");
        fs::write(
            &path,
            format!("#!/bin/sh\nfor a in \"$@\"; do f=$a; done\n{body}\n"),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    /// A session with no change poster, `editor` as `EDITOR`, and the
    /// fixture current at line 42.
    fn session(&self, editor: &str) -> Session {
        fs::write(self.dir.join("config.toml"), "").unwrap();
        let mut session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.dir.join("config.toml")),
                ..ConfigSpec::default()
            }),
        );
        let editor = editor.to_owned();
        session
            .state_mut::<EditorEnv>()
            .expect("the editor environment slot")
            .install(Box::new(move |name| {
                (name == "EDITOR").then(|| editor.clone().into())
            }));
        session
            .dispatch("nav.goto", json!({"path": self.document(), "line": 42}))
            .unwrap();
        session
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn original() -> String {
    (1..=60)
        .map(|n| format!("line {n:02} of the fixture document\n"))
        .collect()
}

/// Rewrites the file with a line inserted above line 42.
const INSERT_ABOVE: &str = "{ echo inserted; cat \"$f\"; } > \"$f.new\" && mv \"$f.new\" \"$f\"";
/// Rewrites the file without lines 30 to 55, the anchored one among them.
const DELETE_ANCHORED: &str = "sed '30,55d' \"$f\" > \"$f.new\" && mv \"$f.new\" \"$f\"";

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn revision(session: &mut Session, path: &str) -> u64 {
    call(session, "doc.info", json!({"path": path}))["revision"]
        .as_u64()
        .unwrap()
}

fn subscribe(session: &Session) -> Receiver<Event> {
    session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded")
}

/// Runs `user.open_editor` and waits for its job's result.
fn open_editor(session: &mut Session) -> Value {
    let handle = call(session, "user.open_editor", json!({}));
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap()
}

/// The line of the current entry of `nav.history`.
fn current_line(session: &mut Session) -> u64 {
    let history = call(session, "nav.history", json!({}));
    let index = history["index"].as_u64().unwrap() as usize;
    history["entries"][index]["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

fn events(rx: &Receiver<Event>) -> Vec<Event> {
    rx.try_iter().collect()
}

#[test]
fn a_changed_file_is_reloaded_and_the_position_follows_its_text() {
    let fixture = Fixture::new("insert");
    let mut session = fixture.session(&fixture.stub(INSERT_ABOVE));
    let path = fixture.document();
    let before = revision(&mut session, &path);
    let rx = subscribe(&session);
    let result = open_editor(&mut session);
    assert_eq!(result["exit"], 0, "{result}");
    assert!(revision(&mut session, &path) > before);
    let published = events(&rx);
    assert_eq!(published.len(), 1, "{published:?}");
    let stage = published[0].data["stage"].as_str().unwrap();
    assert!(stage == "exact" || stage == "text", "{stage}");
    assert_eq!(current_line(&mut session), 43);
}

#[test]
fn a_changed_file_is_reloaded_when_the_editor_exits_with_an_error() {
    let fixture = Fixture::new("exit1");
    let mut session = fixture.session(&fixture.stub(&format!("{INSERT_ABOVE}\nexit 1")));
    let path = fixture.document();
    let before = revision(&mut session, &path);
    let result = open_editor(&mut session);
    assert_eq!(result["exit"], 1, "{result}");
    assert!(revision(&mut session, &path) > before);
}

#[test]
fn deleted_anchored_lines_are_found_again_by_heading_or_line() {
    let fixture = Fixture::new("anchored");
    let mut session = fixture.session(&fixture.stub(DELETE_ANCHORED));
    let path = fixture.document();
    let before = revision(&mut session, &path);
    let rx = subscribe(&session);
    let result = open_editor(&mut session);
    assert_eq!(result["exit"], 0, "{result}");
    assert!(revision(&mut session, &path) > before);
    let published = events(&rx);
    assert!(!published.is_empty());
    let stage = published[0].data["stage"].as_str().unwrap();
    assert!(stage == "heading" || stage == "line", "{stage}");
}

#[test]
fn an_unchanged_file_is_not_reloaded() {
    let fixture = Fixture::new("unchanged");
    let mut session = fixture.session(&fixture.stub("exit 0"));
    let path = fixture.document();
    let before = revision(&mut session, &path);
    let rx = subscribe(&session);
    let result = open_editor(&mut session);
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(revision(&mut session, &path), before);
    assert!(events(&rx).is_empty());
}

#[test]
fn a_deleted_file_leaves_the_document_as_it_was_and_is_no_error() {
    let fixture = Fixture::new("deleted");
    let mut session = fixture.session(&fixture.stub("rm \"$f\""));
    let path = fixture.document();
    let before = revision(&mut session, &path);
    let rx = subscribe(&session);
    let result = open_editor(&mut session);
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(revision(&mut session, &path), before);
    assert!(events(&rx).is_empty());
}
