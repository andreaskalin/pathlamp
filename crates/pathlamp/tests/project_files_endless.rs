//! A file that says it is regular and has no bytes, and that gives them
//! without end (`/proc/self/pagemap`), is refused with an error that says
//! so; a small file of that kind, and a pipe of any length that the
//! reader names, are read. Linux only: other systems have no `/proc` of
//! this form. Story project-files-looked-at-first, settled after the
//! review.
#![cfg(target_os = "linux")]

mod common;
mod project_files_common;

use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::process::{Command, Stdio};

use project_files_common::{Killed, Project};
use serde_json::{Value, json};

const SAYS: &str = "has no end that pathlamp can see";

/// A project with `endless.md` and `list/endless.md`, links to the file
/// without an end, and `main.md`, a document that links to the first.
fn project() -> Project {
    let project = Project::new();
    project.write("project/main.md", "[go](endless.md)\n");
    fs::create_dir(project.root.join("list")).unwrap();
    for name in ["endless.md", "list/endless.md"] {
        symlink("/proc/self/pagemap", project.root.join(name)).unwrap();
    }
    project
}

#[track_caller]
fn assert_says_so(answer: &Value) {
    let error = &answer["error"];
    assert_eq!(error["code"], 1003, "{answer}");
    assert_eq!(error["data"]["kind"], "doc.unreadable", "{answer}");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains(SAYS), "{answer}");
}

#[test]
fn doc_open_and_the_commands_that_only_read_say_that_there_is_no_end() {
    for method in ["doc.open", "doc.parse", "doc.text", "doc.outline"] {
        let project = project();
        let path = project.root.join("endless.md");
        let (answers, _) = project.batch(&[(method, json!({ "path": path }))]);
        assert_says_so(&answers[0]);
    }
}

#[test]
fn render_says_that_there_is_no_end() {
    let ended = project().pathlamp(&["render", "endless.md"], "");
    assert_eq!(ended.code, Some(1), "{}", ended.stderr);
    assert_eq!(ended.stdout, "");
    assert!(ended.stderr.contains(SAYS), "{}", ended.stderr);
}

#[test]
fn follow_says_that_there_is_no_end() {
    let project = project();
    let open = ("doc.open", json!({"path": project.root.join("main.md")}));
    let (links, _) = project.batch(&[open.clone(), ("doc.links", json!({}))]);
    let id = links[1]["result"]["links"][0]["id"].clone();
    assert!(id.is_string(), "{}", links[1]);
    let (answers, _) = project.batch(&[open, ("nav.follow", json!({ "link": id }))]);
    assert_says_so(&answers[1]);
}

/// As an ignore file it is over the limit of those.
#[test]
fn an_ignore_file_without_an_end_is_left_out_with_the_message() {
    let project = project();
    let path = project.root.join(".gitignore");
    symlink("/proc/self/pagemap", &path).unwrap();
    let ended = project.pathlamp(&["run", "--wait", "search.files", "pattern="], "");
    assert_eq!(ended.result()["files"], 1, "{}", ended.stdout);
    ended.assert_names_once(&path);
}

// What stays as it is.

/// Enter goes by the path the link leads to, which has no extension: the
/// first block has a NUL, so the file is refused as binary before it is
/// read. Either error will do.
#[test]
fn guard_enter_in_a_list_answers_with_an_error() {
    let project = project();
    let (answers, _) = project.batch(&[
        ("doc.open", json!({"path": project.root.join("list")})),
        ("nav.update", json!({"line": 1})),
        ("dir.enter", json!({})),
    ]);
    let message = answers[2]["error"]["message"].as_str().unwrap();
    assert_eq!(answers[2]["error"]["code"], 1003, "{}", answers[2]);
    assert!(
        message.contains("is a binary file") || message.contains(SAYS),
        "{message}"
    );
}

/// The size of the second is said to be 0 too, and that of the first
/// outside a container.
#[test]
fn guard_a_small_file_of_that_kind_is_shown() {
    let project = project();
    assert_eq!(fs::metadata("/proc/self/status").unwrap().len(), 0);
    for (file, word) in [
        ("/proc/cpuinfo", "processor"),
        ("/proc/self/status", "Pid:"),
    ] {
        let link = project.root.join("small.txt");
        let _ = fs::remove_file(&link);
        symlink(file, &link).unwrap();
        for path in [file, "small.txt"] {
            let ended = project.pathlamp(&["render", path], "");
            assert_eq!(ended.code, Some(0), "{path}: {}", ended.stderr);
            assert!(ended.stdout.contains(word), "{path}: {}", ended.stdout);
        }
    }
}

/// More than a file without a size may give: 20 MB in 200 lines.
fn long_text() -> String {
    ("x".repeat(99_999) + "\n").repeat(200)
}

#[test]
fn guard_a_long_file_that_says_its_size_is_read() {
    let project = project();
    project.write("project/long.txt", &long_text());
    let ended = project.pathlamp(&["run", "doc.open", "path=long.txt"], "");
    assert_eq!(ended.result()["blocks"], 200);
}

#[test]
fn guard_standard_input_of_any_length_is_read() {
    let ended = project().pathlamp(&["run", "doc.open", "path=-"], &long_text());
    assert_eq!(ended.result()["blocks"], 200);
}

/// A pipe's size is 0 as well.
#[test]
fn guard_a_named_pipe_of_any_length_is_read() {
    let project = project();
    let pipe = project.root.join("typed");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    project.write("long", &long_text());
    let _writer = Killed(
        common::command("/bin/sh")
            .args(["-c", "exec cat \"$1\" > \"$2\"", "sh"])
            .arg(project.up.join("long"))
            .arg(&pipe)
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let ended = project.pathlamp(&["run", "doc.open", "path=typed"], "");
    assert_eq!(ended.result()["blocks"], 200);
}

/// `<(command)`, which is a path of the shell's.
#[test]
fn guard_a_process_substitution_of_any_length_is_read() {
    let project = project();
    project.write("long", &long_text());
    let (out, script) = (
        project.beside("out"),
        "ulimit -c 0; ulimit -v 600000; \"$1\" run doc.open path=<(cat \"$2\")",
    );
    let mut shell = Killed(
        common::command("bash")
            .args(["-c", script, "bash", env!("CARGO_BIN_EXE_pathlamp")])
            .arg(project.up.join("long"))
            .env("XDG_STATE_HOME", project.beside("state"))
            .env("XDG_CACHE_HOME", project.beside("cache"))
            .stdin(Stdio::null())
            .stdout(File::create(&out).unwrap())
            .spawn()
            .unwrap(),
    );
    let give_up = std::time::Instant::now() + project_files_common::LIMIT;
    while shell.0.try_wait().unwrap().is_none() {
        assert!(std::time::Instant::now() < give_up, "it did not end");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let answer: Value = serde_json::from_slice(&fs::read(&out).unwrap()).unwrap();
    assert_eq!(answer["blocks"], 200, "{answer}");
}
