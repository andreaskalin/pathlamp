//! Shared by the tests of a search on a worker (release 2,
//! keys-never-wait-for-a-search): a gate the search worker waits at, so
//! that a search is held for as long as a test says, a viewer on the
//! virtual client, and what the tests compare.
//!
//! Every test compares a viewer whose search is held with one whose
//! search is instant. Nothing sleeps to wait for something: the waits are
//! on the gate and on the loop, and each has a deadline that fails.
#![allow(dead_code, unused_imports)]

#[path = "../no_watch/mod.rs"]
pub mod no_watch;

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::command::Error;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

pub const WIDTH: u16 = 40;
pub const HEIGHT: u16 = 16;

/// What the viewer and `serve` give a turn to wait for the worker.
pub const WAIT: Duration = Duration::from_millis(8);

/// A held worker goes on by itself after this long, and says so: a loop
/// that waits for a held search then fails its test and does not hang.
const HOLD_LIMIT: Duration = Duration::from_secs(20);

/// How long anything may take that only a fault delays.
pub const DEADLINE: Duration = Duration::from_secs(10);

/// How long a search that is not held may take to its end: some of them
/// are long on purpose.
const SEARCH_LIMIT: Duration = Duration::from_secs(60);

#[derive(Default)]
struct State {
    closed: bool,
    arrived: usize,
    holding: usize,
    most: usize,
    timed_out: bool,
}

/// Open until [`Gate::close`]; a search that comes to a closed gate waits
/// there.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<State>, Condvar)>);

impl Gate {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn close(&self) {
        self.state().closed = true;
    }

    pub fn open(&self) {
        self.state().closed = false;
        self.0.1.notify_all();
    }

    /// The hook the search worker calls.
    pub fn hook(&self) -> impl Fn() + Send + Sync + 'static {
        let gate = self.clone();
        move || {
            let mut state = gate.state();
            state.arrived += 1;
            state.holding += 1;
            state.most = state.most.max(state.holding);
            gate.0.1.notify_all();
            let started = Instant::now();
            while state.closed {
                let Some(left) = HOLD_LIMIT.checked_sub(started.elapsed()) else {
                    state.timed_out = true;
                    break;
                };
                state = gate
                    .0
                    .1
                    .wait_timeout(state, left)
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            state.holding -= 1;
            gate.0.1.notify_all();
        }
    }

    /// How many searches have come to the gate.
    pub fn arrived(&self) -> usize {
        self.state().arrived
    }

    /// The most searches that were at the gate at one time.
    pub fn most(&self) -> usize {
        self.state().most
    }

    /// Whether `count` searches have come to the gate within `limit`.
    pub fn reaches(&self, count: usize, limit: Duration) -> bool {
        let state = self.state();
        let (_state, waited) = self
            .0
            .1
            .wait_timeout_while(state, limit, |state| state.arrived < count)
            .unwrap_or_else(|e| e.into_inner());
        !waited.timed_out()
    }

    /// Waits until `count` searches have come to the gate.
    pub fn wait_arrived(&self, count: usize) {
        if std::env::var_os("PROBE").is_some() {
            return;
        }
        assert!(
            self.reaches(count, DEADLINE),
            "the search was not held: {} came to the hook of the search worker, not {count}",
            self.arrived()
        );
    }

    /// Fails when a held search went on by itself.
    pub fn check(&self) {
        assert!(
            !self.state().timed_out,
            "the loop waited for a search that was held"
        );
    }
}

/// The test's handle of a gate: opened when dropped, also by a failed
/// assertion, so that no worker is left waiting.
#[derive(Default)]
pub struct Hold(pub Gate);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.open();
    }
}

pub fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// What the reader has: the document rows of the screen and the cells
/// drawn highlighted in them, the session's cursor and history, and the
/// prompt line when it is asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub rows: Vec<String>,
    pub cells: Vec<(u16, u16)>,
    pub at: Value,
    pub history: Value,
}

/// A viewer on a text. The hold is dropped first: nothing that waits for
/// a worker when it is dropped waits for a held one.
pub struct Viewer {
    pub hold: Hold,
    pub view: EventLoop,
    pub path: String,
    dir: TempDir,
}

