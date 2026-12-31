//! What the tests of a large file that is parsed beside the loop share
//! (release 5, large-file-parsed-beside-the-loop): files of some 270 KiB of
//! every kind, and a session with a loop and a change poster, as the viewer
//! has, whose `doc.read` jobs wait at a gate. Nothing waits on a clock but
//! the watchdogs, which only fail a test that hangs.
#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use pathlamp_core::command::{Error, Event};
use pathlamp_core::{Document, Session};
use serde_json::{Value, json};

#[path = "../links_reload_common/mod.rs"]
mod links_reload_common;
pub use links_reload_common::Gate;

/// The command of the job that parses.
pub const READ: &str = "doc.read";

/// The size over which a file is parsed by a job.
pub const LIMIT: usize = 256 * 1024;

pub const WATCHDOG: Duration = Duration::from_secs(60);

/// `line` for 0, 1, 2… until the text is over the size.
pub fn repeated(line: impl Fn(usize) -> String) -> String {
    let mut text = String::new();
    for n in 0.. {
        if text.len() > LIMIT + 8 * 1024 {
            break;
        }
        text.push_str(&line(n));
    }
    text
}

pub fn csv() -> String {
    let rows = repeated(|n| format!("{n},name {n},\"a, {n}\",{}.50,some words\n", n * 7));
    format!("id,name,note,price,words\n{rows}")
}

pub fn markdown() -> String {
    repeated(|n| {
        format!(
            "## Part {n}\n\nSome *words* of part {n}, and a [link](other.md).\n\n\
             - one of {n}\n- two of {n}\n\n| a | b |\n|---|---|\n| {n} | x |\n\n\
             ```rust\nfn part_{n}() {{}}\n```\n\n"
        )
    })
}

/// Some hundred functions, and between them lines over the default of
/// `source.long_line_threshold`, which no highlighter reads: a debug build
/// takes seconds for the symbols of as much code.
pub fn source() -> String {
    repeated(|n| {
        let item = |i: usize| format!("/// Item {i}.\nfn item_{i}() {{\n    call({i});\n}}\n\n");
        let items: String = (20 * n..20 * (n + 1)).map(item).collect();
        let long = "x".repeat(24_000);
        format!("{items}const LONG_{n}: &str = \"{long}\";\n\n")
    })
}

/// Of many short lines, which `format.max_line` lets through.
pub fn data() -> String {
    let items = repeated(|n| format!("  {{\"id\": {n}, \"label\": \"item {n}\"}},\n"));
    format!("[\n{items}  {{\"id\": -1}}\n]\n")
}

/// The output of a program, with its colours.
pub fn coloured() -> String {
    repeated(|n| format!("\u{1b}[32mok\u{1b}[0m step {n} \u{1b}[1;31mred {n}\u{1b}[0m end\n"))
}

pub fn plain() -> String {
    repeated(|n| format!("line {n} of a text that no parser is for\n"))
}

/// A project with a small `other.md` and `small.md`, and an `.editorconfig`
/// that gives every file a tab width of 3.
pub struct Project {
    pub dir: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Project {
    pub fn new() -> Project {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-large-file-")
            .tempdir()
            .unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        fs::create_dir(dir.join(".git")).unwrap();
        fs::write(
            dir.join(".editorconfig"),
            "root = true\n\n[*]\ntab_width = 3\n",
        )
        .unwrap();
        fs::write(dir.join("other.md"), "# Other\n\nbody\n\nmore\n").unwrap();
        Project { dir, _tmp: tmp }
    }

    /// The path of the file `name`, which gets `text`.
    pub fn file(&self, name: &str, text: &str) -> String {
        fs::write(self.dir.join(name), text).unwrap();
        self.path(name)
    }

    pub fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }
}

/// A session, its loop and what it published.
pub struct Reader {
    pub session: Session,
    pub gate: Gate,
    /// While true a job that comes through the gate panics.
    pub broken: Arc<AtomicBool>,
    /// The paths the change poster was called with.
    pub posted: Receiver<String>,
    post: Sender<String>,
    events: Receiver<Event>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.gate.open();
    }
}

impl Reader {
    fn new(streams: bool) -> Reader {
        Reader::with(Session::new(), streams)
    }

    /// With a `session` of the test's own; with a loop and a change poster
    /// if it `streams`.
    pub fn with(mut session: Session, streams: bool) -> Reader {
        session.set_cache_dir(None);
        let gate = Gate::default();
        let broken = Arc::new(AtomicBool::new(false));
        let (wait, breaks) = (gate.hook(), Arc::clone(&broken));
        session.hold_reading(move || {
            wait();
            assert!(!breaks.load(Ordering::SeqCst), "the test fails this job");
        });
        let (post, posted) = mpsc::channel();
        let events = session.registry().bus().subscribe_in_process("*");
        let mut reader = Reader {
            session,
            gate,
            broken,
            posted,
            post,
            events,
        };
        if streams {
            reader.stream();
        }
        reader
    }

