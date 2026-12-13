//! `session.rename` and the `root` of `session.info`, through dispatch,
//! with a fake renamer in place of the socket's owner.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pathlamp_core::command::code;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{RenameError, Session};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A project (a directory with `.git`) and a configuration with a
/// command `user.env` that prints the session's two socket variables.
struct Scratch {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let temp = tempfile::Builder::new()
            .prefix("cl-ren-")
            .tempdir()
            .unwrap();
        let dir = fs::canonicalize(temp.path()).unwrap();
        fs::create_dir_all(dir.join("project/.git")).unwrap();
        let program = dir.join("env.sh");
        fs::write(
            &program,
            "#!/bin/sh\nprintf '%s|%s' \"$PATHLAMP_SESSION\" \"$PATHLAMP_SOCKET\"\n",
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            dir.join("config.toml"),
            format!(
                "[commands.env]\nrun = \"{}\"\nstdin = \"none\"\n",
                program.display()
            ),
        )
        .unwrap();
        Scratch { dir, _temp: temp }
    }

    fn session(&self) -> Session {
        Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.dir.join("config.toml")),
                ..ConfigSpec::default()
            }),
        )
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn env_seen(session: &mut Session) -> String {
    let handle = call(session, "user.env", json!({}));
    let job = handle["job"].as_str().unwrap().to_owned();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    result["stdout"].as_str().unwrap().to_owned()
}

/// A session with the socket `/run/x/work.sock` and a renamer that
/// records the names it is asked for and answers with `answer`.
fn renamable(
    scratch: &Scratch,
    answer: fn(&str) -> Result<PathBuf, RenameError>,
) -> (Session, Arc<Mutex<Vec<String>>>) {
    let mut session = scratch.session();
    session.set_socket(PathBuf::from("/run/x/work.sock"), "work".to_owned());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&asked);
    session.set_renamer(Box::new(move |name| {
        record.lock().unwrap().push(name.to_owned());
        answer(name)
    }));
    (session, asked)
}

fn moved(name: &str) -> Result<PathBuf, RenameError> {
    Ok(PathBuf::from(format!("/run/x/{name}.sock")))
}

#[test]
fn a_rename_answers_with_the_new_name_and_socket_and_session_info_has_it() {
    let scratch = Scratch::new();
    let (mut session, asked) = renamable(&scratch, moved);
    let result = call(&mut session, "session.rename", json!({"name": "review"}));
    assert_eq!(
        result,
        json!({"name": "review", "socket": "/run/x/review.sock"})
    );
    assert_eq!(*asked.lock().unwrap(), ["review"]);
    assert_eq!(
        call(&mut session, "session.info", json!({}))["name"],
        "review"
    );
}

#[test]
fn a_program_started_after_a_rename_gets_the_new_name_and_socket() {
    let scratch = Scratch::new();
    let (mut session, _) = renamable(&scratch, moved);
    assert_eq!(env_seen(&mut session), "work|/run/x/work.sock");
    call(&mut session, "session.rename", json!({"name": "review"}));
    assert_eq!(env_seen(&mut session), "review|/run/x/review.sock");
}

#[test]
fn the_own_name_changes_nothing_and_asks_nobody() {
    let scratch = Scratch::new();
    let (mut session, asked) = renamable(&scratch, moved);
    let result = call(&mut session, "session.rename", json!({"name": "work"}));
    assert_eq!(
        result,
        json!({"name": "work", "socket": "/run/x/work.sock"})
    );
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn a_name_another_session_has_is_1003_name_taken_and_nothing_changes() {
    let scratch = Scratch::new();
    let (mut session, _) = renamable(&scratch, |name| {
        Err(RenameError::Taken(format!("{name} is running")))
    });
    let error = session
        .dispatch("session.rename", json!({"name": "other"}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_PERMITTED);
    assert_eq!(error.kind(), "session.name_taken");
    assert_eq!(
        call(&mut session, "session.info", json!({}))["name"],
        "work"
    );
}

#[test]
fn a_name_that_is_not_a_plain_file_name_is_1001() {
    let scratch = Scratch::new();
    let (mut session, _) = renamable(&scratch, |name| {
        Err(RenameError::InvalidName(format!("{name:?} is not plain")))
    });
    for name in ["a/b", "..", ""] {
        let error = session
            .dispatch("session.rename", json!({"name": name}))
            .unwrap_err();
        assert_eq!(error.code(), code::NOT_FOUND, "{name:?}");
        assert_eq!(error.kind(), "session.invalid_name", "{name:?}");
    }
    assert_eq!(
        call(&mut session, "session.info", json!({}))["name"],
        "work"
    );
}

#[test]
fn without_a_socket_a_rename_is_1004() {
    let scratch = Scratch::new();
    let mut session = scratch.session();
    let error = session
        .dispatch("session.rename", json!({"name": "x"}))
        .unwrap_err();
    assert_eq!(error.code(), code::UNAVAILABLE);
    assert_eq!(error.kind(), "session.no_socket");
}

#[test]
fn session_info_has_the_root_of_the_current_document() {
    let scratch = Scratch::new();
    let file = scratch.dir.join("project/a.md");
    fs::write(&file, "# A\n").unwrap();
    let mut session = scratch.session();
    call(&mut session, "doc.open", json!({"path": file}));
    let info = call(&mut session, "session.info", json!({}));
    assert_eq!(
        info["root"],
        scratch.dir.join("project").display().to_string()
    );
}

#[test]
fn with_no_document_session_info_has_the_root_of_the_working_directory() {
    let scratch = Scratch::new();
    let mut session = scratch.session();
    let info = call(&mut session, "session.info", json!({}));
    let root = call(&mut session, "fs.root", json!({}))["root"].clone();
    assert!(root.is_string());
    assert_eq!(info["root"], root);
}
