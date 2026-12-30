//! A paste of 64 KiB with special characters in it into the `/` prompt
//! (search-takes-a-pattern) is searched for as text, as every line of
//! more than 1 KiB is, and so costs what a paste of prose of the same
//! length costs, which is the reference: the bound holds on any machine
//! and in any build. Compiled as a regular expression, the first of the
//! two takes about a hundred times that in a debug build, and the second
//! more than 200 s in a release build; so each test fails after a while
//! rather than wait.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use in_turns::in_turns;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use whole_file::read_whole;

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

fn caps() -> Caps {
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

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

fn viewer(path: &std::path::Path) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    view
}

/// A document of 5 000 lines (about 350 KiB), headings among them.
fn big_document(dir: &std::path::Path) -> std::path::PathBuf {
    let mut text = String::new();
    for i in 0..5_000 {
        if i % 500 == 0 {
            text.push_str(&format!("## Section {i}\n\n"));
        }
        text.push_str(&format!(
            "line {i} of the large document with some words in it, alpha beta gamma\n"
        ));
    }
    let path = dir.join("big.md");
    std::fs::write(&path, text).unwrap();
    path
}

/// Times the reference a paste may cost.
const TIMES: u32 = 5;

/// Far beyond what the pastes take: a test that waits this long fails.
const HANG: Duration = Duration::from_secs(60);

/// 65 520 bytes of `unit`, repeated.
fn pasted(unit: &str) -> String {
    unit.chars().cycle().take(65_520).collect()
}

/// The time one paste of `text` into an empty `/` prompt takes.
fn paste(view: &mut EventLoop, text: &str) -> Duration {
    ok(view, "keys.feed", json!({"keys": "/"}));
    let started = Instant::now();
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
    let elapsed = started.elapsed();
    ok(view, "prompt.abort", json!({}));
    elapsed
}

/// Asserts that a paste of `unit` costs little more than one of prose.
/// It runs on a thread of its own, which is left behind when it hangs.
fn costs_what_prose_costs(unit: &'static str) {
    let (done, finished) = mpsc::channel();
    let running = thread::spawn(move || {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-tui-paste-pattern-budget-")
            .tempdir()
            .unwrap();
        let mut view = viewer(&big_document(tmp.path()));
        let (prose, special) = (pasted("lorem ipsum dolor sit amet, "), pasted(unit));
        let round = || [paste(&mut view, &special), paste(&mut view, &prose)];
        let fastest = in_turns(3, round, |&[special, prose]| special < prose * TIMES);
        let _ = done.send(fastest);
    });
    match finished.recv_timeout(HANG) {
        Ok(fastest) => {
            let (Ok([special, prose]) | Err([special, prose])) = fastest;
            // It removes its directory before the program ends.
            running.join().expect("it has sent its times");
            println!("/ paste: {special:?}, of prose {prose:?}");
            assert!(
                fastest.is_ok(),
                "{special:?} for {unit:?}, {prose:?} for prose"
            );
        }
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("still waiting after {HANG:?}"),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            std::panic::resume_unwind(running.join().expect_err("it sent nothing"))
        }
    }
}

#[test]
fn a_64_kib_paste_of_a_valid_pattern_is_as_cheap_as_one_of_prose() {
    costs_what_prose_costs("lorem ipsum (dolor) sit amet. ");
}

#[test]
fn a_64_kib_paste_of_many_alternatives_is_as_cheap_as_one_of_prose() {
    costs_what_prose_costs("a.b c+ (d) [e] f? g|h ^ $ ");
}
