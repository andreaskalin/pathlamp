//! The viewer's first `doc.opened` hook: the run for the file named on
//! the command line has the control socket in its environment, as every
//! later run does. The real binary in a PTY, with a hook that writes
//! what it was given to a file.

#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use codeless_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

/// Generous, so a loaded machine does not fail a test; every wait ends
/// as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A private directory with a runtime directory (`run`), the
/// configuration declaring the hook, the hook program and two
/// documents; removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-vhook-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("run")).unwrap();
        let scratch = Scratch(fs::canonicalize(dir).unwrap());
        fs::write(scratch.path("one.txt"), "first document\n").unwrap();
        fs::write(scratch.path("two.txt"), "second document\n").unwrap();
        let program = scratch.path("on-open");
        // One line per run, written at once: the file, then the two
        // variables, `-` when unset.
        fs::write(
            &program,
            format!(
                "#!/bin/sh\nprintf '%s\\t%s\\t%s\\n' \"$CODELESS_FILE\" \
                 \"${{CODELESS_SOCKET--}}\" \"${{CODELESS_SESSION--}}\" >> '{}'\n",
                scratch.got().display()
            ),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            scratch.config(),
            format!("[hooks.\"doc.opened\"]\nrun = \"{}\"\n", program.display()),
        )
        .unwrap();
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn config(&self) -> PathBuf {
        self.path("config.toml")
    }

    /// What the hook writes.
    fn got(&self) -> PathBuf {
        self.path("got")
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.path("run")
            .join("codeless")
            .join(format!("{session}.sock"))
    }

    /// The socket files left in the runtime directory.
    fn sockets(&self) -> Vec<PathBuf> {
        fs::read_dir(self.path("run").join("codeless"))
            .map(|dir| {
                dir.map(|entry| entry.unwrap().path())
                    .filter(|path| path.extension().is_some_and(|e| e == "sock"))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `sh -c` running `before` then codeless with this configuration
    /// and runtime directory, `args` after it, in a PTY.
    fn spawn(&self, before: &str, args: &str) -> Harness {
        let line = format!(
            "{before}exec env PATH=/usr/bin:/bin XDG_RUNTIME_DIR='{}' '{}' --no-query --config '{}' {args}",
            self.path("run").display(),
            codeless().display(),
            self.config().display(),
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap()
    }

    /// The hook runs so far, once one of them was for `file`: the
    /// file, the socket and the session of each.
    fn runs(&self, file: &Path) -> Vec<[String; 3]> {
        let file = file.display().to_string();
        until("the hook to run", || {
            let text = fs::read_to_string(self.got()).ok()?;
            let runs: Vec<[String; 3]> = text
                .lines()
                .map(|line| {
                    let fields: Vec<&str> = line.split('\t').collect();
                    [0, 1, 2].map(|n| fields.get(n).copied().unwrap_or("").to_owned())
                })
                .collect();
            (text.ends_with('\n') && runs.iter().any(|run| run[0] == file)).then_some(runs)
        })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `session.info` over the socket at `socket`.
fn session_info(socket: &Path) -> Value {
    let stream = until("the socket to accept", || Stream::connect(socket).ok());
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut writer = stream;
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "session.info", "params": {}});
    writeln!(writer, "{request}").unwrap();
    writer.flush().unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let response: Value = serde_json::from_str(&line).unwrap();
    assert!(response.get("error").is_none(), "{response}");
    response["result"].clone()
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn the_hook_of_the_file_on_the_command_line_has_the_socket_and_the_session() {
    let scratch = Scratch::new();
    let document = scratch.path("one.txt");
    let harness = scratch.spawn("", &format!("--session h1 '{}'", document.display()));
    let socket = scratch.socket("h1");
    let info = session_info(&socket);
    let runs = scratch.runs(&document);
    let first = &runs[0];
    assert_eq!(first[0], document.display().to_string(), "{runs:?}");
    assert_eq!(first[1], socket.display().to_string(), "{runs:?}");
    assert_eq!(first[2], info["name"].as_str().unwrap(), "{info}");
    assert_eq!(first[2], "h1");
    quit(&harness);
}

#[test]
fn with_several_files_every_hook_from_the_first_on_has_the_socket_and_the_session() {
    let scratch = Scratch::new();
    let one = scratch.path("one.txt");
    let two = scratch.path("two.txt");
    let harness = scratch.spawn(
        "",
        &format!("--session h2 '{}' '{}'", one.display(), two.display()),
    );
    let socket = scratch.socket("h2");
    let info = session_info(&socket);
    let runs = scratch.runs(&one);
    for run in &runs {
        assert_eq!(run[1], socket.display().to_string(), "{runs:?}");
        assert_eq!(run[2], info["name"].as_str().unwrap(), "{runs:?}");
    }
    quit(&harness);
}

#[test]
fn a_file_that_cannot_be_opened_exits_1_and_leaves_no_socket_file() {
    let scratch = Scratch::new();
    let missing = scratch.path("missing.txt");
    let harness = scratch.spawn("", &format!("--session h3 '{}'", missing.display()));
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let screen = harness.screen();
    assert_eq!(status.exit_code(), 1, "{screen}");
    assert!(screen.contains("missing.txt"), "{screen}");
    assert_eq!(scratch.sockets(), Vec::<PathBuf>::new());
}

#[test]
fn f_on_a_pipe_that_fits_prints_and_leaves_no_socket_file() {
    let scratch = Scratch::new();
    let harness = scratch.spawn("printf 'piped line\\n' | ", "-F --session h4");
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let screen = harness.screen();
    assert_eq!(status.exit_code(), 0, "{screen}");
    assert_eq!(screen.rows()[0], "piped line", "{screen}");
    assert_eq!(scratch.sockets(), Vec::<PathBuf>::new());
}

#[test]
fn with_no_socket_the_hook_runs_without_the_two_variables() {
    let scratch = Scratch::new();
    let document = scratch.path("one.txt");
    let harness = scratch.spawn("", &format!("--no-socket '{}'", document.display()));
    let runs = scratch.runs(&document);
    assert_eq!(
        runs[0],
        [document.display().to_string(), "-".into(), "-".into()],
        "{runs:?}"
    );
    assert_eq!(scratch.sockets(), Vec::<PathBuf>::new());
    quit(&harness);
}

#[test]
fn a_file_opened_from_the_directory_pane_runs_the_hook_too() {
    let scratch = Scratch::new();
    let one = scratch.path("one.txt");
    let two = scratch.path("two.txt");
    let harness = scratch.spawn("", &format!("--session h5 '{}'", one.display()));
    scratch.runs(&one);
    harness.send_keys("-").unwrap();
    until("the directory pane", || {
        harness.screen().contains("two.txt").then_some(())
    });
    harness.send_keys("j").unwrap();
    harness.send_keys("\r").unwrap();
    let runs = scratch.runs(&two);
    assert!(
        runs.iter().any(|run| run[0] == two.display().to_string()),
        "{runs:?}"
    );
    quit(&harness);
}
