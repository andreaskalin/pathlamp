//! `foreground` user commands through the session: the program runs
//! while the dispatch holds, through the client's handover when one is
//! installed and on pathlamp's own standard streams when none is; its
//! result is its exit status alone; a timeout kills it (1005); and the
//! interrupt keys meant for it do not end pathlamp.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{Handoff, Session};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// With a handover installed, a program that says nothing of its stdin
/// reads the terminal (`/dev/tty`), which a test process may not have:
/// the tests with a handover close it.
const NO_TERMINAL: &str = "stdin = \"none\"";

/// Whether a signal is ignored is the process's, and a foreground run
/// ignores `SIGINT` and `SIGQUIT` and then restores them: two runs at
/// once restore each other's handling, and a signal meant for the
/// program ends the whole test binary. The tests take turns.
static FOREGROUND: Mutex<()> = Mutex::new(());

/// A configuration directory with fixture programs, removed on drop;
/// it holds the turn for as long as it lives.
struct Config {
    dir: PathBuf,
    _temp: tempfile::TempDir,
    _turn: MutexGuard<'static, ()>,
}

impl Config {
    fn new(name: &str) -> Config {
        let turn = FOREGROUND.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-fg-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(&dir).unwrap();
        Config {
            _temp: temp,
            dir: fs::canonicalize(dir).unwrap(),
            _turn: turn,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// An executable `#!/bin/sh` program `name` running `body`.
    fn program(&self, name: &str, body: &str) -> String {
        let path = self.path(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    /// A session declaring `user.fg` as `program` in foreground mode,
    /// with `fields` added.
    fn session(&self, program: &str, fields: &str) -> Session {
        let file = self.path("config.toml");
        fs::write(
            &file,
            format!("[commands.fg]\nrun = \"{program}\"\nmode = \"foreground\"\n{fields}\n"),
        )
        .unwrap();
        let session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(file),
                ..ConfigSpec::default()
            }),
        );
        // A missing program is a warning, and nothing else is wrong.
        assert!(
            session.config_issues().iter().all(|issue| issue
                .message
                .starts_with("warning: `commands.fg`: no program")),
            "{:?}",
            session.config_issues()
        );
        session
    }
}

/// Runs `user.fg` and waits for its job's outcome.
fn run_fg(session: &mut Session) -> Result<Value, pathlamp_core::command::Error> {
    let handle = session.dispatch("user.fg", json!({})).unwrap();
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// Installs a handover that logs `leave`, runs the program, and logs
/// `enter`; returns the log.
fn logging_handover(session: &mut Session) -> Arc<Mutex<Vec<String>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&log);
    session
        .state_mut::<Handoff>()
        .expect("the handoff slot")
        .install(Some(Box::new(move |program| {
            kept.lock().unwrap().push("leave".to_owned());
            program();
            kept.lock().unwrap().push("enter".to_owned());
            Ok(())
        })));
    log
}

#[test]
fn without_a_handover_the_program_runs_to_its_end_and_the_result_is_its_exit_status() {
    let config = Config::new("headless");
    let marker = config.path("ran");
    let program = config.program("p", &format!("printf ran > '{}'\nexit 3", marker.display()));
    let mut session = config.session(&program, "");
    let result = run_fg(&mut session).unwrap();
    assert_eq!(
        result,
        json!({"exit": 3, "stdout": "", "stderr": "", "truncated": false})
    );
    assert_eq!(fs::read_to_string(marker).unwrap(), "ran");
}

#[test]
fn with_a_handover_the_program_runs_between_its_release_and_its_take_over() {
    let config = Config::new("handover");
    let marker = config.path("ran");
    let program = config.program("p", &format!("printf ran > '{}'", marker.display()));
    let mut session = config.session(&program, NO_TERMINAL);
    let log = logging_handover(&mut session);
    let seen = Arc::clone(&log);
    // What the program left behind, looked at when the terminal is taken
    // back: the run is over by then.
    let marker_at_enter = Arc::new(Mutex::new(None));
    let at_enter = Arc::clone(&marker_at_enter);
    let marker_path = marker.clone();
    session
        .state_mut::<Handoff>()
        .unwrap()
        .install(Some(Box::new(move |program| {
            seen.lock().unwrap().push("leave".to_owned());
            program();
            *at_enter.lock().unwrap() = fs::read_to_string(&marker_path).ok();
            seen.lock().unwrap().push("enter".to_owned());
            Ok(())
        })));
    let result = run_fg(&mut session).unwrap();
    assert_eq!(result["exit"], 0);
    assert_eq!(*log.lock().unwrap(), ["leave", "enter"]);
    assert_eq!(marker_at_enter.lock().unwrap().as_deref(), Some("ran"));
}

