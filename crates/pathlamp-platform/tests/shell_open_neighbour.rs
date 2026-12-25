//! `spawn::shell_open` opens what it is given and never runs the program
//! beside it: `a.cmd` beside a file `a`. This test only exists on
//! Windows, and runs on the Windows CI job. The form of the path that
//! makes it so is tested on every system in `shell_path`.
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_platform::paths::canonicalize;
use pathlamp_platform::spawn::shell_open;

/// How long a `.cmd` may take to leave its marker, a first start on a
/// busy runner included.
const DEADLINE: Duration = Duration::from_secs(60);

/// How long a call of `shell_open` is waited for. For a file with no
/// associated program Windows may ask which one to use, and the call may
/// last as long as the question.
const CALL: Duration = Duration::from_secs(15);

/// Something to open, alone in a directory with a `.cmd` of its name.
struct Case {
    what: &'static str,
    /// What is opened.
    open: PathBuf,
    /// The `.cmd` beside it, which adds a line to `marker` when it runs.
    script: PathBuf,
    marker: PathBuf,
}

impl Case {
    /// `name` (a file, or a folder) and `<name>.cmd` in the new directory
    /// `root\<dir>`; `typed` is the path to open, below that directory.
    fn new(root: &Path, dir: &str, what: &'static str, name: &str, typed: &str) -> Case {
        let dir = root.join(dir);
        fs::create_dir(&dir).unwrap();
        if what.starts_with("a folder") {
            fs::create_dir(dir.join(name)).unwrap();
        } else {
            fs::write(dir.join(name), "text\r\n").unwrap();
        }
        let (script, marker) = script(&dir, name);
        // Joined as text: `Path::join` is not to tidy what is typed.
        let open = PathBuf::from(format!("{}{typed}", dir.display()));
        Case {
            what,
            open,
            script,
            marker,
        }
    }

    /// The same, with `prefix` before the path that is opened.
    fn typed_after(mut self, prefix: &str) -> Case {
        self.open = PathBuf::from(format!("{prefix}{}", self.open.display()));
        self
    }

    /// The same, with the path that is opened as pathlamp keeps the path
    /// of a document.
    fn canonical(mut self) -> Case {
        self.open = canonicalize(&self.open).unwrap();
        self
    }
}

/// Writes `<name>.cmd` in `dir`; its path and its marker's. `%~dp0` is
/// the script's own directory, whatever directory it is started in.
fn script(dir: &Path, name: &str) -> (PathBuf, PathBuf) {
    let script = dir.join(format!("{name}.cmd"));
    fs::write(&script, "@echo ran>> \"%~dp0marker\"\r\n").unwrap();
    (script, dir.join("marker"))
}

/// `shell_open` on a thread of its own, so that a question on the screen
/// does not hold the test; `None` when the call has not returned in time.
fn open(path: &Path) -> Option<Result<(), String>> {
    let (sender, receiver) = mpsc::channel();
    let path = path.to_owned();
    thread::spawn(move || {
        let _ = sender.send(shell_open(&path));
    });
    receiver.recv_timeout(CALL).ok()
}

/// How many times the script of `marker` has run.
fn runs(marker: &Path) -> usize {
    fs::read_to_string(marker).map_or(0, |text| text.lines().count())
}

/// Opens `script` by its own name and waits until it has run.
#[track_caller]
fn run_by_its_own_name(script: &Path, marker: &Path) {
    let outcome = open(script);
    let start = Instant::now();
    while runs(marker) == 0 {
        assert!(
            start.elapsed() < DEADLINE,
            "{} left no marker, so this test can show nothing: {outcome:?}",
            script.display()
        );
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn what_is_opened_never_runs_the_cmd_beside_it() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let cases = [
        Case::new(root, "1", "a file with no extension", "a", r"\a"),
        Case::new(
            root,
            "2",
            "a file with a space after its last dot",
            "b v1.0 x",
            r"\b v1.0 x",
        ),
        Case::new(root, "3", "a folder", "c", r"\c"),
        Case::new(root, "4", "a name with a trailing dot", "a", r"\a."),
        Case::new(root, "5", "a name after a slash", "a", "/a"),
        Case::new(root, "6", "a dotfile", ".gitignore", r"\.gitignore"),
        Case::new(root, "7", "a device path", "a", r"\a").typed_after(r"\\.\"),
        Case::new(root, "8", "a folder by its device path", "a", r"\a").typed_after(r"\\.\"),
        Case::new(root, "9", "a folder in the extended form", "a", r"\a").typed_after(r"\\?\"),
        Case::new(root, "10", "a file by its canonical path", "a", r"\a").canonical(),
        Case::new(root, "11", "a folder by its canonical path", "a", r"\a").canonical(),
    ];

    for case in &cases {
        let outcome = open(&case.open);
        println!("{}: {outcome:?}", case.what);
        // Nothing found is nothing run, but nothing opened either.
        if let Some(Err(reason)) = &outcome {
            assert!(
                !reason.starts_with("the file was not found")
                    && !reason.starts_with("the path was not found"),
                "{} ({}): {reason}",
                case.what,
                case.open.display()
            );
        }
    }

    // The control: a `.cmd` started after all of them has run by now, so
    // one started by them has had its time.
    let control = root.join("control");
    fs::create_dir(&control).unwrap();
    let (script, marker) = script(&control, "control");
    run_by_its_own_name(&script, &marker);
    let ran: Vec<&str> = cases
        .iter()
        .filter(|case| runs(&case.marker) > 0)
        .map(|case| case.what)
        .collect();
    assert!(ran.is_empty(), "the `.cmd` beside these ran: {ran:?}");

    // Each of the same scripts does leave its marker by its own name, and
    // once: a second line is a neighbour that was only slow.
    for case in &cases {
        run_by_its_own_name(&case.script, &case.marker);
    }
    for case in &cases {
        assert_eq!(
            runs(&case.marker),
            1,
            "the `.cmd` beside {} ran more than when opened by its own name",
            case.what
        );
    }
}
