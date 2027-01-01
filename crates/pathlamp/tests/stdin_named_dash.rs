//! `-` is standard input also where the working directory holds a file
//! or a directory named `-`: every command that takes it answers as it
//! does without one, and `./-` names the file or directory. The real
//! binary, a pipe the test holds, a server per case in its own working
//! directory, every wait bounded, every child killed and reaped on
//! drop.

mod common;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// What the producer writes: the identifier at line 1, column 3 is
/// `Head`.
const PIPED: &str = "# Head\n\nfirst\n";
/// What a file `-` holds: there it is `Zork`.
const IN_FILE: &str = "# Zork\n\nfrom the file\n";

/// What the working directory holds under the name `-`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Named {
    Nothing,
    File,
    Directory,
}

/// A directory with `run/` for the sockets and `work/` to run in.
fn work_tree(named: Named) -> (tempfile::TempDir, PathBuf) {
    let dir = common::scratch("cl-dash-", "/run/pathlamp/t1.sock");
    let base = fs::canonicalize(dir.path()).unwrap();
    let work = base.join("work");
    fs::create_dir_all(base.join("run")).unwrap();
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("other.md"), "# Other\n\nbeside\n").unwrap();
    match named {
        Named::Nothing => {}
        Named::File => fs::write(work.join("-"), IN_FILE).unwrap(),
        Named::Directory => {
            fs::create_dir(work.join("-")).unwrap();
            fs::write(work.join("-/inside.txt"), "inside\n").unwrap();
        }
    }
    (dir, base)
}

fn command(base: &Path, args: &[&str]) -> Command {
    let mut command = common::pathlamp();
    command
        .args(args)
        .env("XDG_RUNTIME_DIR", base.join("run"))
        .env_remove("PATHLAMP_SOCKET")
        .env_remove("COLUMNS")
        .current_dir(base.join("work"));
    command
}

/// Starts `command`, one at a time over all tests here. On macOS a pipe is
/// made first and closed to other programs after: one started in between by
/// another test would hold this one's input open for as long as it runs.
fn spawn(command: &mut Command) -> Child {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    command.spawn().unwrap()
}

/// The exit status of `child`, killed and reaped when it has not ended
/// within `TIMEOUT`. What it prints here is smaller than a pipe holds.
fn finish(mut child: Child, what: &[&str]) -> (Option<i32>, String) {
    let give_up = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= give_up {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{what:?} did not end within {TIMEOUT:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let mut said = String::new();
    if status.success() {
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut said)
            .unwrap();
    } else {
        child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut said)
            .unwrap();
    }
    (status.code(), said)
}

/// A session served headless with a pipe on its standard input.
struct Rig {
    base: PathBuf,
    _dir: tempfile::TempDir,
    child: Child,
    producer: Option<ChildStdin>,
}

