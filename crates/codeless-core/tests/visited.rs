//! `nav.visited` through the dispatcher, over throwaway projects and a
//! state directory of the test's own.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_core::Session;
use serde_json::{Value, json};

/// Two projects and a state directory, removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-visited-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sandbox = Sandbox(fs::canonicalize(dir).unwrap());
        for project in ["one", "two"] {
            fs::create_dir_all(sandbox.0.join(project).join(".git")).unwrap();
            fs::create_dir_all(sandbox.0.join(project).join("docs")).unwrap();
            for file in ["a.md", "b.md", "c.md"] {
                fs::write(sandbox.0.join(project).join(file), "# t\n\nline\nline\n").unwrap();
            }
        }
        sandbox
    }

    fn path(&self, file: &str) -> String {
        self.0.join(file).to_string_lossy().into_owned()
    }

    fn session(&self, state: bool) -> Session {
        let mut session = Session::new();
        session.set_state_dir(state.then(|| self.0.join("state")));
        session
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn visited(session: &mut Session) -> Vec<Value> {
    call(session, "nav.visited", json!({}))["entries"]
        .as_array()
        .unwrap()
        .clone()
}

fn paths(entries: &[Value]) -> Vec<&str> {
    entries
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect()
}

#[test]
fn three_files_are_listed_newest_first_each_with_a_time() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session(false);
    call(
        &mut session,
        "doc.open",
        json!({"path": sandbox.path("one/a.md")}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": sandbox.path("one/b.md")}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": sandbox.path("one/c.md")}),
    );
    let entries = visited(&mut session);
    assert_eq!(
        paths(&entries),
        [
            sandbox.path("one/c.md"),
            sandbox.path("one/b.md"),
            sandbox.path("one/a.md")
        ]
    );
    for entry in &entries {
        let at = entry["last_visited_at"].as_u64().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(at.abs_diff(now) <= 3600, "stamped {at}, the time is {now}");
    }
}

#[test]
fn a_file_visited_again_moves_to_the_front_and_back_counts() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session(false);
    call(
        &mut session,
        "doc.open",
        json!({"path": sandbox.path("one/a.md")}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": sandbox.path("one/b.md")}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": sandbox.path("one/a.md")}),
    );
    assert_eq!(
        paths(&visited(&mut session)),
        [sandbox.path("one/a.md"), sandbox.path("one/b.md")]
    );
    call(&mut session, "nav.back", json!({}));
    assert_eq!(
        paths(&visited(&mut session)),
        [sandbox.path("one/b.md"), sandbox.path("one/a.md")]
    );
}

#[test]
fn directories_results_and_moving_within_a_file_are_not_visits() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session(false);
    call(
        &mut session,
        "doc.open",
        json!({"path": sandbox.path("one/a.md")}),
    );
    call(
        &mut session,
        "dir.open",
        json!({"path": sandbox.path("one/docs")}),
    );
    session.open_list("r1", &[("b".to_owned(), sandbox.path("one/b.md"))]);
    call(
        &mut session,
        "nav.goto",
        json!({"path": sandbox.path("one/a.md"), "line": 3}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": sandbox.path("one/a.md"), "line": 4}),
    );
    assert_eq!(paths(&visited(&mut session)), [sandbox.path("one/a.md")]);
}

#[test]
fn the_list_is_kept_for_the_next_session_of_the_same_project_only() {
    let sandbox = Sandbox::new();
    {
        let mut first = sandbox.session(true);
        call(
            &mut first,
            "doc.open",
            json!({"path": sandbox.path("one/a.md")}),
        );
        call(
            &mut first,
            "nav.goto",
            json!({"path": sandbox.path("one/b.md")}),
        );
        call(
            &mut first,
            "nav.goto",
            json!({"path": sandbox.path("two/a.md")}),
        );
    }
    let mut second = sandbox.session(true);
    call(
        &mut second,
        "doc.open",
        json!({"path": sandbox.path("one/c.md")}),
    );
    assert_eq!(
        paths(&visited(&mut second)),
        [
            sandbox.path("one/c.md"),
            sandbox.path("one/b.md"),
            sandbox.path("one/a.md")
        ]
    );
}

#[test]
fn without_a_state_directory_nothing_is_written_and_nothing_fails() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session(false);
    call(
        &mut session,
        "doc.open",
        json!({"path": sandbox.path("one/a.md")}),
    );
    assert_eq!(visited(&mut session).len(), 1);
    assert!(!sandbox.0.join("state").exists());
}
