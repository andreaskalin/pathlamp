//! A state file (bookmarks, visited files, search history) that is there
//! and cannot be parsed is kept under another name before it is written
//! anew, and the reader is told; one that cannot be read is not written
//! over. Reading alone renames nothing.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};

use serde_json::{Value, json};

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

/// One session over `run --batch`, asked one line at a time.
struct Session {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Session {
    fn start(mut command: Command) -> Session {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Session {
            child,
            stdin,
            stdout,
        }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.stdin, "{request}").unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert!(response.get("error").is_none(), "{response}");
        response["result"].clone()
    }

    fn search(&mut self, pattern: &str) {
        self.ask("search.tree", json!({ "pattern": pattern }));
    }

    fn searches(&mut self) -> Vec<String> {
        patterns(&self.ask("search.history", json!({})))
    }

    /// Ends the session; what it said on standard error.
    fn end(self) -> String {
        drop(self.stdin);
        said(&self.child.wait_with_output().unwrap())
    }
}

fn patterns(history: &Value) -> Vec<String> {
    let entries = history["entries"].as_array().unwrap();
    entries
        .iter()
        .map(|entry| entry["pattern"].as_str().unwrap().to_owned())
        .collect()
}

/// The searches that a later process lists.
fn kept_searches(sandbox: &Sandbox) -> Vec<String> {
    let output = sandbox.command(HISTORY.read).output().unwrap();
    patterns(&serde_json::from_slice(&output.stdout).unwrap())
}

#[test]
fn a_search_over_a_damaged_history_is_listed_once() {
    let sandbox = Sandbox::new();
    let file = sandbox.file(&HISTORY);
    fs::write(&file, "not json").unwrap();
    let mut session = Session::start(sandbox.command(&["--batch"]));
    session.search("one");
    assert_eq!(session.searches(), ["one"]);
    session.search("two");
    assert_eq!(session.searches(), ["two", "one"]);
    session.end();
    assert_eq!(kept_searches(&sandbox), ["two", "one"]);
}

