//! A state file (bookmarks, visited files, search history) that is there
//! and cannot be parsed is kept under another name before it is written
//! anew, and the reader is told; one that cannot be read is not written
//! over. Reading alone renames nothing.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A kind of state, and a command whose run writes it.
struct Kind {
    dir: &'static str,
    write: &'static [&'static str],
    read: &'static [&'static str],
}

const BOOKMARKS: Kind = Kind {
    dir: "bookmarks",
    write: &["bookmark.set", "name=here", "path=a.md"],
    read: &["bookmark.list"],
};
const VISITED: Kind = Kind {
    dir: "visited",
    write: &["doc.open", "path=a.md"],
    read: &["nav.visited"],
};
const HISTORY: Kind = Kind {
    dir: "search-history",
    write: &["--wait", "search.tree", "pattern=needle"],
    read: &["search.history"],
};
const KINDS: [&Kind; 3] = [&BOOKMARKS, &VISITED, &HISTORY];

/// No JSON, JSON of another shape, and nothing at all.
const DAMAGED: [&str; 4] = ["{\"here\": \"/", "\u{1b}[31mnot json\n", "17", ""];

struct Sandbox {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = tempfile::Builder::new()
            .prefix("cl-dmg-")
            .tempdir()
            .unwrap();
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        for file in ["a.md", "b.md"] {
            fs::write(dir.path().join("project").join(file), "# needle\n").unwrap();
        }
        Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .arg("run")
            .args(args)
            .current_dir(self.root.join("project"))
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("XDG_CACHE_HOME", self.root.join("cache"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("HOME", self.root.join("home"))
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null());
        command
    }

    /// Runs a command that succeeds; what it said on standard error.
    fn run(&self, args: &[&str]) -> String {
        let output = self.command(args).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}: {}", said(&output));
        said(&output)
    }

    /// The state file of `kind`, which a first run made and names.
    fn file(&self, kind: &Kind) -> PathBuf {
        assert_eq!(self.run(kind.write), "");
        let mut files = fs::read_dir(self.root.join("state/pathlamp").join(kind.dir))
            .unwrap()
            .map(|entry| entry.unwrap().path());
        let file = files.next().unwrap();
        assert_eq!(files.next(), None);
        file
    }
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// `file` with `end` after its name.
fn beside(file: &Path, end: &str) -> PathBuf {
    let mut name = file.file_name().unwrap().to_os_string();
    name.push(end);
    file.with_file_name(name)
}

/// The names in the directory of `file`, but for its own.
fn others(file: &Path) -> Vec<PathBuf> {
    let mut others: Vec<PathBuf> = fs::read_dir(file.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path != file)
        .collect();
    others.sort();
    others
}

fn parses(file: &Path) -> bool {
    serde_json::from_slice::<serde_json::Value>(&fs::read(file).unwrap()).is_ok()
}

#[test]
fn a_damaged_file_is_kept_under_another_name_and_the_reader_is_told() {
    for kind in KINDS {
        for damaged in DAMAGED {
            let sandbox = Sandbox::new();
            let file = sandbox.file(kind);
            fs::write(&file, damaged).unwrap();
            let kept = beside(&file, ".damaged");
            let said = sandbox.run(kind.write);
            let context = format!("{} {damaged:?}: {said:?}", kind.dir);
            assert_eq!(
                fs::read(&kept).ok().as_deref(),
                Some(damaged.as_bytes()),
                "{context}"
            );
            assert!(parses(&file), "{context}");
            assert_eq!(said.lines().count(), 1, "{context}");
            assert!(said.contains(kept.to_str().unwrap()), "{context}");
            assert!(pathlamp_platform::private::is_private(&kept).unwrap());
            assert_eq!(sandbox.run(kind.write), "", "{context}");
        }
    }
}

#[test]
fn an_older_damaged_file_stays_and_the_new_one_gets_a_number() {
    for kind in KINDS {
        let sandbox = Sandbox::new();
        let file = sandbox.file(kind);
        for (text, end) in [
            ("first", ".damaged"),
            ("second", ".damaged.2"),
            ("third", ".damaged.3"),
        ] {
            fs::write(&file, text).unwrap();
            let said = sandbox.run(kind.write);
            assert!(
                said.contains(beside(&file, end).to_str().unwrap()),
                "{said:?}"
            );
        }
        for (text, end) in [
            ("first", ".damaged"),
            ("second", ".damaged.2"),
            ("third", ".damaged.3"),
        ] {
            assert_eq!(fs::read_to_string(beside(&file, end)).unwrap(), text);
        }
    }
}

