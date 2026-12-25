//! A `.cmd` that pathlamp starts finds the programs it calls by their
//! bare names on `PATH`, and never in the working directory, which may
//! be a repository somebody else wrote. These tests only exist on
//! Windows, and run on the Windows CI job. What is added to a program's
//! environment is tested on every system in `program_environment`.
//!
//! The working directory and the environment are those of a child
//! process, a `child_*` test of this file, which starts the script with
//! pathlamp's own functions.
#![cfg(windows)]

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_platform::clipboard;
use pathlamp_platform::spawn::{self, Input, RunSpec};

/// How long a program may take, a first start on a busy runner included.
const DEADLINE: Duration = Duration::from_secs(60);

/// The variable that keeps `cmd` out of the working directory.
const VARIABLE: &str = "NoDefaultCurrentDirectoryInExePath";

/// Tells the child how to start the script: one of the ways of
/// [`start_by`].
const WAY: &str = "CL_WAY";

/// Tells the child to remove [`VARIABLE`] through the call's own `env`.
const REMOVED: &str = "CL_REMOVED";

/// Tells the child to set [`VARIABLE`] to this through the call's `env`.
const SET: &str = "CL_SET";

/// The file in which the tool that ran writes a line. The scripts read
/// it too.
const RAN: &str = "CL_RAN";

/// What the two tools write.
const ON_PATH: &str = "the one on PATH";
const IN_PROJECT: &str = "the one in the working directory";

/// `project`, the working directory, and `installed`, a directory on
/// `PATH`, each with a `cl-tool.cmd`; and `tools`, also on `PATH`, with
/// `cl-caller.cmd`, which calls `cl-tool`.
struct Desk {
    root: PathBuf,
    /// `PATH`: `tools`, `installed` and the system's programs.
    path: OsString,
    _temp: tempfile::TempDir,
}

impl Desk {
    /// A desk where `cl-caller.cmd` runs the line `call`.
    fn new(call: &str) -> Desk {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_owned();
        for (dir, script, line) in [
            ("tools", "cl-caller.cmd", call.to_owned()),
            ("installed", "cl-tool.cmd", says(ON_PATH)),
            ("project", "cl-tool.cmd", says(IN_PROJECT)),
        ] {
            fs::create_dir(root.join(dir)).unwrap();
            fs::write(
                root.join(dir).join(script),
                format!("@echo off\r\n{line}\r\n"),
            )
            .unwrap();
        }
        let real = std::env::var_os("PATH").expect("PATH is set");
        let path = [
            root.join("tools").as_os_str(),
            root.join("installed").as_os_str(),
            &real,
        ]
        .join(OsStr::new(";"));
        Desk {
            root,
            path,
            _temp: temp,
        }
    }

    /// Starts `cl-caller.cmd` in `project` in the way `way`, from a
    /// process without [`VARIABLE`], and returns what was written to
    /// [`RAN`]. `env` is added to that process's environment.
    fn ran(&self, way: &str, env: &[(&str, &str)]) -> String {
        let ran = self.root.join("ran");
        let _ = fs::remove_file(&ran);
        let mut child = Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "child_starts_the_script",
                "--exact",
                "--ignored",
                "--nocapture",
            ])
            .current_dir(self.root.join("project"))
            .env_remove(VARIABLE)
            .env("PATH", &self.path)
            .env(RAN, &ran)
            .env(WAY, way)
            .envs(env.iter().copied());
        let output = output_of(&mut child);
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && said.contains("1 passed"),
            "{way}: {said}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        // Not every way waits for the program.
        let start = Instant::now();
        loop {
            let text = fs::read_to_string(&ran).unwrap_or_default();
            if text.ends_with('\n') {
                return text.trim_end().to_owned();
            }
            assert!(start.elapsed() < DEADLINE, "{way}: nothing ran: {said}");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// The line of a script that writes `text` to the file [`RAN`] names.
fn says(text: &str) -> String {
    format!(">>\"%{RAN}%\" echo {text}")
}

/// `command`'s output, within the deadline.
fn output_of(command: &mut Command) -> Output {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait_with_output()));
    receiver
        .recv_timeout(DEADLINE)
        .expect("the command did not end in time")
        .unwrap()
}