#[test]
fn a_damaged_history_holds_no_more_than_the_limit() {
    let sandbox = Sandbox::new();
    let file = sandbox.file(&HISTORY);
    fs::write(&file, "not json").unwrap();
    let mut session = Session::start(sandbox.command(&["--batch"]));
    session.ask(
        "config.set",
        json!({"name": "search.history_size", "value": 1}),
    );
    session.search("one");
    assert_eq!(session.searches(), ["one"]);
    session.end();
    assert_eq!(kept_searches(&sandbox), ["one"]);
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
            &["bookmark.delete", "name=absent"],
            &["bookmark.jump", "name=here"],
            &["bookmark.list"],
        ] {
            let output = sandbox.command(args).output().unwrap();
            let said = said(&output);
            assert_eq!(output.status.code(), Some(1), "{args:?}: {said}");
            let error: serde_json::Value = serde_json::from_str(&said).unwrap();
            assert_eq!(error["code"], 1003, "{said}");
            assert_eq!(error["data"]["kind"], "fs.unreadable", "{said}");
            assert_eq!(error["data"]["path"], file.to_str().unwrap(), "{said}");
        }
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
    fn what_was_searched_while_the_history_could_not_be_read_is_merged_once() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&HISTORY);
        if !forbid(&file) {
            return;
        }
        let mut session = Session::start(sandbox.command(&["--batch"]));
        session.search("needle");
        set_mode(&file, 0o600);
        assert_eq!(session.searches(), ["needle"]);
        session.search("two");
        assert_eq!(session.searches(), ["two", "needle"]);
        session.end();
        assert_eq!(kept_searches(&sandbox), ["two", "needle"]);
    }

    #[test]
    fn a_merged_history_holds_no_more_than_the_limit() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&HISTORY);
        if !forbid(&file) {
            return;
        }
        let mut session = Session::start(sandbox.command(&["--batch"]));
        session.ask(
            "config.set",
            json!({"name": "search.history_size", "value": 2}),
        );
        session.search("a");
        session.search("b");
        set_mode(&file, 0o600);
        assert_eq!(session.searches(), ["b", "a"]);
        session.end();
    }

    /// `run ARGS` where no file can be written: the limit on the size of
    /// one is nothing.
    fn full(sandbox: &Sandbox, args: &[&str]) -> Command {
        let run = sandbox.command(args);
        let mut command = common::command("/bin/sh");
        command
            .args(["-c", "trap '' XFSZ; ulimit -f 0; exec \"$0\" \"$@\""])
            .arg(run.get_program())
            .args(run.get_args())
            .current_dir(run.get_current_dir().unwrap());
        for (name, value) in run.get_envs() {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        command
    }

    #[test]
    fn a_write_that_fails_is_told_once_and_the_command_succeeds() {
        for kind in KINDS {
            for damaged in [false, true] {
                let sandbox = Sandbox::new();
                let file = sandbox.file(kind);
                if damaged {
                    fs::write(&file, "not json").unwrap();
                }
                let before = fs::read(&file).unwrap();
                let output = full(&sandbox, kind.write).output().unwrap();
                let said = said(&output);
                let context = format!("{} {damaged}: {said:?}", kind.dir);
                assert_eq!(output.status.code(), Some(0), "{context}");
                assert_eq!(said.lines().count(), 1, "{context}");
                let told = format!("{} is not written: ", file.display());
                assert!(said.contains(&told), "{context}");
                assert_eq!(fs::read(&file).unwrap(), before, "{context}");
                assert_eq!(others(&file), Vec::<PathBuf>::new(), "{context}");
            }
        }
    }

    #[test]
    fn two_writes_that_fail_are_told_once_and_the_list_stays() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&BOOKMARKS);
        let mut session = Session::start(full(&sandbox, &["--batch"]));
        session.ask("bookmark.set", json!({"name": "b", "path": "b.md"}));
        session.ask("bookmark.set", json!({"name": "c", "path": "b.md"}));
        let list = session.ask("bookmark.list", json!({}));
        assert_eq!(list["bookmarks"].as_array().unwrap().len(), 3);
        let said = session.end();
        assert_eq!(said.lines().count(), 1, "{said:?}");
        assert!(said.contains(file.to_str().unwrap()), "{said:?}");
    }

    #[test]
    fn a_deletion_that_could_not_be_written_stays_in_the_sessions_list() {
        let sandbox = Sandbox::new();
        sandbox.file(&BOOKMARKS);
        let mut session = Session::start(full(&sandbox, &["--batch"]));
        session.ask("bookmark.delete", json!({"name": "here"}));
        let list = session.ask("bookmark.list", json!({}));
        assert_eq!(list["bookmarks"].as_array().unwrap().len(), 0);
        session.end();
    }

    #[test]
    fn another_reason_for_one_file_is_told_too() {
        let sandbox = Sandbox::new();
        let file = sandbox.file(&HISTORY);
        if !forbid(&file) {
            return;
        }
        let mut session = Session::start(full(&sandbox, &["--batch"]));
        session.search("a");
        set_mode(&file, 0o600);
        session.search("b");
        session.search("c");
        let said = session.end();
        assert_eq!(said.lines().count(), 2, "{said:?}");
        assert!(said.contains("is not written over: "), "{said:?}");
        assert!(said.contains("is not written: "), "{said:?}");
    }

    #[test]
    fn a_session_with_no_state_directory_says_nothing() {
        let sandbox = Sandbox::new();
        for kind in KINDS {
            let mut command = full(&sandbox, kind.write);
            command.env_remove("HOME").env_remove("XDG_STATE_HOME");
            let output = command.output().unwrap();
            assert_eq!(output.status.code(), Some(0), "{}", said(&output));
            assert_eq!(said(&output), "", "{}", kind.dir);
        }
    }

    #[test]
    fn a_pipe_and_a_link_to_nothing_are_named_for_what_they_are() {
        let sandbox = Sandbox::new();
        let pipe = sandbox.root.join("pipe");
        let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        for (target, what) in [
            (pipe, "is a named pipe"),
            (sandbox.root.join("gone"), "is a link to nothing"),
        ] {
            for kind in [&BOOKMARKS, &VISITED] {
                let file = match fs::read_dir(sandbox.root.join("state/pathlamp").join(kind.dir)) {
                    Ok(mut files) => files.next().unwrap().unwrap().path(),
                    Err(_) => sandbox.file(kind),
                };
                fs::remove_file(&file).unwrap();
                symlink(&target, &file).unwrap();
                let said = said(&sandbox.command(kind.write).output().unwrap());
                assert!(said.contains(what), "{}: {said:?}", kind.dir);
                fs::remove_file(&file).unwrap();
                fs::write(&file, if kind.dir == "visited" { "[]" } else { "{}" }).unwrap();
            }
        }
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
