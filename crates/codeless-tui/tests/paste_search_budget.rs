//! A long paste into a search prompt within its budget (release 2,
//! paste-search-budget): a paste puts up to 64 KiB into the prompt of
//! `/` or a finder in one `prompt.edit action=insert`, which asks
//! `search.update`, `search.files` or `search.headings` with that line
//! on the main loop. Each is timed on a large document or a repository
//! of a few thousand files; the bound is loose enough for a debug build
//! on a loaded machine.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The bound on a paste of 64 KiB, with the work it starts.
const BUDGET: Duration = Duration::from_millis(1500);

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

fn viewer(path: &std::path::Path) -> (EventLoop, Receiver<Published>) {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, finished)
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

/// A paste of `bytes` bytes of prose that matches nothing.
fn paste(bytes: usize) -> String {
    "lorem ipsum dolor sit amet, "
        .chars()
        .cycle()
        .take(bytes)
        .collect()
}

fn timed_paste(view: &mut EventLoop, text: &str) -> Duration {
    let started = Instant::now();
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
    started.elapsed()
}

fn settle(view: &mut EventLoop, finished: &Receiver<Published>) {
    while finished.try_recv().is_err() {
        view.turn().unwrap();
    }
}

#[test]
fn a_64_kib_paste_into_the_search_prompt_stays_within_the_budget() {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-paste-search-budget-")
        .tempdir()
        .unwrap();
    let (mut view, _) = viewer(&big_document(tmp.path()));
    ok(&mut view, "keys.feed", json!({"keys": "/"}));
    let text = paste(65_536);
    let elapsed = timed_paste(&mut view, &text);
    println!("/ paste: {} ms for 64 KiB", elapsed.as_millis());
    assert!(elapsed < BUDGET, "{elapsed:?} for 64 KiB");
}

#[test]
fn a_2_kib_paste_into_the_search_prompt_stays_within_the_budget() {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-paste-search-budget-")
        .tempdir()
        .unwrap();
    let (mut view, _) = viewer(&big_document(tmp.path()));
    ok(&mut view, "keys.feed", json!({"keys": "/"}));
    let elapsed = timed_paste(&mut view, &paste(2048));
    println!("/ paste: {} ms for 2 KiB", elapsed.as_millis());
    assert!(elapsed < BUDGET, "{elapsed:?} for 2 KiB");
}

fn repository(dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    for d in 0..60 {
        let sub = dir.join(format!("module_{d}/src"));
        std::fs::create_dir_all(&sub).unwrap();
        for f in 0..60 {
            std::fs::write(sub.join(format!("file_{f}_part.rs")), "fn main() {}\n").unwrap();
        }
    }
    std::fs::write(dir.join("main.rs"), "fn main() {}\n").unwrap();
    std::fs::canonicalize(dir.join("main.rs")).unwrap()
}

fn finder_paste(bytes: usize) -> Duration {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-paste-search-budget-")
        .tempdir()
        .unwrap();
    let (mut view, finished) = viewer(&repository(tmp.path()));
    ok(&mut view, "prompt.open", json!({"kind": "files"}));
    settle(&mut view, &finished);
    let started = Instant::now();
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": paste(bytes)}),
    );
    // A scoring job started by the paste is part of its cost.
    for _ in 0..50 {
        view.turn().unwrap();
        if finished.try_recv().is_ok() {
            break;
        }
    }
    started.elapsed()
}

#[test]
fn a_64_kib_paste_into_the_file_finder_stays_within_the_budget() {
    let elapsed = finder_paste(65_536);
    println!("g f paste: {} ms for 64 KiB", elapsed.as_millis());
    assert!(elapsed < BUDGET, "{elapsed:?} for 64 KiB");
}

#[test]
fn a_2_kib_paste_into_the_file_finder_stays_within_the_budget() {
    let elapsed = finder_paste(2048);
    println!("g f paste: {} ms for 2 KiB", elapsed.as_millis());
    assert!(elapsed < BUDGET, "{elapsed:?} for 2 KiB");
}

#[test]
fn a_64_kib_paste_into_the_heading_finder_stays_within_the_budget() {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-paste-search-budget-")
        .tempdir()
        .unwrap();
    let (mut view, _) = viewer(&big_document(tmp.path()));
    ok(&mut view, "prompt.open", json!({"kind": "headings"}));
    let elapsed = timed_paste(&mut view, &paste(65_536));
    println!("headings paste: {} ms for 64 KiB", elapsed.as_millis());
    assert!(elapsed < BUDGET, "{elapsed:?} for 64 KiB");
}
