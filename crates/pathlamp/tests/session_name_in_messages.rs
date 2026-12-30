//! A name, an argument or a path that holds control characters is written
//! to standard error sanitised, as a black box. Story
//! session-name-in-messages.

#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use pathlamp_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);
const SIZE: Size = Size { cols: 80, rows: 24 };

/// ESC, DEL, U+009B (CSI) and U+202E (right-to-left override).
const HOSTILE: &str = "n\u{1b}\u{7f}\u{9b}\u{202e}";
/// [`HOSTILE`] as the sanitiser writes it.
const PLAIN: &str = "n^[^?\u{fffd}\u{fffd}";

/// Fails when `stderr` holds a character that a terminal acts on.
#[track_caller]
fn assert_nothing_raw(stderr: &str) {
    let raw: Vec<char> = stderr
        .chars()
        .filter(|&c| (c.is_control() && c != '\n') || matches!(c, '\u{202a}'..='\u{202e}'))
        .collect();
    assert!(raw.is_empty(), "raw {raw:?} in {stderr:?}");
}

/// Nothing raw, and every one of `parts` is said.
#[track_caller]
fn assert_plain(stderr: &str, parts: &[&str]) {
    assert_nothing_raw(stderr);
    for part in parts {
        assert!(stderr.contains(part), "no {part:?} in {stderr:?}");
    }
}

/// A private directory with a home, the XDG folders, a temp directory, a
/// runtime directory (`r`) and a `README.md`.
struct Rig {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Rig {
    fn new() -> Rig {
        let dir = common::scratch("nm-", &format!("/r/pathlamp/{HOSTILE}.sock"));
        let root = fs::canonicalize(dir.path()).unwrap();
        for sub in ["home", "config", "state", "cache", "tmp", "r"] {
            fs::create_dir(root.join(sub)).unwrap();
        }
        fs::write(root.join("README.md"), "# Read me\n").unwrap();
        Rig { root, _dir: dir }
    }

    fn environment(&self) -> [(&'static str, PathBuf); 6] {
        [
            ("HOME", self.root.join("home")),
            ("XDG_CONFIG_HOME", self.root.join("config")),
            ("XDG_STATE_HOME", self.root.join("state")),
            ("XDG_CACHE_HOME", self.root.join("cache")),
            ("TMPDIR", self.root.join("tmp")),
            ("XDG_RUNTIME_DIR", self.root.join("r")),
        ]
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .envs(self.environment())
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        command
    }

    /// Runs `command` to its end: its exit status and standard error.
    fn finish(&self, mut command: Command) -> (i32, String) {
        let file = self.root.join("stderr");
        let child = command.stderr(common::stderr_to(&file)).spawn().unwrap();
        let mut child = Running(child);
        let give_up = Instant::now() + TIMEOUT;
        let status = loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < give_up, "timed out: {command:?}");
            std::thread::sleep(Duration::from_millis(10));
        };
        let code = status.code().expect("ended by a signal");
        (code, fs::read_to_string(&file).unwrap())
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        self.finish(self.command(args))
    }

