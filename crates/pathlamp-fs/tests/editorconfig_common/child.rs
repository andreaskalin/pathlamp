//! `editorconfig` run in a process of its own, which may compute or take
//! memory without end: it has a limit on its address space and on its
//! processor time, and is killed by its process id when it does not
//! answer. Linux only: elsewhere the address space has no limit.
//!
//! The child is the test program itself, which runs one test,
//! [`TEST`]; every test program with this module has it:
//!
//! ```ignore
//! #[test]
//! fn child_that_looks_up() {
//!     child::look_up_what_is_asked();
//! }
//! ```

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_fs::{EditorConfig, Untold, editorconfig};

/// The test that is the child.
pub const TEST: &str = "child_that_looks_up";
/// The file with the paths to look up, one on each line.
const ASKED: &str = "PATHLAMP_TEST_EDITORCONFIG_ASKED";
/// The file for the answers.
const ANSWERS: &str = "PATHLAMP_TEST_EDITORCONFIG_ANSWERS";

/// The limits of a child: its address space in KiB, and seconds of the
/// processor.
const LIMITS: &str = "ulimit -c 0; ulimit -v 2000000; ulimit -t 20; exec \"$@\"";
/// A child that has not ended by now is taken never to.
const PATIENCE: Duration = Duration::from_secs(90);

/// What one look-up found and what it took.
#[derive(Debug, Clone, Copy)]
pub struct Answer {
    pub found: EditorConfig,
    /// The time of the processor, whatever else the machine did.
    pub took: Duration,
    /// The most memory in use at once beyond what was in use before.
    pub memory: usize,
    /// How many files were named as left out.
    pub named: usize,
}

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The answers for `paths`, all from one child. Panics when the child
/// did not come to the end of them.
#[track_caller]
pub fn look_up(paths: &[PathBuf]) -> Vec<Answer> {
    let temp = tempfile::Builder::new()
        .prefix("pl-ec-c-")
        .tempdir()
        .unwrap();
    let at = |name| temp.path().join(name);
    let lines: Vec<&str> = paths.iter().map(|path| path.to_str().unwrap()).collect();
    fs::write(at("asked"), lines.join("\n")).unwrap();
    let mut child = Command::new("/bin/sh")
        .args(["-c", LIMITS, "sh"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", TEST, "--test-threads", "1"])
        .env(ASKED, at("asked"))
        .env(ANSWERS, at("answers"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(at("stderr")).unwrap())
        .spawn()
        .map(Killed)
        .unwrap();
    let give_up = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() > give_up {
            break None;
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let answers = fs::read_to_string(at("answers")).unwrap_or_default();
    let answers: Vec<Answer> = answers.lines().map(answer).collect();
    if answers.len() < paths.len() || !status.is_some_and(|status| status.success()) {
        let stderr = fs::read(at("stderr")).unwrap();
        let end = match status {
            Some(status) => format!("ended with {status}"),
            None => format!("did not end within {PATIENCE:?}"),
        };
        panic!(
            "the child {end} after {} of {} look-ups; it said {:?}",
            answers.len(),
            paths.len(),
            String::from_utf8_lossy(&stderr[..stderr.len().min(300)])
        );
    }
    answers
}

fn answer(line: &str) -> Answer {
    let numbers: Vec<usize> = line.split(' ').map(|n| n.parse().unwrap()).collect();
    let &[width, latin1, nanos, memory, named] = numbers.as_slice() else {
        panic!("{line:?}");
    };
    Answer {
        found: EditorConfig {
            tab_width: u8::try_from(width).ok().filter(|width| *width > 0),
            latin1: latin1 == 1,
        },
        took: Duration::from_nanos(nanos as u64),
        memory,
        named,
    }
}

/// The work of the child; nothing in a test program that is no child.
pub fn look_up_what_is_asked() {
    let (Some(asked), Some(answers)) = (std::env::var_os(ASKED), std::env::var_os(ANSWERS)) else {
        return;
    };
    let asked = fs::read_to_string(asked).unwrap();
    let mut answers = File::create(answers).unwrap();
    for path in asked.lines() {
        let mut untold = Untold::new();
        // The peak starts again from what is in use now.
        fs::write("/proc/self/clear_refs", "5").unwrap();
        let (before, began) = (status_kib("VmRSS:"), processor_nanos());
        let found = editorconfig(Path::new(path));
        let took = processor_nanos() - began;
        let memory = status_kib("VmHWM:").saturating_sub(before) * 1024;
        let width = found.tab_width.unwrap_or(0);
        let named = untold.take().len();
        let latin1 = u8::from(found.latin1);
        writeln!(answers, "{width} {latin1} {took} {memory} {named}").unwrap();
    }
}

/// The time this thread has been on a processor.
fn processor_nanos() -> u64 {
    let stat = fs::read_to_string("/proc/thread-self/schedstat").unwrap();
    stat.split(' ').next().unwrap().parse().unwrap()
}

/// The line `name` of this process's status, in KiB.
fn status_kib(name: &str) -> usize {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find_map(|line| line.strip_prefix(name));
    let kib = line.unwrap().trim().trim_end_matches(" kB");
    kib.parse().unwrap()
}
