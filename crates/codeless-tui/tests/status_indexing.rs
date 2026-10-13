//! The status line says `indexing…` from the first `sym.progressed`
//! of a `sym.index` job until its `sym.finished`, whatever state it
//! finishes in. The client keeps this from the events alone.

mod token_colours_common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::command::Bus;
use codeless_layout::Glyphs;
use codeless_term::ColorDepth;
use codeless_tui::{Client, Event, EventLoop, Viewing};
use serde_json::{Value, json};
use token_colours_common::{SIZE, caps};

struct Screen {
    view: EventLoop,
    bus: Bus,
}

fn viewing() -> Screen {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-indexing-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.rs");
    std::fs::write(&file, "fn main() {}\n").unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let bus = session.registry().bus().clone();
    let mut view = EventLoop::new(session, Client::new_virtual(caps(ColorDepth::Rgb)), SIZE);
    view.open(file.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    Screen { view, bus }
}

impl Screen {
    /// Turns the loop once the events published are queued.
    fn turn(&mut self) {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: "view.info".into(),
                params: json!({}),
                reply: Some(reply),
            })
            .unwrap();
        while answer.try_recv().is_err() {
            self.view.turn().unwrap();
        }
    }

    fn rows(&mut self) -> Vec<String> {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: "view.render".into(),
                params: json!({}),
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                let result: Value = result.unwrap();
                return result["lines"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|line| line.as_str().unwrap().to_owned())
                    .collect();
            }
        }
    }

    fn indexing(&mut self) -> bool {
        self.rows().iter().any(|row| row.contains("indexing…"))
    }
}

#[test]
fn the_status_line_says_indexing_while_an_index_job_reports_progress() {
    let mut screen = viewing();
    assert!(!screen.indexing(), "nothing before");
    screen.bus.publish(
        "sym.progressed",
        json!({"job": "j1", "progress": {"files": 50, "symbols": 120}}),
    );
    screen.turn();
    assert!(screen.indexing(), "{:#?}", screen.rows());
}

#[test]
fn the_status_line_stops_saying_indexing_when_the_job_finishes() {
    let mut screen = viewing();
    screen.bus.publish(
        "sym.progressed",
        json!({"job": "j1", "progress": {"files": 50, "symbols": 120}}),
    );
    screen.turn();
    assert!(screen.indexing());
    screen.bus.publish(
        "sym.finished",
        json!({"job": "j1", "state": "done",
               "result": {"root": "/p", "files": 60, "symbols": 120, "cached": 0}}),
    );
    screen.turn();
    assert!(!screen.indexing(), "{:#?}", screen.rows());
}

#[test]
fn a_cancelled_index_job_does_not_leave_indexing_on_the_status_line() {
    let mut screen = viewing();
    screen.bus.publish(
        "sym.progressed",
        json!({"job": "j1", "progress": {"files": 50, "symbols": 120}}),
    );
    screen.turn();
    assert!(screen.indexing());
    screen
        .bus
        .publish("sym.finished", json!({"job": "j1", "state": "cancelled"}));
    screen.turn();
    assert!(!screen.indexing(), "{:#?}", screen.rows());
}
