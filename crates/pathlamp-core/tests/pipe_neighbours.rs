//! What nobody typed beside a file: `dir.sibling` passes over a named
//! pipe, a socket and a device, and `dir.preview` of one says what it is;
//! neither opens it. Story links-to-a-pipe.
//!
//! Every named pipe has a writer: a shell that is blocked opening it
//! until somebody opens it for reading, then leaves a marker, and goes
//! on opening it for writing. So a pipe that is opened shows, and
//! neither a command nor a job's worker is held by it.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use pathlamp_command::Error;
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

/// How long a preview job is waited for.
const TIMEOUT: Duration = Duration::from_secs(20);

/// How long the writer of a pipe that was opened has to say so.
const NOTICE: Duration = Duration::from_millis(300);

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Scratch {
    root: PathBuf,
    /// The writers: the pipe's name, the marker and the shell.
    writers: Vec<(String, PathBuf, Killed)>,
    sockets: Vec<UnixListener>,
    _temp: tempfile::TempDir,
    markers: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let temp = tempfile::Builder::new()
            .prefix("pl-near-")
            .tempdir()
            .unwrap();
        Scratch {
            root: fs::canonicalize(temp.path()).unwrap(),
            writers: Vec::new(),
            sockets: Vec::new(),
            _temp: temp,
            markers: tempfile::Builder::new()
                .prefix("pl-near-m-")
                .tempdir()
                .unwrap(),
        }
    }

    fn path(&self, name: &str) -> String {
        self.root.join(name).to_str().unwrap().to_owned()
    }

    fn file(&self, name: &str) {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "# t\n").unwrap();
    }

    fn pipe(&mut self, name: &str) {
        let pipe = self.root.join(name);
        fs::create_dir_all(pipe.parent().unwrap()).unwrap();
        let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        let marker = self.markers.path().join(self.writers.len().to_string());
        let mut shell = Command::new("/bin/sh");
        shell
            .args([
                "-c",
                ": > \"$1\"; : > \"$2\"; while :; do /bin/sleep 0.1; : > \"$1\"; done",
                "sh",
            ])
            .arg(&pipe)
            .arg(&marker)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let shell = pathlamp_platform::spawn::die_with_parent(&mut shell)
            .spawn()
            .unwrap();
        self.writers.push((name.to_owned(), marker, Killed(shell)));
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
            .map(|(name, ..)| name)
            .collect();
        assert!(opened.is_empty(), "opened: {opened:?}");
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

// `dir.sibling`.

/// Steps once from `from`: the path of the document then current.
#[track_caller]
fn step(scratch: &Scratch, from: &str, direction: &str) -> String {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path(from)}),
    );
    let result = call(&mut session, "dir.sibling", json!({"direction": direction}));
    result["location"]["path"].as_str().unwrap().to_owned()
}

/// Between `a.md` and `z.md` lie the entries `make` makes; a step from
/// either arrives at the other.
#[track_caller]
fn passes_over(make: impl FnOnce(&mut Scratch)) {
    let mut scratch = Scratch::new();
    scratch.file("a.md");
    scratch.file("z.md");
    make(&mut scratch);
    assert_eq!(step(&scratch, "a.md", "next"), scratch.path("z.md"));
    assert_eq!(step(&scratch, "z.md", "prev"), scratch.path("a.md"));
    scratch.assert_no_pipe_was_opened();
}

#[test]
fn sibling_passes_over_a_markdown_pipe() {
    passes_over(|s| s.pipe("m.md"));
}

#[test]
fn sibling_passes_over_a_pipe_with_an_unknown_extension_or_none() {
    passes_over(|s| {
        s.pipe("m");
        s.pipe("n.unknownext");
    });
}

#[test]
fn sibling_passes_over_a_symbolic_link_to_a_pipe() {
    passes_over(|s| {
        s.file(".hidden/.keep");
        s.pipe(".hidden/real");
        s.link("m.md", ".hidden/real");
        s.link("n", ".hidden/real");
    });
}

