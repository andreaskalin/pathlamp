//! Shared by the tests of a job's result that the view loses or draws on
//! the wrong text: a gate the job's worker waits at, so that the job ends
//! when the test says, and a viewer on the virtual client. Nothing waits
//! on a clock but the watchdogs, which only fail a test that hangs.
#![allow(dead_code, unused_imports)]

#[path = "../no_watch/mod.rs"]
mod no_watch;

#[path = "../../../../test-support/whole_file.rs"]
mod whole_file;

use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub use no_watch::unwatched;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
pub use whole_file::read_whole;

pub const SIZE: Size = Size {
    width: 70,
    height: 20,
};

const WATCHDOG: Duration = Duration::from_secs(60);

#[derive(Default)]
struct State {
    closed: bool,
    arrived: usize,
}

/// Open until [`Gate::close`]; a worker that comes to a closed gate
/// waits there. Dropping the last handle of the test's opens it.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<State>, Condvar)>);

impl Gate {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn close(&self) {
        self.state().closed = true;
    }

    pub fn open(&self) {
        self.state().closed = false;
        self.0.1.notify_all();
    }

    /// The hook a job's worker calls.
    pub fn hook(&self) -> impl Fn() + Send + Sync + 'static {
        let gate = self.clone();
        move || {
            let mut state = gate.state();
            state.arrived += 1;
            gate.0.1.notify_all();
            while state.closed {
                state = gate.0.1.wait(state).unwrap_or_else(|e| e.into_inner());
            }
        }
    }

    /// How many workers have come to the gate.
    pub fn arrived(&self) -> usize {
        self.state().arrived
    }

    /// Waits until `count` workers have come to the gate.
    pub fn wait_arrived(&self, count: usize) {
        let state = self.state();
        let (_state, waited) = self
            .0
            .1
            .wait_timeout_while(state, WATCHDOG, |state| state.arrived < count)
            .unwrap_or_else(|e| e.into_inner());
        assert!(!waited.timed_out(), "no job came to the gate");
    }
}

/// A session that watches no file and keeps no cache.
pub fn session() -> Session {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    unwatched(&mut session);
    session
}

pub fn caps(color: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(color),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// `session` showing `path`, its first frame drawn.
pub fn viewing(session: Session, path: &str, color: ColorDepth) -> EventLoop {
    let mut view = EventLoop::new(session, Client::new_virtual(caps(color)), SIZE);
    view.open(path, Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    view
}

pub fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params: params.clone(),
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|error| {
                let error = serde_json::to_value(error).unwrap();
                panic!("{method} {params}: {error}")
            });
        }
    }
}

/// `commands` sent as one request, a batch array; their results. No job
/// is collected between them.
pub fn batch(view: &mut EventLoop, commands: &[(&str, Value)]) -> Vec<Value> {
    let line: Vec<Value> = commands
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
        })
        .collect();
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Line {
            line: Value::Array(line).to_string(),
            reply,
        })
        .unwrap();
    view.turn().unwrap();
    let answers: Vec<Value> = serde_json::from_str(&answer.try_recv().unwrap()).unwrap();
    answers
        .into_iter()
        .map(|mut answer| {
            assert!(answer.get("error").is_none(), "{answer}");
            answer["result"].take()
        })
        .collect()
}

/// `view.render`'s rows.
pub fn rows(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// Turns the loop until no job of `command` runs: the turn that collected
/// it has shown what the view takes of it.
pub fn settle(view: &mut EventLoop, command: &str) {
    let give_up = Instant::now() + WATCHDOG;
    loop {
        let jobs = ok(view, "job.list", json!({}));
        let running = jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|job| job["command"] == command && job["state"] == "running");
        if !running {
            return;
        }
        assert!(Instant::now() < give_up, "{command} never ended");
        std::thread::yield_now();
    }
}