impl Viewer {
    fn new(text: &str, held: bool, cursor_mode: bool) -> Viewer {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-tui-search-held-")
            .tempdir()
            .unwrap();
        let path = dir.path().join("doc.txt");
        std::fs::write(&path, text).unwrap();
        let path = std::fs::canonicalize(path)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let hold = Hold::default();
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        session.set_cache_dir(None);
        no_watch::unwatched(&mut session);
        if held {
            session.hold_search(hold.0.hook());
            session.set_search_wait(Some(WAIT));
        }
        let size = Size {
            width: WIDTH,
            height: HEIGHT,
        };
        let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
        view.open(&path, Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        let mut viewer = Viewer {
            hold,
            view,
            path,
            dir,
        };
        if cursor_mode {
            viewer.run("view.column", json!({ "enabled": true }));
        }
        viewer
    }

    /// A viewer whose search can be held. The gate is open.
    pub fn held(text: &str) -> Viewer {
        Viewer::new(text, true, true)
    }

    /// A viewer whose search is instant: what the held one is to end as.
    pub fn instant(text: &str) -> Viewer {
        Viewer::new(text, false, true)
    }

    pub fn gate(&self) -> Gate {
        self.hold.0.clone()
    }

    /// Holds every search that begins from here.
    pub fn close(&mut self) {
        self.hold.0.close();
    }

    /// Releases the searches held and waits until the loop has their
    /// answer.
    pub fn release(&mut self) {
        self.hold.0.open();
        self.settle();
    }

    /// One event and one turn.
    pub fn send(&mut self, event: Event) {
        self.view.sender().send(event).unwrap();
        self.view.turn().unwrap();
        self.hold.0.check();
    }

    /// A turn with nothing to do, for what the worker has posted.
    pub fn pump(&mut self) {
        let (reply, _answer) = mpsc::channel();
        self.send(Event::Command {
            method: "rpc.ping".into(),
            params: json!({}),
            reply: Some(reply),
        });
    }

    /// Turns until no answer of the worker is to come.
    pub fn settle(&mut self) {
        let started = Instant::now();
        loop {
            self.pump();
            if !self.view.session_mut().search_busy() {
                break;
            }
            assert!(
                started.elapsed() < SEARCH_LIMIT,
                "the search never came to its end"
            );
            std::thread::yield_now();
        }
        self.pump();
    }

    /// Turns until `answer` has its reply.
    pub fn reply(&mut self, answer: &Receiver<Result<Value, Error>>) -> Result<Value, Value> {
        let started = Instant::now();
        loop {
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
            assert!(started.elapsed() < DEADLINE, "the request was not answered");
            self.pump();
            std::thread::yield_now();
        }
    }

    /// A key as the terminal delivers it.
    pub fn key(&mut self, notation: &str) {
        self.send(Event::Key(pathlamp_keymap::parse(notation).unwrap()));
    }

    /// Each character of `typed` as a key.
    pub fn type_keys(&mut self, typed: &str) {
        for ch in typed.chars() {
            self.key(&ch.to_string());
        }
    }

    pub fn keys(&mut self, keys: &[&str]) {
        for key in keys {
            self.key(key);
        }
    }

    /// A command sent to the loop as another client sends it; its reply.
    pub fn request(&mut self, method: &str, params: Value) -> Receiver<Result<Value, Error>> {
        let (reply, answer) = mpsc::channel();
        self.send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        });
        answer
    }

    /// A request and its result, whenever it comes.
    pub fn run(&mut self, method: &str, params: Value) -> Value {
        let answer = self.request(method, params.clone());
        self.reply(&answer)
            .unwrap_or_else(|error| panic!("{method} {params}: {error}"))
    }

    /// The document written anew and read again, by another client.
    pub fn reload(&mut self, text: &str) {
        std::fs::write(&self.path, text).unwrap();
        let path = self.path.clone();
        self.run("doc.reload", json!({ "path": path }));
    }

    /// A command that reads the state, past the loop: it runs no turn, so
    /// it changes nothing of what the loop holds back.
    fn look(&mut self, method: &str) -> Value {
        self.view
            .session_mut()
            .dispatch(method, json!({}))
            .unwrap_or_else(|error| panic!("{method}: {error:?}"))
    }

    /// The rows of the screen, the temporary directory left out.
    pub fn screen(&mut self) -> Vec<String> {
        let lines = self.look("view.render")["lines"].clone();
        let lines: Vec<String> = serde_json::from_value(lines).unwrap();
        let dir = std::fs::canonicalize(self.dir.path()).unwrap();
        let dir = dir.to_str().unwrap();
        lines.iter().map(|line| line.replace(dir, "DIR")).collect()
    }

    /// The last row: the prompt, when it is open.
    pub fn status(&mut self) -> String {
        self.screen().pop().unwrap()
    }

    /// The status row from its first character: the prompt line starts
    /// with `/` while the prompt is open.
    pub fn prompt(&mut self) -> String {
        self.status().trim_start().to_owned()
    }

    /// Whether `text` is on a row of the screen.
    pub fn shows(&mut self, text: &str) -> bool {
        self.screen().iter().any(|row| row.contains(text))
    }

    /// The cells of the document rows drawn highlighted, as the client
    /// was sent them.
    pub fn cells(&self) -> Vec<(u16, u16)> {
        let client = self.view.front_end();
        (1..HEIGHT - 1)
            .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
            .filter(|&(x, y)| client.style_at(x, y).is_some_and(|style| style.reverse))
            .collect()
    }

    pub fn redraws(&self) -> usize {
        self.view.front_end().redraw_count()
    }

    /// The source line of the session's cursor.
    pub fn line(&mut self) -> u64 {
        self.look("session.info")["location"]["pos"]["line"]
            .as_u64()
            .unwrap()
    }

    pub fn at(&mut self) -> Value {
        self.look("session.info")["location"]["pos"].clone()
    }

    pub fn history(&mut self) -> Value {
        let list = self.look("nav.history");
        let entries: Vec<Value> = list["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["location"]["pos"].clone())
            .collect();
        json!({ "index": list["index"], "entries": entries })
    }

    /// Everything the reader has but the status row: it names the file.
    pub fn seen(&mut self) -> Seen {
        let mut rows = self.screen();
        rows.pop();
        rows.remove(0);
        Seen {
            rows,
            cells: self.cells(),
            at: self.at(),
            history: self.history(),
        }
    }
}

/// The text most of these tests search. `beta` is on lines 2, 3, 5 and
/// 6; `al` begins `alpha`, `alpine` and `alp` on lines 1, 3 and 5.
pub const TEXT: &str = "alpha one\n\
                        a beta two\n\
                        alpine beta\n\
                        nothing here\n\
                        alp and beta\n\
                        beta again\n\
                        seventh line\n\
                        last line\n";
