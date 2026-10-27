//! `bookmark.*` through the dispatcher, over throwaway projects (each a
//! `.git`, a directory and some files) and a state directory of the
//! test's own: nothing here touches the user's.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_command::code;
use codeless_core::Session;
use serde_json::{Value, json};

/// A throwaway directory holding two projects and a state directory,
/// removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-bookmarks-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sandbox = Sandbox(fs::canonicalize(dir).unwrap());
        for project in ["one", "two"] {
            fs::create_dir_all(sandbox.0.join(project).join(".git")).unwrap();
            fs::create_dir_all(sandbox.0.join(project).join("docs/deep")).unwrap();
            fs::create_dir_all(sandbox.0.join(project).join("src")).unwrap();
            fs::write(sandbox.0.join(project).join("top.md"), "# top\n").unwrap();
            fs::write(sandbox.0.join(project).join("src/a.rs"), "fn a() {}\n").unwrap();
        }
        sandbox
    }

    fn state(&self) -> PathBuf {
        self.0.join("state")
    }

    fn path(&self, file: &str) -> String {
        self.0.join(file).to_string_lossy().into_owned()
    }

    /// A session with the sandbox's state directory, reading `file`.
    fn session(&self, file: &str) -> Session {
        let mut session = Session::new();
        session.set_state_dir(Some(self.state()));
        call(&mut session, "doc.open", json!({"path": self.path(file)}));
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

fn fail(session: &mut Session, method: &str, params: Value) -> (i32, String) {
    let e = session
        .dispatch(method, params)
        .expect_err("the command should fail");
    (e.code(), e.kind().to_owned())
}

fn listed(session: &mut Session) -> Vec<Value> {
    let list = call(session, "bookmark.list", json!({}));
    list["bookmarks"].as_array().unwrap().clone()
}

fn names(list: &[Value]) -> Vec<&str> {
    list.iter().map(|b| b["name"].as_str().unwrap()).collect()
}

#[test]
fn a_bookmark_of_the_directory_here_is_listed_and_set_again_it_is_replaced() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    call(
        &mut session,
        "bookmark.set",
        json!({"name": "proj", "path": "."}),
    );
    let list = listed(&mut session);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["name"], "proj");
    assert_eq!(list[0]["path"], sandbox.path("one"));
    assert_eq!(list[0]["stale"], false);

    call(
        &mut session,
        "bookmark.set",
        json!({"name": "proj", "path": "docs"}),
    );
    let list = listed(&mut session);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["path"], sandbox.path("one/docs"));
}

#[test]
fn with_no_path_the_bookmark_is_the_directory_of_the_current_file() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/src/a.rs");
    call(&mut session, "bookmark.set", json!({"name": "here"}));
    assert_eq!(listed(&mut session)[0]["path"], sandbox.path("one/src"));
}

#[test]
fn with_no_path_in_a_directory_document_the_bookmark_is_that_directory() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    call(
        &mut session,
        "dir.open",
        json!({"path": sandbox.path("one/docs")}),
    );
    call(&mut session, "bookmark.set", json!({"name": "here"}));
    assert_eq!(listed(&mut session)[0]["path"], sandbox.path("one/docs"));
}

#[test]
fn with_no_path_and_no_document_it_is_nav_no_document() {
    let mut session = Session::new();
    assert_eq!(
        fail(&mut session, "bookmark.set", json!({"name": "x"})),
        (code::NOT_FOUND, "nav.no_document".into())
    );
}

#[test]
fn the_list_is_sorted_by_name() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    for name in ["zed", "alpha", "mid"] {
        call(&mut session, "bookmark.set", json!({"name": name}));
    }
    assert_eq!(names(&listed(&mut session)), ["alpha", "mid", "zed"]);
}

#[test]
fn an_empty_name_or_one_with_a_control_character_is_invalid() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    for name in ["", "a\nb", "a\u{1b}[31m"] {
        assert_eq!(
            fail(&mut session, "bookmark.set", json!({"name": name})),
            (code::INVALID_PARAMS, "bookmark.invalid_name".into()),
            "{name:?}"
        );
    }
    assert!(listed(&mut session).is_empty());
}

#[test]
fn jump_opens_the_directory_returns_its_location_and_back_returns() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    call(
        &mut session,
        "bookmark.set",
        json!({"name": "d", "path": "docs"}),
    );
    let location = call(&mut session, "bookmark.jump", json!({"name": "d"}));
    assert_eq!(location["path"], sandbox.path("one/docs"));
    let doc = call(&mut session, "doc.info", json!({}));
    assert_eq!(doc["kind"], "directory");
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], sandbox.path("one/top.md"));
}

#[test]
fn a_bookmark_of_a_file_opens_the_file() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    call(
        &mut session,
        "bookmark.set",
        json!({"name": "f", "path": "src/a.rs"}),
    );
    let location = call(&mut session, "bookmark.jump", json!({"name": "f"}));
    assert_eq!(location["path"], sandbox.path("one/src/a.rs"));
    let doc = call(&mut session, "doc.info", json!({}));
    assert_ne!(doc["kind"], "directory");
}

