//! Running a program whose standard streams pathlamp owns
//! (`spawn::run`), and finding the program (`spawn::resolve`): no shell,
//! never the working directory.

#![cfg(unix)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use pathlamp_platform::spawn::{Input, Output, RunSpec, StartError, resolve, run};

/// A directory of its own, removed when dropped.
struct Dir(PathBuf, #[allow(dead_code)] tempfile::TempDir);

impl Dir {
    fn new(name: &str) -> Dir {
        let handle = tempfile::Builder::new()
            .prefix(&format!("cl-run-{name}-"))
            .tempdir()
            .unwrap();
        let dir = handle.path().to_owned();
        Dir(dir, handle)
    }

    /// An executable `#!/bin/sh` script `name` running `body`.
    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}

fn spec(program: &Path, input: Input) -> RunSpec {
    RunSpec {
        program: program.to_path_buf(),
        args: Vec::new(),
        env: Vec::new(),
        stdin: input,
        stdout: Output::Capture,
        stderr: Output::Capture,
        limit: 1 << 20,
        own_group: true,
    }
}

#[test]
fn stdout_stderr_and_the_exit_status_come_back_separately() {
    let dir = Dir::new("streams");
    let program = dir.script("p", "printf out; printf err >&2; exit 3");
    let finished = run(spec(&program, Input::Closed)).unwrap().wait().unwrap();
    assert_eq!(finished.code, Some(3));
    assert_eq!(finished.signal, None);
    assert_eq!(finished.stdout.bytes, b"out");
    assert_eq!(finished.stderr.bytes, b"err");
    assert!(!finished.stdout.truncated && !finished.stderr.truncated);
}

/// A pipe would end the program at its next line once pathlamp is gone.
#[test]
fn output_that_goes_nowhere_is_no_pipe_and_no_terminal_and_the_exit_status_comes_back() {
    let dir = Dir::new("nowhere");
    let program = dir.script(
        "p",
        "exec 3> \"$0.wrong\"\n\
         for fd in 1 2; do\n\
           if [ -p /dev/fd/$fd ] || [ -t $fd ]; then echo $fd >&3; fi\n\
         done\n\
         echo out; echo err >&2; exit 3",
    );
    let mut spec = spec(&program, Input::Closed);
    (spec.stdout, spec.stderr) = (Output::Nowhere, Output::Nowhere);
    let finished = run(spec).unwrap().wait().unwrap();
    assert_eq!(finished.code, Some(3));
    assert_eq!(fs::read_to_string(dir.0.join("p.wrong")).unwrap(), "");
    assert_eq!(finished.stdout.bytes, b"");
    assert_eq!(finished.stderr.bytes, b"");
}

#[test]
fn a_program_ended_by_a_signal_has_no_code_and_names_the_signal() {
    let dir = Dir::new("signal");
    let program = dir.script("p", "kill -9 $$");
    let finished = run(spec(&program, Input::Closed)).unwrap().wait().unwrap();
    assert_eq!(finished.code, None);
    assert_eq!(finished.signal, Some(9));
}

#[test]
fn every_argument_arrives_as_one_argument_and_nothing_is_expanded() {
    let dir = Dir::new("args");
    let program = dir.script("p", "for a in \"$@\"; do printf '[%s]' \"$a\"; done");
    let mut spec = spec(&program, Input::Closed);
    spec.args = vec!["a b".into(), "$HOME".into(), "*".into(), "`x`".into()];
    let finished = run(spec).unwrap().wait().unwrap();
    assert_eq!(finished.stdout.bytes, b"[a b][$HOME][*][`x`]");
}

#[test]
fn a_closed_stdin_reads_as_its_end_at_once() {
    let dir = Dir::new("closed");
    let program = dir.script("p", "cat; echo end");
    let finished = run(spec(&program, Input::Closed)).unwrap().wait().unwrap();
    assert_eq!(finished.stdout.bytes, b"end\n");
}

#[test]
fn bytes_given_arrive_on_stdin() {
    let dir = Dir::new("bytes");
    let program = dir.script("p", "cat");
    let finished = run(spec(&program, Input::Bytes(b"one\ntwo\n".to_vec())))
        .unwrap()
        .wait()
        .unwrap();
    assert_eq!(finished.stdout.bytes, b"one\ntwo\n");
}

#[test]
fn large_streams_both_ways_never_deadlock_and_are_capped() {
    let dir = Dir::new("large");
    // Echoes stdin, then writes as much again to stderr.
    let program = dir.script("p", "cat; head -c 3000000 /dev/zero >&2");
    let input = vec![b'x'; 3_000_000];
    let mut spec = spec(&program, Input::Bytes(input));
    spec.limit = 1 << 20;
    let finished = run(spec).unwrap().wait().unwrap();
    assert_eq!(finished.code, Some(0));
    assert_eq!(finished.stdout.bytes.len(), 1 << 20);
    assert!(finished.stdout.truncated);
    assert_eq!(finished.stderr.bytes.len(), 1 << 20);
    assert!(finished.stderr.truncated);
}

#[test]
fn output_of_exactly_the_limit_is_whole_and_one_byte_more_is_truncated() {
    let dir = Dir::new("limit");
    for (written, truncated) in [(9, false), (10, false), (11, true)] {
        let program = dir.script(
            "p",
            &format!("head -c {written} /dev/zero | tr '\\0' x; head -c {written} /dev/zero | tr '\\0' y >&2"),
        );
        let mut spec = spec(&program, Input::Closed);
        spec.limit = 10;
        let finished = run(spec).unwrap().wait().unwrap();
        for (stream, byte) in [(&finished.stdout, b'x'), (&finished.stderr, b'y')] {
            assert_eq!(stream.bytes, vec![byte; written.min(10)], "{written}");
            assert_eq!(stream.truncated, truncated, "{written} bytes, limit 10");
        }
    }
}

#[test]
fn variables_are_set_and_removed_and_the_rest_is_inherited() {
    let dir = Dir::new("env");
    let program = dir.script(
        "p",
        "printf '%s|%s|%s' \"$CL_SET\" \"${CL_GONE-unset}\" \"${PATH:+path}\"",
    );
    // SAFETY: no other thread of this test binary reads `CL_GONE`.
    unsafe { std::env::set_var("CL_GONE", "inherited") };
    let mut spec = spec(&program, Input::Closed);
    spec.env = vec![
        (OsString::from("CL_SET"), Some(OsString::from("value"))),
        (OsString::from("CL_GONE"), None),
    ];
    let finished = run(spec).unwrap().wait().unwrap();
    assert_eq!(finished.stdout.bytes, b"value|unset|path");
}

#[test]
fn the_program_has_a_process_group_of_its_own() {
    let dir = Dir::new("group");
    let program = dir.script("p", "ps -o pgid= -p $$");
    let running = run(spec(&program, Input::Closed)).unwrap();
    let (pid, group) = (running.pid(), running.group());
    let finished = running.wait().unwrap();
    let pgid: u32 = String::from_utf8_lossy(&finished.stdout.bytes)
        .trim()
        .parse()
        .unwrap();
    assert_eq!(group, Some(pid));
    assert_eq!(pgid, pid);
}

#[test]
fn a_program_that_cannot_start_is_an_error_naming_it() {
    let dir = Dir::new("missing");
    let missing = dir.0.join("not-there");
    match run(spec(&missing, Input::Closed)) {
        Err(StartError::Spawn { program, .. }) => {
            assert_eq!(program, missing.display().to_string())
        }
        other => panic!("{:?}", other.map(|r| r.pid())),
    }
    let not_executable = dir.0.join("plain");
    fs::write(&not_executable, "#!/bin/sh\n").unwrap();
    assert!(run(spec(&not_executable, Input::Closed)).is_err());
}

#[test]
fn tilde_is_the_home_directory_and_an_absolute_path_is_as_written() {
    let dir = Dir::new("tilde");
    let program = dir.script("tool", "true");
    let home = dir.0.as_path();
    assert_eq!(resolve("~/tool", Some(home), None), Some(program.clone()));
    assert_eq!(
        resolve(program.to_str().unwrap(), None, None),
        Some(program.clone())
    );
    assert_eq!(resolve("~/absent", Some(home), None), None);
    assert_eq!(resolve("~/tool", None, None), None, "no home, no tilde");
}

#[test]
fn a_bare_name_is_looked_up_on_path_in_order_and_must_be_executable() {
    let first = Dir::new("path1");
    let second = Dir::new("path2");
    fs::write(first.0.join("tool"), "not executable").unwrap();
    let wanted = second.script("tool", "true");
    let path = std::env::join_paths([&first.0, &second.0]).unwrap();
    assert_eq!(resolve("tool", None, Some(&path)), Some(wanted));
    assert_eq!(resolve("absent", None, Some(&path)), None);
    assert_eq!(resolve("tool", None, None), None, "no PATH, no lookup");
}

#[test]
fn the_working_directory_is_never_searched() {
    let dir = Dir::new("cwd");
    let planted = dir.script("planted", "true");
    // A relative entry of PATH that names the directory from the working
    // directory, as an empty entry or `.` names the working directory.
    let cwd = std::env::current_dir().unwrap();
    let up = "../".repeat(cwd.components().count() - 1);
    let relative = PathBuf::from(up).join(dir.0.strip_prefix("/").unwrap());
    assert!(relative.join("planted").is_file(), "{}", relative.display());
    let absolute = OsString::from(&dir.0);
    assert_eq!(resolve("planted", None, Some(&absolute)), Some(planted));
    for path in [
        relative.clone().into_os_string(),
        OsString::from(format!(":.:{}", relative.display())),
    ] {
        assert_eq!(resolve("planted", None, Some(&path)), None, "{path:?}");
    }
    let through = relative.join("planted");
    assert_eq!(
        resolve(through.to_str().unwrap(), None, Some(&absolute)),
        None
    );
    assert_eq!(resolve("./planted", None, Some(&absolute)), None);
    for odd in ["", ".", ".."] {
        assert_eq!(resolve(odd, None, Some(&absolute)), None, "{odd}");
    }
}

fn started(dir: &Dir, body: &str) -> pathlamp_platform::spawn::Running {
    run(spec(&dir.script("p", body), Input::Closed)).unwrap()
}

/// The pid a script wrote to `file`, once it has.
fn pid_in(file: &Path) -> i32 {
    let give_up = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        if let Some(pid) = fs::read_to_string(file)
            .ok()
            .and_then(|t| t.trim().parse().ok())
        {
            return pid;
        }
        assert!(std::time::Instant::now() < give_up, "no pid in {file:?}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Whether the process `pid` is gone (a zombie is gone enough: it runs
/// nothing). Waits a while for its parent to reap it.
fn gone(pid: i32) -> bool {
    for _ in 0..400 {
        let state = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&state.stdout);
        if state.trim().is_empty() || state.trim().starts_with('Z') {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

#[test]
fn wait_timeout_is_false_while_it_runs_and_true_once_it_ended_and_wait_still_has_the_status() {
    let dir = Dir::new("wait-timeout");
    let gate = dir.0.join("gate");
    let mut running = started(
        &dir,
        &format!(
            "while [ ! -e '{}' ]; do sleep 0.02; done; echo out; exit 3",
            gate.display()
        ),
    );
    assert!(
        !running
            .wait_timeout(std::time::Duration::from_millis(30))
            .unwrap()
    );
    fs::write(&gate, "").unwrap();
    while !running
        .wait_timeout(std::time::Duration::from_millis(50))
        .unwrap()
    {}
    // Asking again after the end is still `true`.
    assert!(running.wait_timeout(std::time::Duration::ZERO).unwrap());
    let finished = running.wait().unwrap();
    assert_eq!(finished.code, Some(3));
    assert_eq!(finished.stdout.bytes, b"out\n");
}

#[test]
fn kill_group_ends_the_program_and_the_child_it_forked() {
    let dir = Dir::new("kill-group");
    let pidfile = dir.0.join("child.pid");
    let mut running = started(
        &dir,
        &format!("sleep 60 & echo $! > '{}'; wait", pidfile.display()),
    );
    let child = pid_in(&pidfile);
    running
        .kill_group(std::time::Duration::from_millis(500))
        .unwrap();
    let finished = running.wait().unwrap();
    assert_eq!(finished.code, None);
    assert_eq!(finished.signal, Some(15));
    assert!(gone(child), "the forked child {child} is still there");
}

#[test]
fn kill_group_insists_after_the_grace_when_the_program_ignores_the_request() {
    let dir = Dir::new("kill-insist");
    let pidfile = dir.0.join("child.pid");
    let mut running = started(
        &dir,
        &format!(
            "trap '' TERM; sleep 60 & echo $! > '{}'; while :; do sleep 1; done",
            pidfile.display()
        ),
    );
    let child = pid_in(&pidfile);
    let begun = std::time::Instant::now();
    running
        .kill_group(std::time::Duration::from_millis(100))
        .unwrap();
    assert!(begun.elapsed() >= std::time::Duration::from_millis(100));
    assert_eq!(running.wait().unwrap().signal, Some(9));
    assert!(gone(child), "the forked child {child} is still there");
}

#[test]
fn kill_group_on_a_program_that_already_ended_is_not_an_error() {
    let dir = Dir::new("kill-ended");
    let mut running = started(&dir, "exit 0");
    while !running
        .wait_timeout(std::time::Duration::from_millis(50))
        .unwrap()
    {}
    running
        .kill_group(std::time::Duration::from_millis(10))
        .unwrap();
    assert_eq!(running.wait().unwrap().code, Some(0));
}