/// Runs `program` to its end, within the deadline: with its streams
/// owned, or in the `foreground` with pathlamp's own.
fn run(program: &Path, env: Vec<(OsString, Option<OsString>)>, foreground: bool) {
    let (stdin, output) = if foreground {
        (Input::Inherit, spawn::Output::Inherit)
    } else {
        (Input::Closed, spawn::Output::Capture)
    };
    let mut running = spawn::run(RunSpec {
        program: program.to_owned(),
        args: Vec::new(),
        env,
        stdin,
        stdout: output,
        stderr: output,
        limit: 1 << 16,
        own_group: !foreground,
    })
    .unwrap();
    if !running.wait_timeout(DEADLINE).unwrap() {
        let _ = running.kill(Duration::from_secs(1));
        panic!("the program did not end in time");
    }
    println!("{:?}", running.wait().unwrap());
}

/// Starts `program` in the way `way`, with `env` as the call's own.
fn start_by(way: &str, program: &Path, env: Vec<(OsString, Option<OsString>)>) {
    match way {
        "owned" => run(program, env, false),
        "foreground" => run(program, env, true),
        "start" => {
            let argv = [program.to_str().unwrap().to_owned()];
            spawn::start(&argv, &env).unwrap();
        }
        "clipboard" => {
            clipboard::spawn(program, &[], "text", Some(DEADLINE), &env).unwrap();
        }
        "clipboard command" => {
            // The command line is split at spaces, which the path of the
            // temporary directory may have: a path from `project`.
            let command = r"..\tools\cl-caller.cmd";
            clipboard::run_command(command, "text", DEADLINE, &env).unwrap();
        }
        _ => panic!("no way `{way}`"),
    }
}

#[test]
#[ignore = "a child of the other tests"]
fn child_starts_the_script() {
    let Ok(way) = std::env::var(WAY) else {
        return;
    };
    let here = std::env::current_dir().unwrap();
    let script = here.with_file_name("tools").join("cl-caller.cmd");
    let mut env = Vec::new();
    if std::env::var_os(REMOVED).is_some() {
        env.push((VARIABLE.into(), None));
    }
    if let Some(value) = std::env::var_os(SET) {
        env.push((VARIABLE.into(), Some(value)));
    }
    start_by(&way, &script, env);
}

/// The control in the same table: with the variable removed through the
/// call's `env`, the script does run the tool of the working directory.
#[test]
fn a_script_runs_the_tool_on_path_and_not_the_one_in_the_working_directory() {
    let calls = [
        "call cl-tool",
        "cl-tool",
        "\"cl-tool\"",
        // As npm's scripts call `node`.
        "set \"CL_PROG=cl-tool\"\r\n\"%CL_PROG%\"",
        "cmd /d /c cl-tool",
    ];
    let ran = calls.map(|call| {
        let desk = Desk::new(call);
        let usual = desk.ran("owned", &[]);
        let control = desk.ran("owned", &[(REMOVED, "1")]);
        (call, usual, control)
    });
    let expected = calls.map(|call| (call, ON_PATH.to_owned(), IN_PROJECT.to_owned()));
    assert_eq!(ran, expected, "(the call, what ran, what the control ran)");
}

/// Every function of pathlamp that starts a program it has found; the
/// clipboard's own program is started as `clipboard` is. The control is
/// that of the test above.
#[test]
fn every_way_to_start_a_script_keeps_it_out_of_the_working_directory() {
    let ways = [
        "owned",
        "foreground",
        "start",
        "clipboard",
        "clipboard command",
    ];
    let desk = Desk::new("call cl-tool");
    let ran = ways.map(|way| {
        let usual = desk.ran(way, &[]);
        let control = desk.ran(way, &[(REMOVED, "1")]);
        (way, usual, control)
    });
    let expected = ways.map(|way| (way, ON_PATH.to_owned(), IN_PROJECT.to_owned()));
    assert_eq!(ran, expected, "(the way, what ran, what the control ran)");
}

#[test]
fn the_variable_a_script_sees_is_the_reader_s_or_the_call_s_before_pathlamp_s() {
    let desk = Desk::new(&says(&format!("[%{VARIABLE}%]")));
    let cases: [(&[(&str, &str)], &str); 5] = [
        (&[], "[1]"),
        (&[(VARIABLE, "reader")], "[reader]"),
        (&[(SET, "call")], "[call]"),
        (&[(VARIABLE, "reader"), (SET, "call")], "[call]"),
        (&[(VARIABLE, "reader"), (REMOVED, "1")], "[]"),
    ];
    for (env, expected) in cases {
        assert_eq!(desk.ran("owned", env), expected, "{env:?}");
    }
}
