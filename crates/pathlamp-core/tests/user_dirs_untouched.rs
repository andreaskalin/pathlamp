//! A plain `cargo test`, with no `xtask` setting the environment, leaves
//! the reader's own directories alone: a session built the way the tests
//! build theirs opens a fixture, searches a tree and indexes its symbols,
//! and nothing appears under `HOME` or the `XDG_*_HOME` directories.
//!
//! The work runs in a child process of this test binary, since `HOME` and
//! the `XDG_*_HOME` directories are the process's own and no test may
//! change them in a running, multi-threaded process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

/// Set in the child, which does the work; without it the work test returns
/// at once.
const WORKER: &str = "PATHLAMP_TEST_USER_DIRS_WORKER";

const TIMEOUT: Duration = Duration::from_secs(30);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn wait(session: &mut Session, handle: &Value) -> Value {
    let job = handle_job(handle).expect("a handle").to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap()
}

/// What a session in a test does: opens a fixture, searches a tree for
/// `fn main`, indexes the symbols of a project.
#[test]
fn work_of_the_child() {
    let Some(project) = std::env::var_os(WORKER).map(PathBuf::from) else {
        return;
    };
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/markdown/links.md");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.to_str().unwrap()}),
    );
    let handle = call(
        &mut session,
        "search.tree",
        json!({"pattern": "fn main", "scope": "subtree", "path": project.to_str().unwrap()}),
    );
    wait(&mut session, &handle);
    let handle = call(
        &mut session,
        "sym.index",
        json!({"path": project.to_str().unwrap()}),
    );
    wait(&mut session, &handle);
}

/// Every file and directory under `dir`, relative to it.
fn entries(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).unwrap().flatten() {
            let path = entry.path();
            found.push(path.strip_prefix(dir).unwrap().display().to_string());
            if path.is_dir() {
                pending.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn a_session_in_a_test_writes_nothing_under_home_or_the_xdg_directories() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-user-dirs-")
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    let home = base.join("home");
    let project = base.join("project");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(project.join(".git")).unwrap();
    fs::create_dir_all(project.join("crates")).unwrap();
    fs::write(project.join("crates/a.rs"), "fn main() {}\n").unwrap();

    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "work_of_the_child", "--nocapture"])
        .env(WORKER, &project)
        .env("HOME", &home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(entries(&home), Vec::<String>::new());
}
