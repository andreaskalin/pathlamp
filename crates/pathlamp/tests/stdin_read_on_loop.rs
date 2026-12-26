//! Standard input in a served session is never read on the main loop:
//! `-` as a path, for the commands that open a document and for those
//! that only read one. The real binary serving headless, a pipe the
//! test holds, a server per case, every wait bounded, every child
//! killed and reaped on drop.

mod common;
#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);
/// A command that has not answered by now is taken to be reading
/// standard input to its end.
const ANSWER: Duration = Duration::from_secs(5);

const HEAD: &str = "# Head\n\nfirst\n\n";
const TAIL: &str = "late words\n";

/// What a command said: its result, its error object, or nothing within
/// the bound.
type Answer = Result<Result<Value, Value>, String>;

struct Rig {
    base: PathBuf,
    _dir: tempfile::TempDir,
    child: Child,
    producer: Option<ChildStdin>,
}

impl Rig {
    fn start() -> Rig {
        let dir = common::scratch("cl-rol-", "/run/pathlamp/t1.sock");
        let base = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(base.join("run")).unwrap();
        fs::create_dir_all(base.join("work")).unwrap();
        fs::write(base.join("work/other.md"), "# Other\n\nbeside\n").unwrap();
        let mut child = command(&base, &["serve", "--headless"])
            .args(["--session", "t1", "--size", "100x30"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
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

    fn write(&mut self, text: &str) {
        let producer = self.producer.as_mut().expect("the producer is open");
        producer.write_all(text.as_bytes()).unwrap();
        producer.flush().unwrap();
    }

    /// A `ctl` call that is killed when it has not answered in `ANSWER`.
    /// The answers here are far smaller than what a pipe holds.
    fn ask(&self, args: &[&str]) -> Answer {
        let mut child = command(&self.base, &["ctl", "--session", "t1"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let give_up = Instant::now() + ANSWER;
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= give_up {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{args:?} did not answer within {ANSWER:?}"));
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
        let value = serde_json::from_str(&said)
            .map_err(|e| format!("{args:?} said `{said}` ({status}): {e}"))?;
        Ok(if status.success() {
            Ok(value)
        } else {
            Err(value)
        })
    }

    /// The result of a command that must succeed.
    fn result(&self, args: &[&str]) -> Result<Value, String> {
        self.ask(args)?
            .map_err(|error| format!("{args:?} failed: {error}"))
    }

    /// Waits until the open document `-` holds every one of `wanted`.
    fn shows(&self, wanted: &[&str]) -> Result<(), String> {
        let give_up = Instant::now() + ANSWER;
        loop {
            let text = self.result(&["doc.text", "path=-"])?["text"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if wanted.iter().all(|part| text.contains(part)) {
                return Ok(());
            }
            if Instant::now() >= give_up {
                return Err(format!("`-` never showed {wanted:?}; it shows {text:?}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn command(base: &std::path::Path, args: &[&str]) -> Command {
    let mut command = common::pathlamp();
    command
        .args(args)
        .env("XDG_RUNTIME_DIR", base.join("run"))
        .env_remove("PATHLAMP_SOCKET")
        .current_dir(base.join("work"));
    command
}

/// Well under a second: the bound `doc.open` is held to in
/// `stdin_idle_producer.rs`.
const OPEN_WITHIN: Duration = Duration::from_millis(900);

#[test]
fn goto_of_dash_on_a_silent_pipe_answers_at_once_and_shows_later_output() {
    // A busy machine can make any one run slow: the fastest of some counts.
    let mut last = None;
    let goto = || {
        let rig = Rig::start();
        let started = Instant::now();
        let location = rig.result(&["nav.goto", "path=-"]).unwrap();
        let took = started.elapsed();
        last = Some((rig, location));
        [took]
    };
    in_turns(1, goto, |&[took]| took < OPEN_WITHIN)
        .unwrap_or_else(|[took]| panic!("nav.goto took {took:?}"));
    let (mut rig, location) = last.expect("one run at least");
    assert_eq!(location["path"], "-", "{location}");
    let info = rig.result(&["session.info"]).unwrap();
    assert_eq!(info["current"], "-", "{info}");

    rig.write(HEAD);
    rig.shows(&[HEAD]).unwrap();
    rig.write(TAIL);
    rig.shows(&[HEAD, TAIL]).unwrap();
}

/// Time for the server to read what was just written while `-` is
/// closed, which nothing reports. A fixed wait that only shapes the
/// case: an implementation that is right passes however it ends.
const SETTLE: Duration = Duration::from_millis(800);

/// Opens `-` with `HEAD`, runs `before`, closes it, lets the producer
/// write `TAIL`, and opens it again by `opener`: it is the current
/// document and holds both. A history step has no case: closing `-`
/// removes its history entries (P103).
fn opens_again(before: &[&[&str]], opener: &[&str]) -> Result<(), String> {
    let mut rig = Rig::start();
    rig.result(&["doc.open", "path=other.md"])?;
    rig.result(&["doc.open", "path=-"])?;
    rig.write(HEAD);
    rig.shows(&[HEAD])?;
    for args in before {
        rig.result(args)?;
    }
    rig.result(&["doc.close", "path=-"])?;
    rig.write(TAIL);
    std::thread::sleep(SETTLE);
    rig.result(opener)?;
    let info = rig.result(&["session.info"])?;
    if info["current"] != "-" {
        return Err(format!("`-` is not current: {info}"));
    }
    rig.shows(&[HEAD, TAIL])
}

#[test]
fn doc_open_of_dash_after_a_close_shows_all_that_has_arrived() {
    opens_again(&[], &["doc.open", "path=-"]).unwrap();
}

#[test]
fn goto_of_dash_after_a_close_opens_it_again() {
    opens_again(&[], &["nav.goto", "path=-"]).unwrap();
}

#[test]
fn mark_jump_to_a_mark_in_closed_dash_opens_it_again() {
    // Upper case: a lower-case mark belongs to the current document.
    opens_again(
        &[&["mark.set", "name=A", "path=-", "line=3"]],
        &["mark.jump", "name=A"],
    )
    .unwrap();
}

#[test]
fn mark_jump_to_the_place_before_the_last_jump_opens_closed_dash_again() {
    opens_again(&[&["nav.goto", "path=other.md"]], &["mark.jump", "name='"]).unwrap();
}

/// Every command that only reads the file `path` names, with what it
/// needs to get that far. `mark.set` is here twice: with and without a
/// position. The `sym.*` ones read it to find the identifier at a
/// position; with a `name` they do not.
const READERS: &[&[&str]] = &[
    &["doc.parse"],
    &["doc.blocks"],
    &["doc.links"],
    &["doc.outline"],
    &["doc.text"],
    &["sym.outline"],
    &["text.search", "pattern=first"],
    &["mark.set", "name=a"],
    &["mark.set", "name=b", "line=1"],
    &["sym.definition", "line=1", "col=3"],
    &["sym.references", "line=1", "col=3"],
    &["sym.callers", "line=1", "col=3"],
    &["sym.callees", "line=1", "col=3"],
];

fn on_dash<'a>(reader: &[&'a str]) -> Vec<&'a str> {
    let mut args = reader.to_vec();
    args.insert(1, "path=-");
    args
}

/// Runs `case` for every reader, each on a thread and a server of its
/// own, so that one that hangs blocks no other; all failures at once.
fn every_reader(case: impl Fn(&[&str]) -> Result<(), String> + Sync) {
    let failures: Vec<String> = std::thread::scope(|scope| {
        let cases: Vec<_> = READERS
            .iter()
            .map(|reader| {
                let case = &case;
                scope.spawn(move || case(&on_dash(reader)).map_err(|e| format!("{reader:?}: {e}")))
            })
            .collect();
        cases
            .into_iter()
            .filter_map(|case| case.join().unwrap().err())
            .collect()
    });
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn refused(rig: &Rig, args: &[&str], code: u32, kind: &str) -> Result<(), String> {
    match rig.ask(args)? {
        Err(error) if error["code"] == code && error["data"]["kind"] == kind => Ok(()),
        answer => Err(format!("{args:?}: expected {code} {kind}, got {answer:?}")),
    }
}

#[test]
fn a_reader_of_dash_never_opened_is_refused_and_takes_nothing() {
    every_reader(|args| {
        let mut rig = Rig::start();
        rig.write(HEAD);
        refused(&rig, args, 1001, "doc.not_open")?;
        // No stream was started: there is nothing to reload.
        refused(&rig, &["doc.reload", "path=-"], 1003, "doc.not_a_file")?;
        rig.write(TAIL);
        rig.result(&["doc.open", "path=-"])?;
        rig.shows(&[HEAD, TAIL])
    });
}

#[test]
fn a_reader_of_dash_closed_is_refused_and_takes_nothing() {
    every_reader(|args| {
        let mut rig = Rig::start();
        rig.result(&["doc.open", "path=-"])?;
        rig.write(HEAD);
        rig.shows(&[HEAD])?;
        rig.result(&["doc.close", "path=-"])?;
        refused(&rig, args, 1001, "doc.not_open")?;
        rig.write(TAIL);
        rig.result(&["doc.open", "path=-"])?;
        rig.shows(&[HEAD, TAIL])
    });
}

/// An open `-` is what its document holds: reading it takes nothing from
/// standard input, which only the stream's reader reads.
#[test]
fn a_reader_of_open_dash_reads_it_and_takes_nothing() {
    every_reader(|args| {
        let mut rig = Rig::start();
        rig.result(&["doc.open", "path=-"])?;
        rig.write(HEAD);
        rig.shows(&[HEAD])?;
        match rig.ask(args)? {
            Ok(_) => {}
            // The identifier was found in it; nothing defines it.
            Err(error) if error["data"]["kind"] == "sym.not_found" => {}
            Err(error) => return Err(error.to_string()),
        }
        rig.write(TAIL);
        // `sym.references` shows its results: back to `-`.
        rig.result(&["doc.open", "path=-"])?;
        rig.shows(&[HEAD, TAIL])
    });
}

// Guards: these hold before the change and must hold after it.

/// `pathlamp run` with `input` on standard input: the status and what it
/// printed, on standard output or else on standard error.
fn run(args: &[&str], input: &str) -> (Option<i32>, String) {
    let dir = common::scratch("cl-rol-", "/run/pathlamp/t1.sock");
    let base = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir_all(base.join("run")).unwrap();
    fs::create_dir_all(base.join("work")).unwrap();
    let mut child = command(&base, &["run"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Smaller than what a pipe holds, so the write does not block.
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let give_up = Instant::now() + TIMEOUT;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= give_up {
            let _ = child.kill();
            let _ = child.wait();
            panic!("run {args:?} did not end within {TIMEOUT:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let output = child.wait_with_output().unwrap();
    let said = if output.status.success() {
        output.stdout
    } else {
        output.stderr
    };
    (output.status.code(), String::from_utf8(said).unwrap())
}

#[test]
fn run_reads_dash_from_its_input() {
    let markdown = "# Head\n\nfirst [beside](other.md)\n";
    let script = "#!/bin/sh\nshout() {\n  echo hi\n}\n";
    // The command, its input, the status and what shows it read it.
    let cases: &[(&[&str], &str, i32, &str)] = &[
        (&["doc.parse"], markdown, 0, "beside"),
        (&["doc.blocks"], markdown, 0, "beside"),
        (&["doc.links"], markdown, 0, "other.md"),
        (&["doc.outline"], markdown, 0, "Head"),
        (&["doc.text"], markdown, 0, "first"),
        (&["sym.outline"], script, 0, "shout"),
        (&["text.search", "pattern=first"], markdown, 0, "\"line\":3"),
        (&["mark.set", "name=a"], markdown, 0, "{}"),
        (&["mark.set", "name=b", "line=3"], markdown, 0, "{}"),
        (&["sym.definition", "line=1", "col=3"], markdown, 1, "Head"),
        (&["sym.references", "line=1", "col=3"], markdown, 0, "Head"),
        (&["sym.callers", "line=1", "col=3"], markdown, 0, "Head"),
        (&["sym.callees", "line=1", "col=3"], markdown, 0, "Head"),
        (&["doc.open"], markdown, 0, "\"markdown\""),
        (&["nav.goto", "line=3"], markdown, 0, "\"line\":3"),
    ];
    for (reader, input, status, shows) in cases {
        let (code, said) = run(&on_dash(reader), input);
        assert_eq!(code, Some(*status), "{reader:?}: {said}");
        assert!(said.contains(shows), "{reader:?}: {said}");
    }
}
