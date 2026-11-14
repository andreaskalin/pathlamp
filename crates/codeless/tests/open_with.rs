//! `user.open_with` on the real binary, under `serve --headless` with
//! `codeless ctl`: the platform's opener is a stub named as
//! `spawn::opener()` names it, first on the child's `PATH` (this
//! process's own environment is never set); a rule's program is a stub
//! by its absolute path. The stubs write their arguments to a file.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use codeless_platform::spawn::opener;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const SESSION: &str = "ow1";

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A private directory with the configuration, a runtime directory, the
/// fixture files and the stubs in `bin`; removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-open-with-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("run")).unwrap();
        fs::create_dir_all(dir.join("bin")).unwrap();
        let scratch = Scratch(fs::canonicalize(dir).unwrap());
        // Whatever a test does, the opener found on `PATH` is a stub.
        scratch.stub(&opener()[0], 0, "");
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// A fixture file `name`; its absolute path.
    fn file(&self, name: &str) -> String {
        let path = self.path(name);
        fs::write(&path, "text\n").unwrap();
        path.display().to_string()
    }

    /// A stub `bin/<name>` that writes its arguments to `<name>.args`,
    /// one per line, runs `extra`, and exits with `exit`; its absolute
    /// path.
    fn stub(&self, name: &str, exit: i32, extra: &str) -> String {
        let stub = self.path("bin").join(name);
        fs::write(
            &stub,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\n{extra}\nexit {exit}\n",
                self.capture(name).display()
            ),
        )
        .unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        stub.display().to_string()
    }

    fn capture(&self, stub: &str) -> PathBuf {
        self.path(&format!("{stub}.args"))
    }

    /// What the stub `name` was given.
    fn captured(&self, name: &str) -> Vec<String> {
        until(&format!("the stub {name} to run"), || {
            fs::read_to_string(self.capture(name)).ok()
        })
        .lines()
        .map(str::to_owned)
        .collect()
    }

    fn write_config(&self, text: &str) {
        fs::write(self.path("config.toml"), text).unwrap();
    }

    /// `codeless ARGS` with this configuration and runtime directory,
    /// and `bin` first on `PATH`.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = common::command(codeless());
        command
            .arg("--config")
            .arg(self.path("config.toml"))
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.0)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.path("bin").display()),
            )
            .env_remove("CODELESS_SOCKET")
            .env_remove("CODELESS_SESSION")
            .env_remove("CODELESS_CONFIG")
            .current_dir(&self.0);
        command
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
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

/// `serve --headless` on the session `ow1`; killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let child = scratch
            .command(&[
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "80x24",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch
            .path("run")
            .join("codeless")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept", || {
            assert!(server.0.try_wait().unwrap().is_none(), "exited early");
            Stream::connect(&socket).ok()
        });
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `codeless ctl --session ow1 ARGS`, which must succeed; its last line
/// as JSON.
fn ctl(scratch: &Scratch, args: &[&str]) -> Value {
    let output = scratch
        .command(&["ctl", "--session", SESSION])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.lines().last().unwrap()).unwrap()
}

#[test]
fn a_file_with_no_rule_and_one_without_an_extension_are_opened_by_the_platform_s_opener() {
    let scratch = Scratch::new();
    let words = opener();
    assert_eq!(words.len(), 1, "this test knows a one-word opener");
    scratch.stub(&words[0], 0, "");
    let _server = Server::start(&scratch);
    for name in ["paper.pdf", "README"] {
        let file = scratch.file(name);
        let result = ctl(
            &scratch,
            &["--wait", "user.open_with", &format!("path={file}")],
        );
        assert_eq!(result["exit"], 0, "{result}");
        assert_eq!(scratch.captured(&words[0]), [file]);
        fs::remove_file(scratch.capture(&words[0])).unwrap();
    }
}

#[test]
fn a_rule_whose_program_exits_3_is_a_result_with_exit_3_and_not_an_error() {
    let scratch = Scratch::new();
    let stub = scratch.stub("viewer", 3, "");
    scratch.write_config(&format!("[open_with.xyz]\nrun = \"{stub} --fit\"\n"));
    let _server = Server::start(&scratch);
    let file = scratch.file("a.xyz");
    let result = ctl(
        &scratch,
        &["--wait", "user.open_with", &format!("path={file}")],
    );
    assert_eq!(
        result,
        json!({"exit": 3, "stdout": "", "stderr": "", "truncated": false})
    );
    assert_eq!(scratch.captured("viewer"), ["--fit".to_owned(), file]);
}

#[test]
fn async_returns_while_the_program_runs_and_foreground_only_after_it_ended() {
    let scratch = Scratch::new();
    let slow = |name: &str| {
        scratch.stub(
            name,
            0,
            &format!(
                "sleep 1\ntouch '{}'",
                scratch.path(&format!("{name}.end")).display()
            ),
        )
    };
    let (a, f) = (slow("a"), slow("f"));
    scratch.write_config(&format!(
        "[open_with.aaa]\nrun = \"{a}\"\n\
         [open_with.fff]\nrun = \"{f}\"\nmode = \"foreground\"\nstdin = \"none\"\n"
    ));
    let _server = Server::start(&scratch);

    let file = scratch.file("x.aaa");
    let handle = ctl(&scratch, &["user.open_with", &format!("path={file}")]);
    assert!(
        !scratch.path("a.end").exists(),
        "async waited for the program"
    );
    let job = handle["job"].as_str().unwrap();
    let status = ctl(&scratch, &["job.status", &format!("job={job}")]);
    assert_eq!(status["state"], "running", "{status}");
    ctl(&scratch, &["job.wait", &format!("job={job}")]);
    let status = ctl(&scratch, &["job.status", &format!("job={job}")]);
    assert_eq!(status["state"], "done", "{status}");

    let file = scratch.file("x.fff");
    ctl(&scratch, &["user.open_with", &format!("path={file}")]);
    assert!(scratch.path("f.end").exists(), "foreground did not wait");
}
