//! What the tests of a script that opens a large file share (release 5,
//! large-file-answers-a-script): a real main loop with a fake front end,
//! whose jobs that parse a large file wait at a gate, behind a real socket.
//! Nothing waits on a clock but the watchdogs, which only fail a test that
//! hangs.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use pathlamp_core::command::Bus;
use pathlamp_core::runtime::{Event, FrontEnd, Runtime};
use pathlamp_core::{FileWatcher, Ran, Session};
use pathlamp_platform::ipc::Stream;
use pathlamp_rpc::Server;
use serde_json::{Value, json};

#[path = "../../../pathlamp-core/tests/large_file_common/mod.rs"]
mod large_file_common;
#[allow(unused_imports)]
pub use large_file_common::{
    Gate, LIMIT, Project, WATCHDOG, assert_reading, assert_whole, csv, markdown, plain,
};

/// Watches every file, and never sees a change.
struct NoWatch;

impl FileWatcher for NoWatch {
    fn watch(&mut self, _: &Path) -> std::io::Result<()> {
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// Says which commands the keys ran.
struct Keys(Sender<String>);

impl FrontEnd for Keys {
    type Size = ();

    fn resize(&mut self, _: &mut Session, _: ()) {}

    fn keys_ran(&mut self, _: &mut Session, ran: &[Ran]) {
        for (command, _) in ran {
            let _ = self.0.send(command.clone());
        }
    }

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, _: &mut Session, _: bool) -> std::io::Result<()> {
        Ok(())
    }
}

/// A viewer without a screen, and its socket.
pub struct Viewer {
    pub server: Server,
    pub gate: Gate,
    /// While true a job that comes through the gate panics.
    pub broken: Arc<AtomicBool>,
    pub project: Project,
    pub bus: Bus,
    /// The commands the keys ran.
    pub ran: Receiver<String>,
    to_loop: Sender<Event<()>>,
    /// The request lines that came to the loop.
    asked: Arc<Mutex<Vec<String>>>,
    /// Last field: removed after the server is gone.
    _dir: tempfile::TempDir,
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.gate.open();
    }
}

impl Viewer {
    pub fn new() -> Viewer {
        Viewer::bind(true)
    }

    /// Whose server has no events, and so waits for nothing.
    pub fn without_events() -> Viewer {
        Viewer::bind(false)
    }

    fn bind(events: bool) -> Viewer {
        let dir = tempfile::Builder::new()
            .prefix("cl-large-")
            .tempdir()
            .unwrap();
        let mut session = Session::new();
        session.set_cache_dir(None);
        // A change is reloaded by the test alone.
        session.set_watcher_factory(Box::new(|_| Ok(Box::new(NoWatch))));
        session.set_change_poster(|_| {});
        let gate = Gate::default();
        let broken = Arc::new(AtomicBool::new(false));
        let (wait, breaks) = (gate.hook(), Arc::clone(&broken));
        session.hold_reading(move || {
            wait();
            assert!(!breaks.load(Ordering::SeqCst), "the test fails this job");
        });
        let bus = session.registry().bus().clone();
        let (keys, ran) = mpsc::channel();
        let (senders, sender) = mpsc::channel();
        thread::spawn(move || {
            let runtime = Runtime::new(session, Keys(keys), ());
            senders.send(runtime.sender()).unwrap();
            runtime.run().unwrap();
        });
        let to_loop: Sender<Event<()>> = sender.recv().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let sink = {
            let (to_loop, asked) = (to_loop.clone(), Arc::clone(&asked));
            move |line: String, reply| {
                asked.lock().unwrap().push(line.clone());
                to_loop.send(Event::Line { line, reply }).is_ok()
            }
        };
        let path = dir.path().join("s.sock");
        let server = if events {
            Server::bind_with_events(&path, sink, bus.clone())
        } else {
            Server::bind(&path, sink)
        }
        .unwrap();
        Viewer {
            server,
            gate,
            broken,
            project: Project::new(),
            bus,
            ran,
            to_loop,
            asked,
            _dir: dir,
        }
    }

    pub fn client(&self) -> Client {
        Client::connect(&self.server.path())
    }

    /// The reader opens `path`: a command from within the viewer.
    pub fn reader_opens(&self, path: &str) -> Value {
        self.reader_runs("doc.open", path)
    }

    /// The reader runs `method` on the file at `path`.
    pub fn reader_runs(&self, method: &str, path: &str) -> Value {
        let (reply, answer) = mpsc::channel();
        let command = Event::Command {
            method: method.to_owned(),
            params: json!({ "path": path }),
            reply: Some(reply),
        };
        self.to_loop.send(command).unwrap();
        answer.recv_timeout(WATCHDOG).unwrap().unwrap()
    }