    /// Gives the session a loop and a change poster, if it had none.
    pub fn stream(&mut self) {
        let post = self.post.clone();
        self.session.set_job_waker(|| {});
        self.session.set_change_poster(move |path| {
            let _ = post.send(path);
        });
    }

    /// With a loop and a change poster; every `doc.read` job is held.
    pub fn held() -> Reader {
        Reader::new(true)
    }

    /// Without, as `pathlamp run`: every file is parsed at once.
    pub fn at_once() -> Reader {
        Reader::new(false)
    }

    pub fn ask(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        self.session.dispatch(method, params)
    }

    #[track_caller]
    pub fn call(&mut self, method: &str, params: Value) -> Value {
        match self.ask(method, params.clone()) {
            Ok(answer) => answer,
            Err(error) => panic!("{method} {params}: {error:?}"),
        }
    }

    #[track_caller]
    pub fn open(&mut self, path: &str) -> Value {
        self.call("doc.open", json!({ "path": path }))
    }

    #[track_caller]
    pub fn info(&mut self, path: &str) -> Value {
        self.call("doc.info", json!({ "path": path }))
    }

    /// The jobs of `command`, as `(job, state)`, oldest first.
    pub fn jobs(&mut self, command: &str) -> Vec<(String, String)> {
        let of_it = |job: &&Value| job["command"] == command;
        let text = |job: &Value, key: &str| job[key].as_str().unwrap().to_owned();
        self.call("job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(of_it)
            .map(|job| (text(job, "job"), text(job, "state")))
            .collect()
    }

    /// The states of the jobs of `command`.
    pub fn states(&mut self, command: &str) -> Vec<String> {
        let jobs = self.jobs(command).into_iter();
        jobs.map(|(_, state)| state).collect()
    }

    /// Turns the loop until no job of `command` runs.
    pub fn settle(&mut self, command: &str) {
        let give_up = Instant::now() + WATCHDOG;
        while self.states(command).iter().any(|state| state == "running") {
            assert!(Instant::now() < give_up, "{command} never ended");
            std::thread::yield_now();
            self.session.collect_jobs();
        }
    }

    /// Lets the held jobs go and takes in what they made.
    pub fn release(&mut self) {
        self.gate.open();
        self.settle(READ);
        self.session.collect_jobs();
    }

    /// The loop turns, and commands run, many times.
    pub fn turn_often(&mut self) {
        for _ in 0..20 {
            self.session.collect_jobs();
            self.call("doc.list", json!({}));
        }
    }

    /// The current document, at revision 0: how often it was read is no
    /// part of what it is.
    pub fn document(&self) -> Document {
        let document = self.session.current_document().expect("a document");
        Document {
            revision: 0,
            ..(*document).clone()
        }
    }

    /// Every event since the last call of this or of [`Reader::events`].
    pub fn every_event(&mut self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// The data of the events of `name` since the last call, which drops
    /// every other.
    pub fn events(&mut self, name: &str) -> Vec<Value> {
        let events = self.events.try_iter();
        events
            .filter(|event| event.name == name)
            .map(|event| event.data)
            .collect()
    }

    /// `doc.outline` of the current document, whole.
    pub fn outline(&mut self, method: &str) -> Value {
        for command in ["doc.highlight", "doc.data_outline"] {
            self.call(method, json!({}));
            let jobs = self.jobs(command);
            for (job, _) in jobs.iter().filter(|(_, state)| state == "running") {
                self.session.wait_job(job, Some(WATCHDOG)).unwrap();
            }
        }
        self.call(method, json!({}))
    }
}

/// Whether `info` is of the text of a file that is still being parsed.
#[track_caller]
pub fn assert_reading(info: &Value) {
    assert_eq!(info["kind"], "text", "{info}");
    assert_eq!(info["revision"], 1, "{info}");
    assert_eq!(info["complete"], json!(false), "{info}");
    assert!(info["job"].is_string(), "{info}");
}

/// Whether `info` is of a document that nothing is awaited for.
#[track_caller]
pub fn assert_whole(info: &Value, kind: &str, revision: u64) {
    assert_eq!(info["kind"], kind, "{info}");
    assert_eq!(info["revision"], json!(revision), "{info}");
    assert_eq!(info.get("complete"), None, "{info}");
    assert_eq!(info.get("job"), None, "{info}");
}