    /// A `serve` of the session `name`, listening, with the runtime
    /// directory `runtime`.
    fn serve(&self, runtime: &Path, name: &str) -> Running {
        let file = self.root.join("holder.stderr");
        let child = self
            .command(&["serve", "--headless", "--size", "80x24", "--session", name])
            .env("XDG_RUNTIME_DIR", runtime)
            .stderr(common::stderr_to(&file))
            .spawn()
            .unwrap();
        let mut server = Running(child);
        let socket = runtime.join("pathlamp").join(format!("{name}.sock"));
        let give_up = Instant::now() + TIMEOUT;
        while Stream::connect(&socket).is_err() {
            common::assert_running(&mut server.0, &socket, &file);
            assert!(Instant::now() < give_up, "no socket at {socket:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
        server
    }

    /// Runs the viewer in a terminal, its standard error in a file: the
    /// exit status and what the file holds.
    fn view(&self, runtime: &Path, args: &[&str]) -> (i32, String) {
        let file = self.root.join("viewer.stderr");
        let mut line = vec![
            "-c",
            "cd \"$RIG\" && exec \"$0\" \"$@\" 2>\"$STDERR\"",
            env!("CARGO_BIN_EXE_pathlamp"),
            "--no-query",
        ];
        line.extend(args);
        let mut env: Vec<(String, String)> = self
            .environment()
            .into_iter()
            .chain([("RIG", self.root.clone()), ("STDERR", file.clone())])
            .map(|(name, value)| (name.to_owned(), value.to_str().unwrap().to_owned()))
            .collect();
        env.push((
            "XDG_RUNTIME_DIR".to_owned(),
            runtime.to_str().unwrap().to_owned(),
        ));
        let options = Options {
            no_query: false,
            env,
            ..Options::default()
        };
        let harness = Harness::spawn(Path::new("/bin/sh"), &line, SIZE, options).unwrap();
        let status = harness.wait_exit(TIMEOUT).unwrap();
        (
            status.exit_code() as i32,
            fs::read_to_string(&file).unwrap(),
        )
    }

    fn runtime(&self) -> PathBuf {
        self.root.join("r")
    }

    /// A runtime directory whose own name is [`HOSTILE`].
    fn hostile_runtime(&self) -> PathBuf {
        let runtime = self.root.join(HOSTILE);
        fs::create_dir(&runtime).unwrap();
        runtime
    }
}

/// A child, killed on drop if still running.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[test]
fn serve_says_a_running_session_with_its_name_sanitised() {
    let rig = Rig::new();
    let _holder = rig.serve(&rig.runtime(), HOSTILE);
    let (code, stderr) = rig.run(&[
        "serve",
        "--headless",
        "--size",
        "80x24",
        "--session",
        HOSTILE,
    ]);
    assert_eq!(code, 1, "{stderr:?}");
    let socket = format!("/r/pathlamp/{PLAIN}.sock");
    assert_plain(
        &stderr,
        &["pathlamp serve: session already running at ", &socket],
    );
}

#[test]
fn the_viewer_says_a_running_session_with_its_name_sanitised() {
    let rig = Rig::new();
    let _holder = rig.serve(&rig.runtime(), HOSTILE);
    let (code, stderr) = rig.view(&rig.runtime(), &["--session", HOSTILE, "README.md"]);
    assert_eq!(code, 1, "{stderr:?}");
    let socket = format!("/r/pathlamp/{PLAIN}.sock");
    assert_plain(&stderr, &["pathlamp: session already running at ", &socket]);
}

#[test]
fn serve_names_the_socket_in_a_hostile_runtime_directory_sanitised() {
    let rig = Rig::new();
    let runtime = rig.hostile_runtime();
    let _holder = rig.serve(&runtime, "t");
    let mut command = rig.command(&["serve", "--headless", "--size", "80x24", "--session", "t"]);
    command.env("XDG_RUNTIME_DIR", &runtime);
    let (code, stderr) = rig.finish(command);
    assert_eq!(code, 1, "{stderr:?}");
    let socket = format!("/{PLAIN}/pathlamp/t.sock");
    assert_plain(&stderr, &["session already running at ", &socket]);
}

#[test]
fn the_viewer_names_the_socket_in_a_hostile_runtime_directory_sanitised() {
    let rig = Rig::new();
    let runtime = rig.hostile_runtime();
    let _holder = rig.serve(&runtime, "t");
    let (code, stderr) = rig.view(&runtime, &["--session", "t", "README.md"]);
    assert_eq!(code, 1, "{stderr:?}");
    let socket = format!("/{PLAIN}/pathlamp/t.sock");
    assert_plain(&stderr, &["session already running at ", &socket]);
}

#[test]
fn serve_names_a_socket_path_that_is_too_long_sanitised() {
    let rig = Rig::new();
    let name = format!("{HOSTILE}{}", "x".repeat(120));
    let (code, stderr) = rig.run(&["serve", "--headless", "--size", "80x24", "--session", &name]);
    assert_eq!(code, 1, "{stderr:?}");
    assert_plain(&stderr, &["pathlamp serve: socket path ", PLAIN]);
}

#[test]
fn serve_says_an_unusable_runtime_directory_sanitised() {
    let rig = Rig::new();
    let runtime = rig.hostile_runtime();
    fs::write(runtime.join("pathlamp"), "in the way").unwrap();
    for args in [
        &["serve", "--headless", "--size", "80x24"][..],
        &["serve", "--headless", "--size", "80x24", "--session", "t1"],
    ] {
        let mut command = rig.command(args);
        command.env("XDG_RUNTIME_DIR", &runtime);
        let (code, stderr) = rig.finish(command);
        assert_eq!(code, 1, "{stderr:?}");
        assert_plain(&stderr, &["pathlamp serve: runtime directory: ", PLAIN]);
    }
}

#[test]
fn an_unknown_generate_kind_is_said_sanitised() {
    let rig = Rig::new();
    let (code, stderr) = rig.run(&["--generate", HOSTILE]);
    assert_eq!(code, 2, "{stderr:?}");
    assert_plain(&stderr, &["unknown --generate kind", PLAIN]);
}

// Guards: these pass before the story.

#[test]
fn a_session_name_that_is_no_file_name_is_refused_in_plain_text() {
    let rig = Rig::new();
    let name = format!("a/{HOSTILE}");
    let served = rig.run(&["serve", "--headless", "--size", "80x24", "--session", &name]);
    let viewed = rig.view(&rig.runtime(), &["--session", &name, "README.md"]);
    for (code, stderr) in [served, viewed] {
        assert_eq!(code, 1, "{stderr:?}");
        assert_plain(&stderr, &["invalid session name", "a/n\\u{1b}"]);
    }
}

#[test]
fn a_usage_error_holds_no_raw_argument() {
    let rig = Rig::new();
    let flag = format!("--{HOSTILE}");
    for args in [
        &[flag.as_str()][..],
        &["serve", "--headless", "--size", HOSTILE],
        &["run", "doc.info", HOSTILE],
        &["ctl", "doc.info", HOSTILE],
    ] {
        let (code, stderr) = rig.run(args);
        assert_eq!(code, 2, "{args:?}: {stderr:?}");
        assert_plain(&stderr, &["n^["]);
    }
}

#[test]
fn ctl_names_a_session_it_cannot_find_sanitised() {
    let rig = Rig::new();
    let socket = rig.root.join(HOSTILE);
    for args in [
        ["ctl", "--session", HOSTILE, "doc.info"],
        ["ctl", "--socket", socket.to_str().unwrap(), "doc.info"],
    ] {
        let (code, stderr) = rig.run(&args);
        assert_eq!(code, 3, "{stderr:?}");
        assert_plain(&stderr, &["pathlamp ctl: ", PLAIN]);
    }
}

#[test]
fn a_command_error_on_stderr_escapes_what_it_names() {
    let rig = Rig::new();
    let path = format!("path={HOSTILE}");
    let _holder = rig.serve(&rig.runtime(), "t1");
    for args in [
        &["render", HOSTILE][..],
        &["run", "doc.open", &path],
        &["ctl", "--session", "t1", "doc.open", &path],
    ] {
        let (code, stderr) = rig.run(args);
        assert_eq!(code, 1, "{args:?}: {stderr:?}");
        assert_plain(&stderr, &["\\u001b\\u007f\\u009b\\u202e"]);
    }
    let (code, stderr) = rig.view(&rig.runtime(), &["--no-socket", HOSTILE]);
    assert_eq!(code, 1, "{stderr:?}");
    assert_plain(&stderr, &["\\u001b\\u007f\\u009b\\u202e"]);
}

#[test]
fn the_viewer_says_a_bad_pattern_sanitised() {
    let rig = Rig::new();
    let pattern = format!("+/({HOSTILE}");
    let (code, stderr) = rig.view(&rig.runtime(), &["--no-socket", &pattern, "README.md"]);
    assert_eq!(code, 2, "{stderr:?}");
    assert_plain(&stderr, &["pathlamp: +/(", "n^["]);
}

/// The parser's failure is forced by a hook of debug builds.
#[cfg(debug_assertions)]
#[test]
fn a_file_the_parser_failed_on_is_named_sanitised() {
    let rig = Rig::new();
    let name = format!("{HOSTILE}.md");
    fs::write(rig.root.join(&name), "a mark\n").unwrap();
    let mut command = rig.command(&["render", &name]);
    command.env("PATHLAMP_DEBUG_PARSER_PANICS_ON", "a mark");
    let (code, stderr) = rig.finish(command);
    assert_eq!(code, 0, "{stderr:?}");
    assert_plain(&stderr, &["pathlamp: ", PLAIN]);
}

#[test]
fn a_settings_file_left_out_is_named_sanitised() {
    let rig = Rig::new();
    let project = rig.root.join(HOSTILE);
    fs::create_dir_all(project.join(".git")).unwrap();
    // No file to read, so it is left out with a message.
    std::os::unix::fs::symlink("/dev/tty", project.join(".gitignore")).unwrap();
    fs::write(project.join("a.rs"), "fn main() {}\n").unwrap();
    let mut command = rig.command(&["run", "--wait", "search.files", "pattern="]);
    command.current_dir(&project);
    let (code, stderr) = rig.finish(command);
    assert_eq!(code, 0, "{stderr:?}");
    assert_plain(&stderr, &["pathlamp: ", PLAIN, ".gitignore"]);
}

#[test]
fn a_configuration_issue_names_its_file_sanitised() {
    let rig = Rig::new();
    let config = rig.root.join(format!("{HOSTILE}.toml"));
    fs::write(&config, "not = [toml").unwrap();
    let (code, stderr) = rig.run(&["--config", config.to_str().unwrap(), "run", "doc.info"]);
    assert_nothing_raw(&stderr);
    assert!(stderr.contains(PLAIN), "{code}: {stderr:?}");
}