#[test]
fn delete_removes_it_and_jump_then_is_not_set() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    call(&mut session, "bookmark.set", json!({"name": "proj"}));
    call(&mut session, "bookmark.delete", json!({"name": "proj"}));
    assert!(listed(&mut session).is_empty());
    assert_eq!(
        fail(&mut session, "bookmark.jump", json!({"name": "proj"})),
        (code::NOT_FOUND, "bookmark.not_set".into())
    );
    assert_eq!(
        fail(&mut session, "bookmark.delete", json!({"name": "proj"})),
        (code::NOT_FOUND, "bookmark.not_set".into())
    );
}

#[test]
fn bookmarks_persist_for_the_same_root_in_a_new_session_and_not_for_another() {
    let sandbox = Sandbox::new();
    let mut first = sandbox.session("one/top.md");
    call(
        &mut first,
        "bookmark.set",
        json!({"name": "d", "path": "docs"}),
    );
    drop(first);
    let mut again = sandbox.session("one/src/a.rs");
    assert_eq!(names(&listed(&mut again)), ["d"]);
    let mut other = sandbox.session("two/top.md");
    assert!(listed(&mut other).is_empty());
}

#[test]
fn a_delete_is_written_too() {
    let sandbox = Sandbox::new();
    let mut first = sandbox.session("one/top.md");
    call(&mut first, "bookmark.set", json!({"name": "d"}));
    call(&mut first, "bookmark.delete", json!({"name": "d"}));
    drop(first);
    let mut again = sandbox.session("one/top.md");
    assert!(listed(&mut again).is_empty());
}

#[test]
fn a_malformed_state_file_is_an_empty_list() {
    let sandbox = Sandbox::new();
    let mut first = sandbox.session("one/top.md");
    call(&mut first, "bookmark.set", json!({"name": "d"}));
    drop(first);
    let dir = sandbox.state().join("bookmarks");
    for entry in fs::read_dir(&dir).unwrap() {
        fs::write(entry.unwrap().path(), "{ not json").unwrap();
    }
    let mut again = sandbox.session("one/top.md");
    assert!(listed(&mut again).is_empty());
    call(&mut again, "bookmark.set", json!({"name": "e"}));
    assert_eq!(names(&listed(&mut again)), ["e"]);
}

#[test]
fn with_no_state_directory_they_live_for_the_session_and_nothing_is_written() {
    let sandbox = Sandbox::new();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": sandbox.path("one/top.md")}),
    );
    call(&mut session, "bookmark.set", json!({"name": "d"}));
    assert_eq!(names(&listed(&mut session)), ["d"]);
    assert!(!sandbox.state().exists());
}

#[test]
fn a_jump_into_another_project_switches_to_its_bookmarks() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("two/top.md");
    call(&mut session, "bookmark.set", json!({"name": "two-only"}));
    let mut session = sandbox.session("one/top.md");
    call(
        &mut session,
        "bookmark.set",
        json!({"name": "away", "path": sandbox.path("two/docs")}),
    );
    assert_eq!(names(&listed(&mut session)), ["away"]);
    call(&mut session, "bookmark.jump", json!({"name": "away"}));
    assert_eq!(names(&listed(&mut session)), ["two-only"]);
}

#[test]
fn a_path_that_went_away_is_listed_stale_and_jump_is_target_missing() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    call(
        &mut session,
        "bookmark.set",
        json!({"name": "gone", "path": "docs/deep"}),
    );
    fs::remove_dir(sandbox.0.join("one/docs/deep")).unwrap();
    let list = listed(&mut session);
    assert_eq!(names(&list), ["gone"]);
    assert_eq!(list[0]["stale"], true);
    assert_eq!(
        fail(&mut session, "bookmark.jump", json!({"name": "gone"})),
        (code::NOT_FOUND, "bookmark.target_missing".into())
    );
}

#[test]
fn set_of_a_path_that_does_not_exist_is_target_missing_and_stores_nothing() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one/top.md");
    assert_eq!(
        fail(
            &mut session,
            "bookmark.set",
            json!({"name": "x", "path": "nowhere"})
        ),
        (code::NOT_FOUND, "bookmark.target_missing".into())
    );
    assert!(listed(&mut session).is_empty());
    assert!(!sandbox.state().join("bookmarks").exists());
}

#[test]
fn a_relative_path_from_a_directory_listing_is_bookmarked_inside_it() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.0.join("one/docs/a.txt"), "inside\n").unwrap();
    let mut session = sandbox.session("one/top.md");
    call(
        &mut session,
        "dir.open",
        json!({"path": sandbox.path("one/docs")}),
    );
    call(
        &mut session,
        "bookmark.set",
        json!({"name": "x", "path": "a.txt"}),
    );
    let list = listed(&mut session);
    assert_eq!(list[0]["path"], sandbox.path("one/docs/a.txt"));
}