#[test]
fn a_program_over_its_timeout_is_killed_the_result_is_1005_and_the_terminal_taken_back() {
    let config = Config::new("timeout");
    let pid_file = config.path("pid");
    let program = config.program(
        "p",
        &format!("echo $$ > '{}'\nexec sleep 30", pid_file.display()),
    );
    let mut session = config.session(&program, &format!("{NO_TERMINAL}\ntimeout = \"300ms\""));
    let log = logging_handover(&mut session);
    let error = run_fg(&mut session).unwrap_err();
    assert_eq!(error.code(), 1005, "{error:?}");
    assert_eq!(error.kind(), "user.timeout");
    assert_eq!(*log.lock().unwrap(), ["leave", "enter"]);
    let pid: u32 = fs::read_to_string(pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // Killed and reaped: the process id names nobody now.
    assert!(
        pathlamp_platform::signals::send(pid, pathlamp_platform::signals::Signal::Cont).is_err(),
        "the program {pid} still runs"
    );
}

#[test]
fn an_interrupt_meant_for_the_program_does_not_end_pathlamp() {
    let config = Config::new("interrupt");
    // The program's parent is this test process: were SIGINT and
    // SIGQUIT not ignored while it runs, they would end the test.
    let program = config.program("p", "kill -INT $PPID\nkill -QUIT $PPID\nexit 0");
    let mut session = config.session(&program, "");
    assert_eq!(run_fg(&mut session).unwrap()["exit"], 0);
}

#[test]
fn a_foreground_program_declared_commands_runs_none_of_what_it_wrote() {
    let config = Config::new("commands");
    let program = config.program("p", "echo 'config.set name=view.wrap value=false'\nexit 0");
    let mut session = config.session(&program, "stdout = \"commands\"");
    let before = session
        .dispatch("config.get", json!({"name": "view.wrap"}))
        .unwrap();
    let result = run_fg(&mut session).unwrap();
    assert_eq!(
        result,
        json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
    );
    assert_eq!(
        session
            .dispatch("config.get", json!({"name": "view.wrap"}))
            .unwrap(),
        before
    );
}

#[test]
fn a_missing_foreground_program_is_1004_at_once_and_the_terminal_is_not_given_away() {
    let config = Config::new("missing");
    let mut session = config.session(&config.path("nothing").display().to_string(), "");
    let log = logging_handover(&mut session);
    let error = session.dispatch("user.fg", json!({})).unwrap_err();
    assert_eq!(error.code(), 1004);
    assert_eq!(error.kind(), "user.program_missing");
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn a_foreground_program_that_is_there_but_cannot_start_is_1004_naming_the_program_as_written() {
    let config = Config::new("unstartable");
    let path = config.path("broken");
    fs::write(&path, "#!/pathlamp-no-such-interpreter\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    let written = path.display().to_string();
    let mut session = config.session(&format!("{written} --flag"), NO_TERMINAL);
    let log = logging_handover(&mut session);
    let error = session.dispatch("user.fg", json!({})).unwrap_err();
    assert_eq!(error.code(), 1004);
    assert_eq!(error.kind(), "user.program_missing");
    assert_eq!(error.data("program"), Some(&json!(written)));
    assert_eq!(*log.lock().unwrap(), ["leave", "enter"]);
}

/// Set in the copy of this test run without a controlling terminal.
const WITHOUT_TERMINAL: &str = "PATHLAMP_TEST_WITHOUT_TERMINAL";

/// A command that runs `program` in a new session, with no controlling
/// terminal: under `setsid`, or through perl where there is none (macOS).
fn in_a_new_session(program: &std::path::Path) -> std::process::Command {
    let path = std::env::var_os("PATH").unwrap_or_default();
    if std::env::split_paths(&path).any(|dir| dir.join("setsid").is_file()) {
        let mut command = std::process::Command::new("setsid");
        command.arg(program);
        return command;
    }
    let mut command = std::process::Command::new("perl");
    command
        .args(["-MPOSIX", "-e", "POSIX::setsid(); exec @ARGV"])
        .arg(program);
    command
}

#[test]
fn under_a_handover_a_program_with_no_stdin_declared_reads_the_terminal_not_pathlamps_stdin() {
    const NAME: &str =
        "under_a_handover_a_program_with_no_stdin_declared_reads_the_terminal_not_pathlamps_stdin";
    if std::env::var_os(WITHOUT_TERMINAL).is_none() {
        // Run again with no controlling terminal (as the `term.suspend`
        // test does with `setsid`), where the terminal cannot be opened:
        // were pathlamp's own stdin (here, null) used instead, the
        // program would start.
        let output = in_a_new_session(&std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
            .env(WITHOUT_TERMINAL, "1")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && text.contains("1 passed"),
            "{text}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let config = Config::new("terminal-stdin");
    let program = config.program("p", "exit 0");
    let mut session = config.session(&program, "");
    let log = logging_handover(&mut session);
    let error = session.dispatch("user.fg", json!({})).unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "user.program_missing");
    assert_eq!(*log.lock().unwrap(), ["leave", "enter"]);
}
