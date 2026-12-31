//! An application opened with `user.open_with` lives on when the viewer
//! has ended, however that ended, and may write then; and how its opener
//! ended is said while the viewer runs. The platform's opener is a
//! stand-in named as `spawn::opener()` names it, first on the viewer's own
//! `PATH`: the real one is never started.

#![cfg(unix)]

mod common;
mod signals_common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Instant;

use pathlamp_platform::signals::{Signal, send};
use pathlamp_platform::spawn::opener;
use signals_common::{SIZE, TIMEOUT, Viewer, start};

/// Stays until the file `go` is there, as an opener does that runs the
/// application itself. Then a program writes a line to its standard output,
/// another one to its standard error, and `ended` gets their exit statuses:
/// 141 for one that SIGPIPE ended. It gives up after a minute.
const STAYS: &str = r#"
: > started
n=0
until [ -e go ]; do
  n=$((n + 1)); [ $n -lt 1200 ] || exit 1
  sleep 0.05
done
sh -c 'echo written; exit 0'; out=$?
sh -c 'echo written >&2; exit 0'; err=$?
echo "$out $err" > ended.new
mv ended.new ended
"#;

/// A directory with a document, the settings and the programs in `bin`;
/// removed on drop.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    /// `O` opens the document `doc.txt` with `user.open_with`; `rules` are
    /// further settings.
    fn new(rules: &str) -> Scratch {
        let dir = common::scratch("oo-", "/run/pathlamp/1234567.sock");
        let root = fs::canonicalize(dir.path()).unwrap();
        for name in ["run", "bin"] {
            fs::create_dir(root.join(name)).unwrap();
        }
        fs::write(root.join("doc.txt"), "the document\n").unwrap();
        fs::write(
            root.join("config.toml"),
            format!("{rules}\n[keys.document]\n\"O\" = \"user.open_with\"\n"),
        )
        .unwrap();
        let scratch = Scratch { root, _dir: dir };
        scratch.program(&opener()[0], "exit 9");
        scratch
    }

    /// The program `bin/<name>`, which runs `body` in the directory.
    fn program(&self, name: &str, body: &str) {
        let path = self.root.join("bin").join(name);
        let text = format!(
            "#!/bin/sh\ncd '{}' || exit 1\n{body}\n",
            self.root.display()
        );
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The viewer on the document, which is on the screen.
    fn viewer(&self) -> Viewer {
        let path = |name: &str| self.root.join(name).display().to_string();
        let (config, document) = (path("config.toml"), path("doc.txt"));
        let env = [
            ("PATH", format!("{}:/usr/bin:/bin", path("bin"))),
            ("XDG_RUNTIME_DIR", path("run")),
        ]
        .map(|(name, value)| (name.to_owned(), value));
        let args = ["--no-query", "--config", &config, &document];
        let viewer = start(&args, &env, SIZE);
        viewer.wait_for("the document");
        viewer
    }

    /// The file `name` once it is there.
    #[track_caller]
    fn wait_for(&self, name: &str) -> String {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            if let Ok(text) = fs::read_to_string(self.root.join(name)) {
                return text;
            }
            assert!(Instant::now() < give_up, "no file `{name}`");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Opens the document, ends the viewer with `end`, and has the program
    /// that was started write after that.
    #[track_caller]
    fn assert_writes_after(&self, end: impl FnOnce(&Viewer)) {
        let viewer = self.viewer();
        viewer.harness.send_keys("O").unwrap();
        self.wait_for("started");
        end(&viewer);
        viewer.harness.wait_ended(TIMEOUT).unwrap();
        fs::write(self.root.join("go"), "").unwrap();
        assert_eq!(self.wait_for("ended"), "0 0\n");
    }
}

fn quit(viewer: &Viewer) {
    viewer.harness.send_keys("q").unwrap();
}

#[test]
fn an_application_that_the_opener_runs_itself_writes_on_when_the_viewer_has_quit() {
    let scratch = Scratch::new("");
    scratch.program(&opener()[0], STAYS);
    scratch.assert_writes_after(quit);
}

#[test]
fn an_application_that_the_opener_runs_itself_writes_on_when_a_signal_ended_the_viewer() {
    for signal in [Signal::Hup, Signal::Term] {
        let scratch = Scratch::new("");
        scratch.program(&opener()[0], STAYS);
        scratch.assert_writes_after(|viewer| viewer.harness.signal_foreground(signal).unwrap());
    }
}

#[test]
fn the_program_of_an_async_rule_writes_on_when_the_viewer_has_quit() {
    let scratch = Scratch::new("[open_with.txt]\nrun = \"app\"");
    scratch.program("app", STAYS);
    scratch.assert_writes_after(quit);
}

/// What it wrote is lost, and no process is left of it.
#[test]
fn guard_that_an_opener_failed_is_said_and_it_is_reaped() {
    let scratch = Scratch::new("");
    scratch.program(
        &opener()[0],
        "echo $$ > pid; echo no application >&2; exit 3",
    );
    let viewer = scratch.viewer();
    viewer.harness.send_keys("O").unwrap();
    viewer.wait_for("user.open_with: exit 3");
    let pid = scratch.wait_for("pid").trim().parse().unwrap();
    // One that has ended and is not waited for could still be signalled.
    assert!(send(pid, Signal::Cont).is_err());
    quit(&viewer);
    viewer.harness.wait_exit(TIMEOUT).unwrap();
}
