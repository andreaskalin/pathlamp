//! Starting a program the reader configured: the arguments as given, no
//! shell, nothing on its standard input, and nobody waits for it. The
//! program runs on its own, so the tests wait for what it writes.

#![cfg(unix)]

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pathlamp_platform::spawn::{StartError, start};

/// Writing a script while another test forks leaves the file open in the
/// child for a moment, and running it then fails with "text file busy":
/// the tests run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

struct Dir(
    PathBuf,
    #[allow(dead_code)] tempfile::TempDir,
    #[allow(dead_code)] MutexGuard<'static, ()>,
);

impl Dir {
    fn new(name: &str) -> Dir {
        let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let handle = tempfile::Builder::new()
            .prefix(&format!("cl-start-{name}-"))
            .tempdir()
            .unwrap();
        let dir = handle.path().to_owned();
        Dir(dir, handle, guard)
    }

    /// A script that runs `body` and then, last, writes `done`.
    fn script(&self, body: &str) -> String {
        let path = self.0.join("program.sh");
        let done = self.path("done");
        let text = format!(
            "#!/bin/sh\n{body}\n: > '{done}.tmp'; mv '{done}.tmp' '{done}'\n",
            done = done.display()
        );
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Waits for the script to finish.
    fn finished(&self) {
        let give_up = Instant::now() + Duration::from_secs(10);
        while !self.path("done").exists() {
            assert!(Instant::now() < give_up, "the program never finished");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap()
}

#[test]
fn every_argument_arrives_as_one_argument_byte_for_byte() {
    let dir = Dir::new("args");
    let out = dir.path("args");
    let program = dir.script(&format!(
        "for a in \"$@\"; do printf '%s\\0' \"$a\"; done > '{}'",
        out.display()
    ));
    let pwned = dir.path("pwned");
    let hostile = format!(
        "https://e.org/a b \"q\" 'r' $(touch {p}) `touch {p}`; touch {p} | x & *?\n-x",
        p = pwned.display()
    );
    start(
        &[program, "--flag".into(), String::new(), hostile.clone()],
        &[],
    )
    .unwrap();
    dir.finished();
    let mut want = b"--flag\0\0".to_vec();
    want.extend_from_slice(hostile.as_bytes());
    want.push(0);
    assert_eq!(read(&out), want);
    assert!(!pwned.exists(), "a shell read the argument");
}

#[test]
fn it_returns_at_once_while_the_program_runs_on() {
    // A busy machine can make any one run slow: the fastest of some counts.
    let attempt = || {
        let dir = Dir::new("slow");
        let program = dir.script("sleep 1");
        let before = Instant::now();
        start(&[program], &[]).unwrap();
        let took = before.elapsed();
        assert!(!dir.path("done").exists(), "the program was waited for");
        dir.finished();
        [took]
    };
    in_turns(1, attempt, |&[took]| took < Duration::from_millis(500))
        .unwrap_or_else(|[took]| panic!("waited {took:?}"));
}

#[test]
fn the_program_reads_nothing_on_its_standard_input() {
    let dir = Dir::new("stdin");
    let out = dir.path("in");
    let program = dir.script(&format!("cat > '{}'", out.display()));
    start(&[program], &[]).unwrap();
    dir.finished();
    assert_eq!(read(&out), b"");
}

#[test]
fn the_program_is_in_a_process_group_of_its_own() {
    let dir = Dir::new("group");
    let out = dir.path("group");
    let program = dir.script(&format!("ps -o pgid= -p $$ > '{}'", out.display()));
    start(&[program], &[]).unwrap();
    dir.finished();
    let group = |text: &[u8]| String::from_utf8_lossy(text).trim().to_owned();
    let ours = Command::new("ps")
        .args(["-o", "pgid=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let theirs = group(&read(&out));
    assert!(!theirs.is_empty());
    assert_ne!(theirs, group(&ours.stdout));
}

#[test]
fn a_program_that_cannot_be_started_is_an_error_that_names_it() {
    // It forks too, so it waits its turn like the tests with a script.
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let error = start(&["/no/such/opener".into(), "https://e.org".into()], &[]).unwrap_err();
    assert!(matches!(&error, StartError::Spawn { program, .. } if program == "/no/such/opener"));
    assert!(error.to_string().contains("/no/such/opener"), "{error}");
    assert!(!error.to_string().contains("e.org"), "{error}");
}

#[test]
fn no_program_is_an_error() {
    assert!(matches!(start(&[], &[]), Err(StartError::Empty)));
}

#[test]
fn the_environment_given_reaches_the_program_set_and_removed() {
    let dir = Dir::new("env");
    let out = dir.path("env");
    let program = dir.script(&format!(
        "printf '%s|%s' \"${{CL_START_SET-unset}}\" \"${{HOME-unset}}\" > '{}'",
        out.display()
    ));
    let env = [
        (OsString::from("CL_START_SET"), Some(OsString::from("a b"))),
        (OsString::from("HOME"), None),
    ];
    start(&[program], &env).unwrap();
    dir.finished();
    assert_eq!(read(&out), b"a b|unset");
}

#[test]
fn with_no_environment_given_the_program_gets_pathlamp_own() {
    let dir = Dir::new("env-none");
    let out = dir.path("env");
    let program = dir.script(&format!(
        "printf '%s' \"${{PATH-unset}}\" > '{}'",
        out.display()
    ));
    start(&[program], &[]).unwrap();
    dir.finished();
    assert_eq!(
        read(&out),
        std::env::var_os("PATH").unwrap().as_encoded_bytes()
    );
}