    /// The reader types `key`.
    pub fn types(&self, key: &str) {
        self.to_loop.send(Event::Key(key.parse().unwrap())).unwrap();
    }

    /// Until `client`'s connection waits for a job, or has answered, which
    /// the test then finds: for what is to happen while it waits.
    #[track_caller]
    pub fn until_it_waits(&self, client: &mut Client) {
        let give_up = Instant::now() + WATCHDOG;
        while !self.asked("job.status") && !client.has_answer() {
            assert!(Instant::now() < give_up, "neither an answer nor a wait");
            thread::yield_now();
        }
    }

    /// Forgets what came to the loop over the socket.
    pub fn forget_asked(&self) {
        self.asked.lock().unwrap().clear();
    }

    /// Whether `method` came to the loop over the socket.
    pub fn asked(&self, method: &str) -> bool {
        let named = format!("\"{method}\"");
        let asked = self.asked.lock().unwrap();
        asked.iter().any(|line| line.contains(&named))
    }
}

/// A client whose lines are read on a thread of its own, so that waits are
/// bounded.
pub struct Client {
    writer: Stream,
    lines: Receiver<String>,
    /// A line that came and was not taken yet.
    early: Option<String>,
}

impl Client {
    pub fn connect(path: &Path) -> Client {
        let writer = Stream::connect(path).unwrap();
        let mut reader = BufReader::new(writer.try_clone().unwrap());
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                if sender.send(std::mem::take(&mut line)).is_err() {
                    return;
                }
            }
        });
        Client {
            writer,
            lines,
            early: None,
        }
    }

    pub fn write(&mut self, message: &Value) {
        writeln!(self.writer, "{message}").unwrap();
    }

    pub fn send(&mut self, id: u64, method: &str, params: Value) {
        self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    /// Without an `id`: nothing is answered.
    pub fn notify(&mut self, method: &str, params: Value) {
        self.write(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Whether a line has come that was not taken.
    pub fn has_answer(&mut self) -> bool {
        if self.early.is_none() {
            self.early = self.lines.try_recv().ok();
        }
        self.early.is_some()
    }

    /// The next line as it came.
    #[track_caller]
    pub fn line(&mut self) -> String {
        let early = self.early.take();
        early.unwrap_or_else(|| self.lines.recv_timeout(WATCHDOG).expect("a line"))
    }

    /// The lines that still come until the connection has ended.
    #[track_caller]
    pub fn rest(&mut self) -> Vec<String> {
        let mut rest: Vec<String> = self.early.take().into_iter().collect();
        loop {
            match self.lines.recv_timeout(WATCHDOG) {
                Ok(line) => rest.push(line),
                Err(mpsc::RecvTimeoutError::Disconnected) => return rest,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("the connection never ended"),
            }
        }
    }

    /// The next line, which answers the request `id`.
    #[track_caller]
    pub fn answer(&mut self, id: u64) -> Value {
        let answer: Value = serde_json::from_str(&self.line()).unwrap();
        assert_eq!(answer["id"], id, "{answer}");
        assert_eq!(answer["jsonrpc"], "2.0", "{answer}");
        answer
    }

    /// The next line, which is the result of the request `id`.
    #[track_caller]
    pub fn result(&mut self, id: u64) -> Value {
        let mut answer = self.answer(id);
        assert!(answer.get("result").is_some(), "{answer}");
        answer["result"].take()
    }

    #[track_caller]
    pub fn call(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(id, method, params);
        self.result(id)
    }

    /// The kind of every top-level block of the current document.
    #[track_caller]
    pub fn block_kinds(&mut self, id: u64) -> Vec<String> {
        let blocks = self.call(id, "doc.blocks", json!({}));
        kinds(&blocks)
    }

    /// Ends the connection in both directions.
    pub fn disconnect(self) {
        let _ = self.writer.shutdown_write();
        let _ = self.writer.shutdown_read();
    }
}

/// The kinds of the blocks that `doc.blocks` gave, each once.
pub fn kinds(blocks: &Value) -> Vec<String> {
    let blocks = blocks["blocks"].as_array().unwrap().iter();
    let mut kinds: Vec<String> = blocks
        .map(|block| block["kind"].as_str().unwrap().to_owned())
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds
}

/// `info` as `doc.open` gives it: without `unwatched`, which only
/// `doc.info` has.
pub fn as_opened(mut info: Value) -> Value {
    info.as_object_mut().unwrap().remove("unwatched");
    info
}