impl Rig {
    fn start(named: Named) -> Rig {
        let (dir, base) = work_tree(named);
        let mut child = spawn(
            command(&base, &["serve", "--headless"])
                .args(["--session", "t1", "--size", "100x30"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null()),
        );
        let producer = child.stdin.take();
        let rig = Rig {
            base,
            _dir: dir,
            child,
            producer,
        };
        let socket = rig.base.join("run/pathlamp/t1.sock");
        let give_up = Instant::now() + TIMEOUT;
        while Stream::connect(&socket).is_err() {
            assert!(Instant::now() < give_up, "the socket never accepted");
            std::thread::sleep(Duration::from_millis(10));
        }
        rig
    }

    /// A `ctl` call: its result, or its error object.
    fn ask(&self, args: &[&str]) -> Result<Value, Value> {
        let child = spawn(
            command(&self.base, &["ctl", "--session", "t1"])
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        );
        let (status, said) = finish(child, args);
        let value = serde_json::from_str(&said)
            .unwrap_or_else(|e| panic!("{args:?} said `{said}` ({status:?}): {e}"));
        if status == Some(0) {
            Ok(value)
        } else {
            Err(value)
        }
    }

    fn result(&self, args: &[&str]) -> Value {
        self.ask(args)
            .unwrap_or_else(|error| panic!("{args:?} failed: {error}"))
    }

    /// Opens `-`, has the producer write `PIPED` and waits until the
    /// document holds it.
    fn open_stdin(&mut self) {
        self.result(&["doc.open", "path=-"]);
        let producer = self.producer.as_mut().expect("the producer is open");
        producer.write_all(PIPED.as_bytes()).unwrap();
        producer.flush().unwrap();
        let give_up = Instant::now() + TIMEOUT;
        while !self.result(&["doc.text", "path=-"])["text"]
            .as_str()
            .is_some_and(|text| text.contains("first"))
        {
            assert!(Instant::now() < give_up, "`-` never showed the input");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The answer to `args` and what the session then holds, with the
    /// scratch directory's own name taken out, so that two sessions can
    /// be compared.
    fn answer(&self, args: &[&str]) -> Value {
        let answer = match self.ask(args) {
            // What a symbol command found, not how far the index is.
            Ok(result) if args[0].starts_with("sym.") && args[0] != "sym.outline" => {
                json!({"name": result["name"], "path": result["path"]})
            }
            Ok(result) => json!({ "result": result }),
            Err(error) if error["data"]["kind"] == "sym.not_found" => {
                json!({"error": "sym.not_found", "name": error["data"]["name"]})
            }
            Err(error) => json!({ "error": error }),
        };
        let session = self.result(&["session.info"]);
        let all = json!({
            "answer": answer,
            "current": session["current"],
            "documents": session["documents"],
        });
        let text = all
            .to_string()
            .replace(&*self.base.to_string_lossy(), "BASE");
        serde_json::from_str(&text).unwrap()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Runs `case` for every item, each on a thread of its own; all the
/// failures at once.
fn side_by_side<T: Sync + std::fmt::Debug>(
    items: &[T],
    case: impl Fn(&T) -> Result<(), String> + Sync,
) {
    let failures: Vec<String> = std::thread::scope(|scope| {
        let cases: Vec<_> = items
            .iter()
            .map(|item| {
                let case = &case;
                scope.spawn(move || case(item).map_err(|e| format!("{item:?}: {e}")))
            })
            .collect();
        cases
            .into_iter()
            .filter_map(|case| {
                case.join()
                    .unwrap_or_else(|_| Err("the case panicked, see above".to_owned()))
                    .err()
            })
            .collect()
    });
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// What standard input is when the command is asked.
#[derive(Clone, Copy, Debug)]
enum State {
    Open,
    Closed,
    NeverOpened,
}

/// The answer to `args` in a session where `-` is `state`.
fn asked(named: Named, state: State, args: &[&str]) -> Value {
    let mut rig = Rig::start(named);
    rig.result(&["doc.open", "path=other.md"]);
    match state {
        State::NeverOpened => {}
        State::Open => rig.open_stdin(),
        State::Closed => {
            rig.open_stdin();
            // Without a path: `-` is the current document.
            rig.result(&["doc.close"]);
        }
    }
    rig.answer(args)
}

/// Each command in each state answers beside each of `named` as it does
/// with nothing there.
fn as_without(named: &[Named], states: &[State], commands: &[&[&str]]) {
    let mut cases = Vec::new();
    for &args in commands {
        for &state in states {
            cases.push((args, state));
        }
    }
    side_by_side(&cases, |&(args, state)| {
        let without = asked(Named::Nothing, state, args);
        for &named in named {
            let with = asked(named, state, args);
            if with != without {
                return Err(format!(
                    "with a {named:?} `-`:\n  {with}\nwithout:\n  {without}"
                ));
            }
        }
        Ok(())
    });
}

const BOTH: &[Named] = &[Named::File, Named::Directory];
const STATES: &[State] = &[State::Open, State::Closed, State::NeverOpened];

#[test]
fn doc_info_and_close_mean_standard_input_beside_a_file_or_directory_named_dash() {
    as_without(
        BOTH,
        STATES,
        &[&["doc.info", "path=-"], &["doc.close", "path=-"]],
    );
}

#[test]
fn sym_at_a_position_in_dash_reads_standard_input_beside_a_file_or_directory_named_dash() {
    as_without(
        BOTH,
        STATES,
        &[
            &["sym.definition", "path=-", "line=1", "col=3"],
            &["sym.references", "path=-", "line=1", "col=3"],
            &["sym.callers", "path=-", "line=1", "col=3"],
            &["sym.callees", "path=-", "line=1", "col=3"],
        ],
    );
}

/// `pathlamp run` with `PIPED` on standard input: the status and what it
/// printed, on standard output or else on standard error.
fn piped(named: Named, args: &[&str]) -> (Option<i32>, String) {
    let (_dir, base) = work_tree(named);
    let mut child = spawn(
        command(&base, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    );
    // A command that reads a file does not read its input.
    let _ = child.stdin.take().unwrap().write_all(PIPED.as_bytes());
    let (status, said) = finish(child, args);
    (status, said.replace(&*base.to_string_lossy(), "BASE"))
}

#[test]
fn run_means_its_input_by_dash_beside_a_file_or_directory_named_dash() {
    let commands: &[&[&str]] = &[
        &["run", "doc.info", "path=-"],
        &["run", "doc.close", "path=-"],
        &["run", "sym.definition", "path=-", "line=1", "col=3"],
        &["run", "sym.references", "path=-", "line=1", "col=3"],
    ];
    side_by_side(commands, |args| {
        // How far the index is may differ: compare what was asked about.
        let said = |named| {
            let (status, said) = piped(named, args);
            let value: Value = serde_json::from_str(&said).unwrap_or(Value::Null);
            if value["data"]["kind"] == "sym.not_found" {
                (status, value["data"]["name"].to_string())
            } else if args[1] == "sym.references" && status == Some(0) {
                (status, value["name"].to_string())
            } else {
                (status, said)
            }
        };
        let without = said(Named::Nothing);
        for &named in BOTH {
            let with = said(named);
            if with != without {
                return Err(format!(
                    "with a {named:?} `-`: {with:?}, without: {without:?}"
                ));
            }
        }
        Ok(())
    });
}

/// A mark in `-`, the stream closed: the jump opens standard input
/// again, not the directory.
#[test]
fn mark_jump_to_closed_dash_opens_standard_input_beside_a_directory_named_dash() {
    side_by_side(&["name=A", "name='"], |&name| {
        let jumped = |named| {
            let mut rig = Rig::start(named);
            rig.result(&["doc.open", "path=other.md"]);
            rig.open_stdin();
            // Upper case: a lower-case mark belongs to the current
            // document. `'` is the place left by the jump.
            rig.result(&["mark.set", "name=A", "path=-", "line=3"]);
            rig.result(&["nav.goto", "path=other.md"]);
            // Without a path, `doc.close` closes the current document:
            // first `other.md`, then `-`.
            rig.result(&["doc.close"]);
            rig.result(&["doc.close"]);
            rig.answer(&["mark.jump", name])
        };
        let without = jumped(Named::Nothing);
        for &named in BOTH {
            let with = jumped(named);
            if with != without {
                return Err(format!(
                    "with a {named:?} `-`:\n  {with}\nwithout:\n  {without}"
                ));
            }
        }
        Ok(())
    });
}

/// Once `./-` has been opened, `-` is still standard input and not that
/// document: a reader of `-` answers as in a session with nothing of
/// that name, open or closed.
#[test]
fn dash_is_still_standard_input_when_the_file_or_directory_is_open_too() {
    let commands: &[&[&str]] = &[
        &["doc.info", "path=-"],
        &["doc.close", "path=-"],
        &["doc.text", "path=-"],
        &["doc.blocks", "path=-"],
        &["doc.outline", "path=-"],
    ];
    let mut cases = Vec::new();
    for &args in commands {
        for state in [State::Open, State::Closed] {
            cases.push((args, state));
        }
    }
    side_by_side(&cases, |&(args, state)| {
        // The answer alone: the sessions differ in what else is open.
        let without = asked(Named::Nothing, state, args)["answer"].take();
        for &named in BOTH {
            let mut rig = Rig::start(named);
            rig.open_stdin();
            if matches!(state, State::Closed) {
                rig.result(&["doc.close"]);
            }
            rig.result(&["doc.open", "path=./-"]);
            let mut with = rig.answer(args);
            // Opening the other document raised no revision of `-`.
            let answer = with["answer"].take();
            if answer != without {
                return Err(format!(
                    "with an open {named:?} `-`:\n  {answer}\nwithout:\n  {without}"
                ));
            }
            let other = "BASE/work/-";
            let kept = with["documents"]
                .as_array()
                .is_some_and(|all| all.iter().any(|d| d["path"] == other));
            if !kept {
                return Err(format!("the {named:?} `./-` was closed: {with}"));
            }
        }
        Ok(())
    });
}

/// The command line: `pathlamp -` piped on, `pathlamp render -` and no
/// FILE at all render the input, not a directory named `-`.
#[test]
fn the_command_line_renders_its_input_by_dash_beside_a_directory_named_dash() {
    let commands: &[&[&str]] = &[&["-"], &["render", "-"], &[]];
    side_by_side(commands, |args| {
        let without = piped(Named::Nothing, args);
        for &named in BOTH {
            let with = piped(named, args);
            if with != without {
                return Err(format!(
                    "with a {named:?} `-`: {with:?}, without: {without:?}"
                ));
            }
        }
        Ok(())
    });
}

// Guards: these hold before the change and must hold after it.

/// The commands that already mean standard input by `-` beside a file or
/// directory of that name.
#[test]
fn the_other_commands_already_mean_standard_input_by_dash() {
    as_without(
        BOTH,
        STATES,
        &[
            &["doc.reload", "path=-"],
            &["doc.text", "path=-"],
            &["doc.parse", "path=-"],
            &["doc.blocks", "path=-"],
            &["doc.links", "path=-"],
            &["doc.outline", "path=-"],
            &["sym.outline", "path=-"],
            &["text.search", "path=-", "pattern=first"],
            &["mark.set", "name=a", "path=-"],
            &["mark.set", "name=b", "path=-", "line=3"],
            &["doc.open", "path=-"],
            &["nav.goto", "path=-"],
            &["nav.goto", "path=-", "line=1"],
        ],
    );
}

#[test]
fn mark_jump_already_opens_dash_beside_a_file_named_dash() {
    side_by_side(&["open", "closed"], |&state| {
        let jumped = |named| {
            let mut rig = Rig::start(named);
            rig.result(&["doc.open", "path=other.md"]);
            rig.open_stdin();
            rig.result(&["mark.set", "name=A", "path=-", "line=3"]);
            if state == "closed" {
                rig.result(&["doc.close"]);
            } else {
                rig.result(&["doc.open", "path=other.md"]);
            }
            rig.answer(&["mark.jump", "name=A"])
        };
        let (without, with) = (jumped(Named::Nothing), jumped(Named::File));
        if with != without {
            return Err(format!("{with}\nwithout:\n  {without}"));
        }
        Ok(())
    });
}

/// `./-` names the file or the directory, to a command and on the
/// command line. `nav.goto` goes to a place in a file, so it refuses the
/// directory as it refuses any other.
#[test]
fn dot_slash_dash_names_the_file_or_directory() {
    side_by_side(BOTH, |&named| {
        let (kind, shows) = match named {
            Named::Directory => ("directory", "inside.txt"),
            _ => ("markdown", "from the file"),
        };
        let mut rig = Rig::start(named);
        rig.open_stdin();
        let opened = rig.result(&["doc.open", "path=./-"]);
        let path = rig.base.join("work/-").to_string_lossy().into_owned();
        if opened["path"] != *path || opened["kind"] != kind {
            return Err(format!("doc.open: {opened}"));
        }
        rig.result(&["doc.close"]);
        match (named, rig.ask(&["nav.goto", "path=./-"])) {
            (Named::File, Ok(location)) if location["path"] == *path => {}
            (Named::Directory, Err(error)) if error["data"]["kind"] == "doc.unreadable" => {}
            (_, answer) => return Err(format!("nav.goto: {answer:?}")),
        }
        for args in [
            &["run", "doc.open", "path=./-"][..],
            &["./-"],
            &["render", "./-"],
        ] {
            let (status, said) = piped(named, args);
            let wanted = if args[0] == "run" { kind } else { shows };
            if status != Some(0) || !said.contains(wanted) {
                return Err(format!("{args:?} ({status:?}): {said}"));
            }
        }
        Ok(())
    });
}

/// A link names a file, also one written `-`: there is no standard input
/// in a document's links.
#[test]
fn a_link_to_dash_or_dot_slash_dash_leads_to_the_file_or_directory() {
    let mut cases = Vec::new();
    for &named in BOTH {
        for link in ["l1", "l2"] {
            cases.push((named, link));
        }
    }
    side_by_side(&cases, |&(named, link)| {
        let mut rig = Rig::start(named);
        fs::write(rig.base.join("work/links.md"), "[a](./-) [b](-)\n").unwrap();
        rig.open_stdin();
        rig.result(&["doc.open", "path=links.md"]);
        let followed = rig.result(&["nav.follow", &format!("link={link}")]);
        let path = rig.base.join("work/-").to_string_lossy().into_owned();
        if followed["location"]["path"] != *path {
            return Err(format!("{followed}"));
        }
        Ok(())
    });
}