#[test]
fn reading_alone_renames_nothing_and_says_nothing() {
    for kind in KINDS {
        let sandbox = Sandbox::new();
        let file = sandbox.file(kind);
        fs::write(&file, "not json").unwrap();
        assert_eq!(sandbox.run(kind.read), "");
        assert_eq!(fs::read_to_string(&file).unwrap(), "not json");
        assert_eq!(others(&file), Vec::<PathBuf>::new());
    }
}

#[test]
fn a_state_directory_that_is_not_there_is_no_damage() {
    let sandbox = Sandbox::new();
    for kind in KINDS {
        assert_eq!(sandbox.run(kind.write), "");
    }
}

#[test]
fn two_sessions_that_write_at_once_lose_neither_file() {
    for kind in KINDS {
        let sandbox = Sandbox::new();
        let file = sandbox.file(kind);
        let older = beside(&file, ".damaged");
        for round in 0..10 {
            for path in others(&file) {
                fs::remove_file(path).unwrap();
            }
            fs::write(&older, "older").unwrap();
            fs::write(&file, format!("newer {round}")).unwrap();
            let sessions: Vec<_> = (0..2)
                .map(|_| {
                    sandbox
                        .command(kind.write)
                        .stdout(Stdio::null())
                        .stderr(Stdio::piped())
                        .spawn()
                        .unwrap()
                })
                .collect();
            for session in sessions {
                let output = session.wait_with_output().unwrap();
                assert_eq!(output.status.code(), Some(0), "{}", said(&output));
            }
            assert_eq!(fs::read_to_string(&older).unwrap(), "older");
            assert!(parses(&file));
            let newer = format!("newer {round}");
            assert!(
                others(&file)
                    .iter()
                    .any(|path| fs::read_to_string(path).unwrap() == newer),
                "{}: {:?}",
                kind.dir,
                others(&file)
            );
        }
    }
}

