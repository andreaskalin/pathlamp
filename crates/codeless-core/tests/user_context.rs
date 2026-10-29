//! What a user command's program is given as environment: the seven
//! `CODELESS_*` variables, set from the session, and left unset when
//! the fact they carry does not exist.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A project (a directory with `.git`) and a configuration with a
/// command `user.env` that prints the context variables it is given.
struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-ctx-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("project/.git")).unwrap();
        fs::create_dir_all(dir.join("project/src")).unwrap();
        let dir = fs::canonicalize(dir).unwrap();
        let program = dir.join("bin/env.sh");
        fs::write(&program, "#!/bin/sh\nenv | grep '^CODELESS_' | sort\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            dir.join("config.toml"),
            format!(
                "[commands.env]\nrun = \"{}\"\nstdin = \"none\"\n",
                program.display()
            ),
        )
        .unwrap();
        Scratch { dir }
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

    fn file(&self, relative: &str, text: &str) -> String {
        let path = self.dir.join("project").join(relative);
        fs::write(&path, text).unwrap();
        path.display().to_string()
    }

    fn root(&self) -> String {
        self.dir.join("project").display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The lines `user.env` printed.
fn printed(session: &mut Session) -> Vec<String> {
    let handle = call(session, "user.env", json!({}));
    let job = handle["job"].as_str().unwrap().to_owned();
    let result = session
        .wait_job(&job, Some(TIMEOUT))
        .unwrap_or_else(|e| panic!("user.env: {e:?}"));
    assert_eq!(result["exit"], 0, "{result}");
    result["stdout"]
        .as_str()
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn names(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .map(|line| line.split('=').next().unwrap())
        .collect()
}

#[test]
fn all_seven_variables_have_the_values_of_a_session_with_a_socket_at_a_known_place() {
    let scratch = Scratch::new("all");
    let file = scratch.file("src/main.rs", "fn main() {\n    let x = 1;\n}\n");
    let mut session = scratch.session();
    session.set_socket(PathBuf::from("/run/codeless/work.sock"), "work".to_owned());
    call(
        &mut session,
        "nav.goto",
        json!({"path": file, "line": 2, "col": 9}),
    );
    assert_eq!(
        printed(&mut session),
        [
            "CODELESS_COL=9".to_owned(),
            format!("CODELESS_FILE={file}"),
            "CODELESS_LANG=rust".to_owned(),
            "CODELESS_LINE=2".to_owned(),
            format!("CODELESS_ROOT={}", scratch.root()),
            "CODELESS_SESSION=work".to_owned(),
            "CODELESS_SOCKET=/run/codeless/work.sock".to_owned(),
        ]
    );
}

#[test]
fn without_a_socket_the_socket_and_session_are_unset_and_the_file_stays() {
    let scratch = Scratch::new("nosocket");
    let file = scratch.file("src/main.rs", "fn main() {}\n");
    let mut session = scratch.session();
    call(&mut session, "doc.open", json!({"path": file}));
    let lines = printed(&mut session);
    assert_eq!(
        names(&lines),
        [
            "CODELESS_COL",
            "CODELESS_FILE",
            "CODELESS_LANG",
            "CODELESS_LINE",
            "CODELESS_ROOT"
        ]
    );
}

#[test]
fn a_directory_document_has_no_file_and_a_root() {
    let scratch = Scratch::new("directory");
    let mut session = scratch.session();
    session.set_socket(PathBuf::from("/run/codeless/s.sock"), "s".to_owned());
    call(
        &mut session,
        "dir.open",
        json!({"path": format!("{}/src", scratch.root())}),
    );
    let lines = printed(&mut session);
    let names = names(&lines);
    assert!(!names.contains(&"CODELESS_FILE"), "{lines:?}");
    assert!(!names.contains(&"CODELESS_LANG"), "{lines:?}");
    assert!(
        lines.contains(&format!("CODELESS_ROOT={}", scratch.root())),
        "{lines:?}"
    );
}

#[test]
fn a_results_document_has_no_file_and_a_root() {
    let scratch = Scratch::new("results");
    let file = scratch.file("src/main.rs", "fn main() {}\n");
    let mut session = scratch.session();
    call(&mut session, "doc.open", json!({"path": file}));
    session.open_list("hits", &[("main".to_owned(), format!("{file}:1"))]);
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "results");
    let lines = printed(&mut session);
    assert!(!names(&lines).contains(&"CODELESS_FILE"), "{lines:?}");
    // A list is in no directory: the root is that of the working directory.
    assert!(names(&lines).contains(&"CODELESS_ROOT"), "{lines:?}");
}

#[test]
fn a_markdown_or_plain_text_file_has_no_language() {
    let scratch = Scratch::new("lang");
    let mut session = scratch.session();
    for name in ["notes.md", "notes.txt"] {
        let file = scratch.file(name, "hello\n");
        call(&mut session, "doc.open", json!({"path": file}));
        let lines = printed(&mut session);
        assert!(
            !names(&lines).contains(&"CODELESS_LANG"),
            "{name}: {lines:?}"
        );
        assert!(
            lines.contains(&format!("CODELESS_FILE={file}")),
            "{lines:?}"
        );
    }
}

#[test]
fn session_info_reports_the_socket_name_else_the_process_id() {
    let mut session = Session::new();
    assert_eq!(
        call(&mut session, "session.info", json!({}))["name"],
        std::process::id().to_string()
    );
    session.set_socket(PathBuf::from("/run/codeless/work.sock"), "work".to_owned());
    assert_eq!(
        call(&mut session, "session.info", json!({}))["name"],
        "work"
    );
}

/// A session with `user.cat`, which echoes its standard input, declared
/// with `stdin`, and `file` open.
fn echoing(scratch: &Scratch, stdin: &str, file: &str) -> Session {
    let program = scratch.dir.join("bin/cat.sh");
    fs::write(&program, "#!/bin/sh\ncat\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        scratch.dir.join("config.toml"),
        format!(
            "[commands.cat]\nrun = \"{}\"\nstdin = \"{stdin}\"\n",
            program.display()
        ),
    )
    .unwrap();
    let mut session = scratch.session();
    call(&mut session, "doc.open", json!({"path": file}));
    session
}

fn echoed(session: &mut Session) -> Value {
    let handle = call(session, "user.cat", json!({}));
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(TIMEOUT))
        .unwrap_or_else(|e| panic!("user.cat: {e:?}"))
}

#[test]
fn stdin_document_is_doc_text_for_a_file_larger_than_a_pipe_buffer() {
    let scratch = Scratch::new("stdin-doc");
    let text: String = (0..6000)
        .map(|n| format!("line {n:05} of text\n"))
        .collect();
    let file = scratch.file("big.txt", &text);
    let mut session = echoing(&scratch, "document", &file);
    let expected = call(&mut session, "doc.text", json!({}))["text"].clone();
    let result = echoed(&mut session);
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], expected);
    assert_eq!(expected.as_str().unwrap(), text);
}

#[test]
fn stdin_selection_in_a_session_with_no_client_is_empty_and_not_an_error() {
    let scratch = Scratch::new("stdin-sel");
    let file = scratch.file("a.txt", "one\ntwo\n");
    let mut session = echoing(&scratch, "selection", &file);
    let result = echoed(&mut session);
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], "", "{result}");
}

#[test]
fn stdin_none_is_closed_not_inherited() {
    let scratch = Scratch::new("stdin-none");
    let file = scratch.file("a.txt", "one\ntwo\n");
    let mut session = echoing(&scratch, "none", &file);
    let result = echoed(&mut session);
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], "", "{result}");
}
