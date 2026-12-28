//! A target that nobody typed (a link in a document, a path written in
//! its text, an entry of a directory list) and that is a named pipe, a
//! socket or a device is refused at once and not opened; a path the
//! reader types is read as before. Story links-to-a-pipe.
//!
//! The commands run in `pathlamp run --batch`, a child with a time
//! limit that is killed and reaped, so that a read that never ends
//! leaves no thread and no process behind. Every named pipe has a
//! writer waiting: a shell that is blocked opening it until somebody
//! opens it for reading, and that then leaves a marker. So a pipe that
//! is opened shows, and the open does not hang.
#![cfg(unix)]

mod common;

use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

/// A program that has not ended by now is taken never to.
const LIMIT: Duration = Duration::from_secs(20);

/// How long the waiting writer of a pipe that was opened has to say so.
const NOTICE: Duration = Duration::from_millis(300);

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A project: a temporary directory with `.git`, and what is in it.
struct Project {
    root: PathBuf,
    /// The waiting writers: the pipe, the marker and the shell.
    writers: Vec<(PathBuf, PathBuf, Killed)>,
    sockets: Vec<UnixListener>,
    _temp: tempfile::TempDir,
    /// The writers' markers, outside the project.
    markers: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pl-pipe-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        fs::create_dir(root.join(".git")).unwrap();
        Project {
            root,
            writers: Vec::new(),
            sockets: Vec::new(),
            _temp: temp,
            markers: tempfile::Builder::new()
                .prefix("pl-pipe-m-")
                .tempdir()
                .unwrap(),
        }
    }

    fn path(&self, name: &str) -> String {
        self.root.join(name).to_str().unwrap().to_owned()
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A named pipe with a writer waiting for a reader.
    fn pipe(&mut self, name: &str) {
        let pipe = self.root.join(name);
        fs::create_dir_all(pipe.parent().unwrap()).unwrap();
        let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        let marker = self.markers.path().join(self.writers.len().to_string());
        let shell = common::command("/bin/sh")
            .args(["-c", ": > \"$1\"; : > \"$2\"", "sh"])
            .arg(&pipe)
            .arg(&marker)
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        self.writers.push((pipe, marker, Killed(shell)));
    }

    fn socket(&mut self, name: &str) {
        self.sockets
            .push(UnixListener::bind(self.root.join(name)).unwrap());
    }

    fn link(&self, name: &str, to: &str) {
        symlink(to, self.root.join(name)).unwrap();
    }

    fn assert_no_pipe_was_opened(&self) {
        std::thread::sleep(NOTICE);
        let opened: Vec<_> = self
            .writers
            .iter()
            .filter(|(_, marker, _)| marker.exists())
            .map(|(pipe, ..)| pipe)
            .collect();
        assert!(opened.is_empty(), "opened: {opened:?}");
    }

    /// The answers to `requests`, one for each, from one session.
    fn batch(&self, requests: &[(&str, Value)]) -> Vec<Value> {
        let input: String = requests
            .iter()
            .enumerate()
            .map(|(id, (method, params))| {
                let request =
                    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
                format!("{request}\n")
            })
            .collect();
        let output = self.markers.path().join("answers");
        let mut command = common::pathlamp();
        command
            .args(["run", "--batch"])
            .current_dir(&self.root)
            .stdin(Stdio::piped())
            .stdout(fs::File::create(&output).unwrap())
            .stderr(Stdio::null());
        let mut child = Killed(command.spawn().unwrap());
        child
            .0
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let give_up = Instant::now() + LIMIT;
        while child.0.try_wait().unwrap().is_none() {
            assert!(
                Instant::now() < give_up,
                "the program did not end: {requests:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let answers: Vec<Value> = fs::read_to_string(&output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(answers.len(), requests.len(), "{answers:?}");
        answers
    }

    /// `doc.links check=true` of `main`, whose text is `text`: each
    /// link's target and `broken`.
    fn checked(&self, main: &str, text: &str) -> Vec<(String, Option<bool>)> {
        self.write(main, text);
        let answers = self.batch(&[("doc.links", json!({"path": self.path(main), "check": true}))]);
        answers[0]["result"]["links"]
            .as_array()
            .unwrap_or_else(|| panic!("{}", answers[0]))
            .iter()
            .map(|l| {
                (
                    l["target"].as_str().unwrap().to_owned(),
                    l["broken"].as_bool(),
                )
            })
            .collect()
    }

    /// The answer to `nav.follow` of the only link of `main`.
    fn follow_in(&self, main: &str, text: &str) -> Value {
        self.write(main, text);
        let open = ("doc.open", json!({"path": self.path(main)}));
        let asked = ("doc.links", json!({}));
        let links = self.batch(&[open.clone(), asked.clone()]);
        let id = links[1]["result"]["links"][0]["id"].clone();
        assert!(id.is_string(), "no link in {text:?}: {}", links[1]);
        // An implicit link is known to a session that has been asked for
        // the links.
        self.batch(&[open, asked, ("nav.follow", json!({ "link": id }))])
            .remove(2)
    }

    fn follow(&self, target: &str) -> Value {
        self.follow_in("main.md", &format!("[go]({target})\n"))
    }

    /// The answer to `dir.enter` on the only entry of the directory
    /// `list`.
    fn enter(&self) -> Value {
        self.batch(&[
            ("doc.open", json!({"path": self.path("list")})),
            ("nav.update", json!({"line": 1})),
            ("dir.enter", json!({})),
        ])
        .remove(2)
    }
}

/// The error of a device, saying `what` the target `name` is.
#[track_caller]
fn assert_refused(answer: &Value, what: &str) {
    let error = &answer["error"];
    assert_eq!(error["code"], 1003, "{answer}");
    assert_eq!(error["data"]["kind"], "doc.unreadable", "{answer}");
    let message = error["message"].as_str().unwrap();
    assert!(message.starts_with("cannot read `"), "{answer}");
    assert!(message.ends_with(&format!("`: is a {what}")), "{answer}");
    let path = error["data"]["path"].as_str().unwrap();
    assert!(message.contains(path), "{answer}");
}

#[track_caller]
fn assert_all_broken(links: &[(String, Option<bool>)], targets: &[&str]) {
    let expected: Vec<_> = targets
        .iter()
        .map(|t| ((*t).to_owned(), Some(true)))
        .collect();
    assert_eq!(links, expected);
}

fn markdown_links(targets: &[&str]) -> String {
    targets
        .iter()
        .map(|t| format!("[go]({t})\n"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `doc.links check=true` of a document that links to `targets`, each a
/// pipe of its own.
#[track_caller]
fn pipes_are_broken(targets: &[&str]) {
    let mut project = Project::new();
    for target in targets {
        project.pipe(target.split('#').next().unwrap());
    }
    let links = project.checked("main.md", &markdown_links(targets));
    assert_all_broken(&links, targets);
    project.assert_no_pipe_was_opened();
}

// `doc.links check=true`.

#[test]
fn check_says_broken_of_a_link_to_a_pipe() {
    pipes_are_broken(&["p.md", "p.unknownext", "p"]);
}

#[test]
fn check_says_broken_of_a_link_to_a_heading_in_a_pipe() {
    pipes_are_broken(&["p.md#x", "q.unknownext#x", "r#x"]);
}

#[test]
fn check_says_broken_of_a_link_to_a_socket() {
    let mut project = Project::new();
    for name in ["s.md", "s.unknownext", "s"] {
        project.socket(name);
    }
    let targets = ["s.md", "s.unknownext", "s", "s.md#x", "s#x"];
    let links = project.checked("main.md", &markdown_links(&targets));
    assert_all_broken(&links, &targets);
}

#[test]
fn check_says_broken_of_a_link_to_a_device() {
    let project = Project::new();
    project.link("zero.md", "/dev/zero");
    project.link("zero", "/dev/zero");
    project.link("null.unknownext", "/dev/null");
    let targets = [
        "zero.md",
        "zero",
        "null.unknownext",
        "/dev/null",
        "/dev/zero",
        "zero.md#x",
        "zero#x",
        "/dev/null#x",
    ];
    let links = project.checked("main.md", &markdown_links(&targets));
    assert_all_broken(&links, &targets);
}

#[test]
fn check_says_broken_of_a_link_through_a_symbolic_link_to_a_pipe() {
    let mut project = Project::new();
    project.pipe("real");
    project.pipe("other");
    project.link("way.md", "real");
    project.link("round.md", "other");
    let targets = ["way.md", "round.md#x"];
    let links = project.checked("main.md", &markdown_links(&targets));
    assert_all_broken(&links, &targets);
    project.assert_no_pipe_was_opened();
}

#[test]
fn check_says_broken_of_an_image_that_is_no_file() {
    let mut project = Project::new();
    project.pipe("pipe.png");
    project.socket("socket.png");
    project.link("zero.png", "/dev/zero");
    let targets = ["pipe.png", "socket.png", "zero.png"];
    let text: String = targets.iter().map(|t| format!("![x]({t})\n\n")).collect();
    let links = project.checked("main.md", &text);
    assert_all_broken(&links, &targets);
    project.assert_no_pipe_was_opened();
}

#[test]
fn check_says_broken_of_a_path_written_in_prose_that_is_a_pipe() {
    let mut project = Project::new();
    project.pipe("data/p.md");
    let links = project.checked("main.md", "See data/p.md for it.\n");
    assert_all_broken(&links, &["data/p.md"]);
    project.assert_no_pipe_was_opened();
}

#[test]
fn check_says_broken_of_a_path_written_in_a_source_file_that_is_a_pipe() {
    let mut project = Project::new();
    project.pipe("data/p.md");
    let links = project.checked("main.rs", "// See data/p.md for it.\nfn main() {}\n");
    assert_all_broken(&links, &["data/p.md"]);
    project.assert_no_pipe_was_opened();
}

// `nav.follow`.

#[track_caller]
fn follow_refuses_a_pipe(name: &str, target: &str) {
    let mut project = Project::new();
    project.pipe(name);
    assert_refused(&project.follow(target), "named pipe");
    project.assert_no_pipe_was_opened();
}

#[test]
fn follow_refuses_a_link_to_a_markdown_pipe() {
    follow_refuses_a_pipe("p.md", "p.md");
}

#[test]
fn follow_refuses_a_link_to_a_heading_in_a_markdown_pipe() {
    follow_refuses_a_pipe("p.md", "p.md#x");
}

#[test]
fn follow_refuses_a_link_to_a_pipe_with_an_unknown_extension() {
    follow_refuses_a_pipe("p.unknownext", "p.unknownext");
    follow_refuses_a_pipe("p.unknownext", "p.unknownext#x");
}

#[test]
fn follow_refuses_a_link_to_a_pipe_without_an_extension() {
    follow_refuses_a_pipe("p", "p");
    follow_refuses_a_pipe("p", "p#x");
}

#[test]
fn follow_refuses_a_link_to_a_line_of_a_pipe() {
    follow_refuses_a_pipe("p.md", "p.md:3");
}

#[test]
fn follow_refuses_a_link_through_a_symbolic_link_to_a_pipe() {
    let mut project = Project::new();
    project.pipe("real");
    project.link("way.md", "real");
    assert_refused(&project.follow("way.md"), "named pipe");
    project.assert_no_pipe_was_opened();
}

#[test]
fn follow_refuses_a_link_to_a_socket() {
    let mut project = Project::new();
    for name in ["s.md", "s.unknownext", "s"] {
        project.socket(name);
    }
    for target in ["s.md", "s.unknownext", "s", "s.md#x", "s#x"] {
        assert_refused(&project.follow(target), "socket");
    }
}

#[test]
fn follow_refuses_a_link_to_a_device() {
    let project = Project::new();
    project.link("zero.md", "/dev/zero");
    project.link("zero.unknownext", "/dev/zero");
    project.link("zero", "/dev/zero");
    for target in [
        "zero.md",
        "zero.md#x",
        "zero.unknownext",
        "zero",
        "zero#x",
        "/dev/zero",
        "/dev/null",
        "/dev/null#x",
    ] {
        assert_refused(&project.follow(target), "device");
    }
}

#[test]
fn follow_refuses_an_image_that_is_a_pipe() {
    let mut project = Project::new();
    project.pipe("pipe.png");
    assert_refused(
        &project.follow_in("main.md", "![x](pipe.png)\n"),
        "named pipe",
    );
    project.assert_no_pipe_was_opened();
}

#[test]
fn follow_refuses_an_image_that_is_a_socket_or_a_device() {
    let mut project = Project::new();
    project.socket("socket.png");
    project.link("zero.png", "/dev/zero");
    assert_refused(
        &project.follow_in("main.md", "![x](socket.png)\n"),
        "socket",
    );
    assert_refused(&project.follow_in("main.md", "![x](zero.png)\n"), "device");
}

#[test]
fn follow_refuses_a_path_written_in_prose_that_is_a_pipe() {
    let mut project = Project::new();
    project.pipe("data/p.md");
    let answer = project.follow_in("main.md", "See data/p.md for it.\n");
    assert_refused(&answer, "named pipe");
    project.assert_no_pipe_was_opened();
}

// `dir.enter`: Enter on an entry of a directory list.

#[track_caller]
fn enter_refuses_a_pipe(name: &str) {
    let mut project = Project::new();
    project.pipe(&format!("list/{name}"));
    assert_refused(&project.enter(), "named pipe");
    project.assert_no_pipe_was_opened();
}

#[test]
fn enter_refuses_a_markdown_pipe_in_a_list() {
    enter_refuses_a_pipe("p.md");
}

#[test]
fn enter_refuses_a_pipe_with_an_unknown_extension_or_none_in_a_list() {
    enter_refuses_a_pipe("p.unknownext");
    enter_refuses_a_pipe("p");
}

#[test]
fn enter_refuses_an_image_that_is_a_pipe_in_a_list() {
    enter_refuses_a_pipe("p.png");
}

#[test]
fn enter_refuses_a_symbolic_link_to_a_pipe_in_a_list() {
    let mut project = Project::new();
    project.pipe("real");
    project.write("list/.keep", "");
    project.link("list/way.md", "../real");
    assert_refused(&project.enter(), "named pipe");
    project.assert_no_pipe_was_opened();
}

#[test]
fn enter_refuses_a_socket_in_a_list() {
    let mut project = Project::new();
    project.write("list/.keep", "");
    project.socket("list/s");
    assert_refused(&project.enter(), "socket");
}

#[test]
fn enter_refuses_a_device_in_a_list() {
    for name in ["list/zero", "list/zero.md", "list/zero.png"] {
        let project = Project::new();
        project.write("list/.keep", "");
        project.link(name, "/dev/zero");
        assert_refused(&project.enter(), "device");
    }
}

// What stays as it was.

/// A pipe the reader names, with `# Typed` written to it.
fn typed_pipe(method: &str) -> Value {
    let project = Project::new();
    let pipe = project.path("typed");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let _writer = Killed(
        common::command("/bin/sh")
            .args(["-c", "printf '# Typed\\n' > \"$1\"", "sh", &pipe])
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    project
        .batch(&[(method, json!({ "path": pipe })), ("doc.text", json!({}))])
        .remove(0)
}

#[test]
fn guard_a_typed_pipe_is_read_by_parse_open_and_goto() {
    for method in ["doc.parse", "doc.open", "nav.goto"] {
        let answer = typed_pipe(method);
        assert!(answer.get("result").is_some(), "{method}: {answer}");
    }
}

#[test]
fn guard_a_substitution_is_rendered() {
    let project = Project::new();
    let output = project.markers.path().join("rendered");
    let mut command = common::command("bash");
    command
        .args(["-c", "exec \"$0\" render <(printf '# Substituted\\n')"])
        .arg(env!("CARGO_BIN_EXE_pathlamp"))
        .stdin(Stdio::null())
        .stdout(fs::File::create(&output).unwrap());
    let mut child = Killed(command.spawn().unwrap());
    let give_up = Instant::now() + LIMIT;
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < give_up, "the program did not end");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(status.success());
    let text = fs::read_to_string(&output).unwrap();
    assert!(text.contains("Substituted"), "{text}");
}

/// The viewer on a pipe the reader names, with `others` after it on the
/// command line, until it shows what was written to the pipe. Several
/// files are behind a list, and the first is opened by following its
/// entry (`nav.follow`): the reader named it. A change of the pipe after
/// that does not hold the viewer: `q` ends it.
fn viewer_shows_a_named_pipe(others: &[&str]) {
    let project = Project::new();
    project.write("other.txt", "other\n");
    // Named `.md`, so that the pipe is opened once: a name that does not
    // say its kind is read to learn it, and then read again.
    let pipe = project.path("typed.md");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let _writer = Killed(
        common::command("/bin/sh")
            .args(["-c", "printf 'From the pipe\\n' > \"$1\"", "sh", &pipe])
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let touched_pipe = pipe.clone();
    let mut arguments = vec!["--no-socket".to_owned(), pipe];
    arguments.extend(others.iter().map(|name| project.path(name)));
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let harness = Harness::spawn(
        Path::new(env!("CARGO_BIN_EXE_pathlamp")),
        &arguments,
        Size { cols: 80, rows: 24 },
        Options::default(),
    )
    .unwrap();
    harness
        .wait_for(|screen| screen.contains("From the pipe"), LIMIT)
        .unwrap();
    // What the watcher sees as a change, and the time it takes to say so.
    let touched = Command::new("touch").arg(&touched_pipe).status().unwrap();
    assert!(touched.success());
    std::thread::sleep(NOTICE);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(LIMIT).unwrap().exit_code(), 0);
}

/// The file watcher asks for a reload when a pipe changes, and reading it
/// is a change; its writer is gone by then.
#[test]
fn a_reload_of_a_pipe_is_refused_and_leaves_the_document() {
    let project = Project::new();
    let pipe = project.path("typed.md");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let _writer = Killed(
        common::command("/bin/sh")
            .args(["-c", "printf 'From the pipe\\n' > \"$1\"", "sh", &pipe])
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let answers = project.batch(&[
        ("doc.open", json!({ "path": pipe })),
        ("doc.reload", json!({ "path": pipe })),
        ("doc.text", json!({})),
    ]);
    assert!(answers[0].get("result").is_some(), "{}", answers[0]);
    assert_refused(&answers[1], "named pipe");
    assert!(
        answers[2].to_string().contains("From the pipe"),
        "{}",
        answers[2]
    );
}

#[test]
fn guard_a_named_pipe_is_shown_by_the_viewer() {
    viewer_shows_a_named_pipe(&[]);
}

#[test]
fn guard_a_named_pipe_first_of_two_files_is_shown_by_the_viewer() {
    viewer_shows_a_named_pipe(&["other.txt"]);
}

#[test]
fn guard_links_to_files_and_directories_are_followed_also_through_a_symbolic_link() {
    let project = Project::new();
    project.write("dir/a.md", "# Head\n");
    project.link("way.md", "dir/a.md");
    project.link("round", "dir");
    let targets = [
        "dir/a.md",
        "dir/a.md#head",
        "way.md",
        "way.md#head",
        "dir",
        "round",
    ];
    let links = project.checked("main.md", &markdown_links(&targets));
    let unbroken: Vec<_> = targets
        .iter()
        .map(|t| ((*t).to_owned(), Some(false)))
        .collect();
    assert_eq!(links, unbroken);
    for (target, kind) in [
        ("way.md#head", "location"),
        ("dir", "directory"),
        ("round", "directory"),
    ] {
        let answer = project.follow(target);
        assert_eq!(answer["result"]["kind"], kind, "{target}: {answer}");
    }
}