/// One session over `run --batch`, asked one line at a time.
#[test]
fn a_file_mended_while_the_session_runs_is_read_and_kept() {
    for (kind, again) in [
        (
            &BOOKMARKS,
            r#""bookmark.set","params":{"name":"b","path":"b.md"}"#,
        ),
        (&VISITED, r#""doc.open","params":{"path":"b.md"}"#),
        (&HISTORY, r#""search.tree","params":{"pattern":"other"}"#),
    ] {
        let sandbox = Sandbox::new();
        let file = sandbox.file(kind);
        let mended = fs::read(&file).unwrap();
        fs::write(&file, "not json").unwrap();
        let mut batch = sandbox
            .command(&["--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = batch.stdin.take().unwrap();
        let mut stdout = BufReader::new(batch.stdout.take().unwrap());
        let mut ask = |request: &str| {
            writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":{request}}}"#).unwrap();
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            serde_json::from_str::<serde_json::Value>(&line).unwrap()["result"].clone()
        };
        let read = format!(r#""{}""#, kind.read[0]);
        let count = |result: serde_json::Value| {
            let list = result.as_object().unwrap().values().next().unwrap();
            list.as_array().unwrap().len()
        };
        assert_eq!(count(ask(&read)), 0, "{}", kind.dir);
        fs::write(&file, &mended).unwrap();
        ask(again);
        assert_eq!(count(ask(&read)), 2, "{}", kind.dir);
        drop(stdin);
        let output = batch.wait_with_output().unwrap();
        assert_eq!(said(&output), "");
        assert_eq!(others(&file), Vec::<PathBuf>::new());
    }
}

#[cfg(unix)]
mod unix {
    use std::fs::Permissions;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use std::time::Duration;

    use pathlamp_ptytest::{Harness, Options, Size};

    use super::*;

    fn set_mode(path: &Path, mode: u32) {
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    }

    /// Takes every right to `file` away; `false` when it can be read all
    /// the same, as root can, and there is nothing to test.
    fn forbid(file: &Path) -> bool {
        set_mode(file, 0o000);
        fs::read(file).is_err()
    }

    #[test]
    fn a_bookmark_is_refused_where_the_file_cannot_be_read() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&BOOKMARKS);
        let before = fs::read(&file).unwrap();
        if !forbid(&file) {
            return;
        }
        for args in [
            BOOKMARKS.write,
            &["bookmark.delete", "name=here"] as &[&str],
        ] {
            let output = sandbox.command(args).output().unwrap();
            let said = said(&output);
            assert_eq!(output.status.code(), Some(1), "{args:?}: {said}");
            let error: serde_json::Value = serde_json::from_str(&said).unwrap();
            assert_eq!(error["code"], 1003, "{said}");
            assert_eq!(error["data"]["kind"], "fs.unreadable", "{said}");
            assert_eq!(error["data"]["path"], file.to_str().unwrap(), "{said}");
        }
        assert_eq!(sandbox.run(BOOKMARKS.read), "");
        set_mode(&file, 0o600);
        assert_eq!(fs::read(&file).unwrap(), before);
        assert_eq!(others(&file), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_visit_or_a_search_leaves_a_file_that_cannot_be_read_and_says_so_once() {
        for kind in [&VISITED, &HISTORY] {
            let sandbox = Sandbox::new();
            let file = sandbox.file(kind);
            let before = fs::read(&file).unwrap();
            if !forbid(&file) {
                return;
            }
            let mut batch = sandbox.command(&["--batch"]);
            let mut batch = batch
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let requests = if kind.dir == "visited" {
                concat!(
                    r#"{"jsonrpc":"2.0","id":1,"method":"doc.open","params":{"path":"a.md"}}"#,
                    "\n",
                    r#"{"jsonrpc":"2.0","id":2,"method":"doc.open","params":{"path":"b.md"}}"#,
                    "\n",
                )
            } else {
                concat!(
                    r#"{"jsonrpc":"2.0","id":1,"method":"search.tree","params":{"pattern":"a"}}"#,
                    "\n",
                    r#"{"jsonrpc":"2.0","id":2,"method":"search.tree","params":{"pattern":"b"}}"#,
                    "\n",
                )
            };
            let mut stdin = batch.stdin.take().unwrap();
            stdin.write_all(requests.as_bytes()).unwrap();
            drop(stdin);
            let output = batch.wait_with_output().unwrap();
            let said = said(&output);
            assert_eq!(said.lines().count(), 1, "{}: {said:?}", kind.dir);
            assert!(said.contains(file.to_str().unwrap()), "{said:?}");
            set_mode(&file, 0o600);
            assert_eq!(fs::read(&file).unwrap(), before);
            assert_eq!(others(&file), Vec::<PathBuf>::new());
        }
    }

    #[test]
    fn what_stands_in_the_files_place_and_cannot_be_read_stays() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&BOOKMARKS);
        fs::remove_file(&file).unwrap();

        fs::create_dir(&file).unwrap();
        let output = sandbox.command(BOOKMARKS.write).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{}", said(&output));
        assert!(file.is_dir());
        fs::remove_dir(&file).unwrap();

        // A link to a file that is not there, and one to a pipe, whose
        // open would wait for a writer.
        let pipe = sandbox.root.join("pipe");
        let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        for target in [sandbox.root.join("gone"), pipe] {
            symlink(&target, &file).unwrap();
            let output = sandbox.command(BOOKMARKS.write).output().unwrap();
            assert_eq!(output.status.code(), Some(1), "{}", said(&output));
            assert_eq!(fs::read_link(&file).unwrap(), target);
            fs::remove_file(&file).unwrap();
        }
        assert_eq!(others(&file), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_link_to_a_damaged_file_leaves_that_file_and_keeps_its_bytes() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&BOOKMARKS);
        let target = sandbox.root.join("mine.json");
        fs::write(&target, "not json").unwrap();
        fs::remove_file(&file).unwrap();
        symlink(&target, &file).unwrap();
        sandbox.run(BOOKMARKS.write);
        assert_eq!(fs::read_to_string(&target).unwrap(), "not json");
        let kept = beside(&file, ".damaged");
        assert_eq!(fs::read_to_string(&kept).unwrap(), "not json");
        assert!(pathlamp_platform::private::is_private(&kept).unwrap());
    }

    #[test]
    fn the_status_line_of_the_viewer_says_that_a_file_is_kept_aside() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&VISITED);
        fs::write(&file, "not json").unwrap();
        let root = sandbox.root.display();
        let line = format!(
            "cd '{root}/project' && exec env -i PATH=/usr/bin:/bin TERM=xterm-256color \
             HOME='{root}/home' XDG_STATE_HOME='{root}/state' XDG_CACHE_HOME='{root}/cache' \
             XDG_RUNTIME_DIR='{root}/run' '{}' --no-query a.md",
            env!("CARGO_BIN_EXE_pathlamp"),
        );
        let size = Size {
            cols: 200,
            rows: 24,
        };
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let viewer = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], size, options).unwrap();
        let limit = Duration::from_secs(20);
        let shown = viewer.wait_for(
            |screen| {
                screen
                    .rows()
                    .last()
                    .is_some_and(|row| row.contains(".json.damaged is kept aside"))
            },
            limit,
        );
        assert!(shown.is_ok(), "{:#?}", viewer.screen().rows());
        viewer.send_keys("q").unwrap();
        assert_eq!(viewer.wait_exit(limit).unwrap().exit_code(), 0);
        assert_eq!(
            fs::read_to_string(beside(&file, ".damaged")).unwrap(),
            "not json"
        );
    }
}