#[test]
fn sibling_passes_over_a_socket() {
    passes_over(|s| {
        s.socket("m");
        s.socket("n.md");
        s.socket("o.unknownext");
    });
}

#[test]
fn sibling_passes_over_a_device() {
    passes_over(|s| {
        s.link("m", "/dev/zero");
        s.link("n.md", "/dev/zero");
        s.link("o.unknownext", "/dev/null");
        s.link("p", "/dev/null");
    });
}

#[test]
fn sibling_with_only_such_neighbours_left_has_none() {
    let mut scratch = Scratch::new();
    scratch.file("m.md");
    for before in ["a.md", "b"] {
        scratch.pipe(before);
    }
    scratch.socket("c.md");
    scratch.link("d.md", "/dev/zero");
    for after in ["w.md", "x"] {
        scratch.pipe(after);
    }
    scratch.socket("y.md");
    scratch.link("z.md", "/dev/null");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("m.md")}),
    );
    for direction in ["next", "prev"] {
        let error = session
            .dispatch("dir.sibling", json!({"direction": direction}))
            .unwrap_err();
        assert_eq!(
            (error.code(), error.kind()),
            (1002, "dir.no_sibling"),
            "{direction}: {error}"
        );
    }
    scratch.assert_no_pipe_was_opened();
}

// `dir.preview`.

/// The preview of the only entry of the directory `list`.
fn preview(scratch: &Scratch) -> Result<Value, Error> {
    let mut session = Session::new();
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_delay", "value": 0}),
    );
    call(
        &mut session,
        "dir.open",
        json!({"path": scratch.path("list")}),
    );
    let handle = call(&mut session, "dir.preview", json!({}));
    let job = handle_job(&handle).unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// The job fails with the error of a device, saying `what` the entry is.
#[track_caller]
fn assert_says(answer: Result<Value, Error>, what: &str) {
    let error = match answer {
        Ok(preview) => panic!("a preview: {preview}"),
        Err(error) => error,
    };
    assert_eq!(
        (error.code(), error.kind()),
        (1003, "doc.unreadable"),
        "{error}"
    );
    let message = error.to_string();
    assert!(message.contains("cannot read `"), "{message}");
    assert!(message.ends_with(&format!("`: is a {what}")), "{message}");
}

#[track_caller]
fn preview_says_of_a_pipe(name: &str) {
    let mut scratch = Scratch::new();
    scratch.pipe(&format!("list/{name}"));
    assert_says(preview(&scratch), "named pipe");
    scratch.assert_no_pipe_was_opened();
}

#[test]
fn preview_says_what_a_markdown_pipe_is() {
    preview_says_of_a_pipe("p.md");
}

#[test]
fn preview_says_what_a_pipe_with_an_unknown_extension_is() {
    preview_says_of_a_pipe("p.unknownext");
}

#[test]
fn preview_says_what_a_pipe_without_an_extension_is() {
    preview_says_of_a_pipe("p");
}

#[test]
fn preview_says_what_an_image_that_is_a_pipe_is() {
    preview_says_of_a_pipe("p.png");
}

#[test]
fn preview_says_what_a_symbolic_link_to_a_pipe_leads_to() {
    let mut scratch = Scratch::new();
    scratch.file("list/.keep");
    scratch.pipe("real");
    scratch.link("list/way.md", "../real");
    assert_says(preview(&scratch), "named pipe");
    scratch.assert_no_pipe_was_opened();
}

#[test]
fn preview_says_what_a_socket_is() {
    for name in ["list/s", "list/s.md", "list/s.unknownext", "list/s.png"] {
        let mut scratch = Scratch::new();
        scratch.file("list/.keep");
        scratch.socket(name);
        assert_says(preview(&scratch), "socket");
    }
}

#[test]
fn preview_says_what_a_device_is() {
    for name in ["list/z", "list/z.md", "list/z.unknownext", "list/z.png"] {
        let scratch = Scratch::new();
        scratch.file("list/.keep");
        scratch.link(name, "/dev/zero");
        assert_says(preview(&scratch), "device");
    }
}
