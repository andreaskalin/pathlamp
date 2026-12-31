//! Two or more sessions of one project on one state directory, through
//! the dispatcher: what one keeps there (bookmarks, visited files,
//! searches) is not lost to what another writes.

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};

/// A throwaway directory holding a project and a state directory,
/// removed on drop.
struct Sandbox {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-two-sessions-")
            .tempdir()
            .unwrap();
        let sandbox = Sandbox {
            root: fs::canonicalize(temp.path()).unwrap(),
            _temp: temp,
        };
        fs::create_dir_all(sandbox.root.join("project/.git")).unwrap();
        for file in FILES {
            fs::write(sandbox.root.join("project").join(file), "# needle\n").unwrap();
        }
        sandbox
    }

    fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    fn path(&self, file: &str) -> String {
        let path = self.root.join("project").join(file);
        path.to_string_lossy().into_owned()
    }

    /// A session with the sandbox's state directory, reading `a.md`.
    fn session(&self) -> Session {
        let mut session = Session::new();
        session.set_state_dir(Some(self.state()));
        open(&mut session, self, "a.md");
        session
    }
}

const FILES: [&str; 4] = ["a.md", "b.md", "c.md", "d.md"];

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, sandbox: &Sandbox, file: &str) {
    call(session, "doc.open", json!({"path": sandbox.path(file)}));
}

fn set(session: &mut Session, name: &str) {
    call(session, "bookmark.set", json!({"name": name, "path": "."}));
}

fn delete(session: &mut Session, name: &str) {
    call(session, "bookmark.delete", json!({ "name": name }));
}

fn names(session: &mut Session) -> Vec<String> {
    let list = call(session, "bookmark.list", json!({}));
    let list = list["bookmarks"].as_array().unwrap();
    list.iter()
        .map(|bookmark| bookmark["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_bookmark_set_in_each_of_two_sessions_in_turn_is_in_both() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    let mut all = Vec::new();
    for round in 0..5 {
        set(&mut one, &format!("one{round}"));
        set(&mut two, &format!("two{round}"));
        all.extend([format!("one{round}"), format!("two{round}")]);
        all.sort();
        assert_eq!(names(&mut one), all);
        assert_eq!(names(&mut two), all);
    }
    assert_eq!(names(&mut sandbox.session()), all);
}

#[test]
fn a_bookmark_deleted_in_one_is_gone_in_the_other_and_stays_gone() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    set(&mut one, "gone");
    assert_eq!(names(&mut two), ["gone"]);
    delete(&mut one, "gone");
    let error = two
        .dispatch("bookmark.jump", json!({"name": "gone"}))
        .expect_err("it is deleted");
    assert_eq!(error.kind(), "bookmark.not_set");
    set(&mut two, "kept");
    assert_eq!(names(&mut two), ["kept"]);
    assert_eq!(names(&mut one), ["kept"]);
    assert_eq!(names(&mut sandbox.session()), ["kept"]);
}

#[test]
fn a_bookmark_of_one_name_set_in_both_is_the_last() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    for (session, file) in [(&mut one, "b.md"), (&mut two, "c.md")] {
        call(session, "bookmark.set", json!({"name": "x", "path": file}));
    }
    for session in [&mut one, &mut two] {
        let list = call(session, "bookmark.list", json!({}));
        assert_eq!(list["bookmarks"][0]["path"], sandbox.path("c.md"));
    }
}
