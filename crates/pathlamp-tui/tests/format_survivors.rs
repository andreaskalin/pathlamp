//! Edges of `format.auto` and of `view.info`'s format fields (the
//! core-mutants second part): the threshold of a file formatted by a job,
//! and the reason only shown for a reader who asked.

mod mouse_common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn opened(path: &std::path::Path, options: &[(&str, Value)], hold: bool) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    if hold {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        session.hold_formatting(move || {
            let (open, changed) = &*gate;
            let mut open = open.lock().unwrap();
            while !*open {
                open = changed.wait(open).unwrap();
            }
        });
    }
    for (name, value) in options {
        session
            .dispatch("config.set", json!({"name": name, "value": value}))
            .unwrap();
    }
    let size = Size {
        width: 60,
        height: 20,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    view
}

fn info(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["format"].clone()
}

fn large() -> String {
    let items: Vec<String> = (0..12_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    format!("[{}]\n", items.join(","))
}

#[test]
fn a_large_file_is_formatted_only_when_its_line_is_longer_than_the_threshold() {
    let text = large();
    let length = text.trim_end().len();
    let (_tmp, path) = file("big.json", &text);
    let big = ("format.max_line", json!(1_048_576));
    let equal = ("format.auto_min_line", json!(length));
    let mut view = opened(&path, &[big.clone(), equal], true);
    assert_eq!(
        info(&mut view)["enabled"],
        json!(false),
        "{}",
        info(&mut view)
    );
    let shorter = ("format.auto_min_line", json!(length - 1));
    let mut view = opened(&path, &[big, shorter], true);
    assert_eq!(
        info(&mut view)["enabled"],
        json!(true),
        "{}",
        info(&mut view)
    );
}

#[test]
fn the_reason_is_only_told_while_the_reader_asks_for_formatting() {
    let (_tmp, path) = file("notes", &format!("{{ not json {}\n", "x".repeat(300)));
    let mut view = opened(&path, &[], false);
    assert_eq!(
        info(&mut view),
        json!({"kind": "json", "enabled": false, "formatted": false})
    );
    ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(
        info(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": false, "reason": "invalid"})
    );
    ok(&mut view, "view.format", json!({"enabled": false}));
    assert_eq!(
        info(&mut view),
        json!({"kind": "json", "enabled": false, "formatted": false})
    );
}

#[test]
fn a_reload_of_a_document_shown_formatted_formats_the_new_text() {
    let (dir, path) = file("data.json", "{\"a\":1,\"b\":[1,2]}\n");
    let mut view = opened(&path, &[], false);
    ok(&mut view, "view.format", json!({"enabled": true}));
    std::fs::write(dir.path().join("data.json"), "{\"c\":3,\"d\":{\"e\":4}}\n").unwrap();
    ok(&mut view, "doc.reload", json!({}));
    view.draw().unwrap();
    assert_eq!(info(&mut view)["formatted"], json!(true));
    let rows = screen(&mut view);
    assert!(rows.iter().any(|r| r.contains("\"c\": 3,")), "{rows:?}");
    assert!(rows.iter().all(|r| !r.contains("\"a\"")), "{rows:?}");
}

#[test]
fn a_reload_of_a_document_shown_as_written_stays_as_written() {
    let (dir, path) = file("data.json", "{\"a\":1,\"b\":[1,2]}\n");
    let mut view = opened(&path, &[], false);
    std::fs::write(dir.path().join("data.json"), "{\"c\":3,\"d\":{\"e\":4}}\n").unwrap();
    ok(&mut view, "doc.reload", json!({}));
    view.draw().unwrap();
    assert_eq!(info(&mut view)["formatted"], json!(false));
    let rows = screen(&mut view);
    assert!(rows.iter().any(|r| r.contains("{\"c\":3,")), "{rows:?}");
}

/// A viewer on `big.json` that counts the formatting jobs started, each
/// held until the test ends, the reader not asking for formatting.
fn counting(text: &str) -> (EventLoop, Arc<AtomicUsize>, tempfile::TempDir) {
    let (dir, path) = file("big.json", text);
    let started = Arc::new(AtomicUsize::new(0));
    let count = started.clone();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.hold_formatting(move || {
        count.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_secs(1));
    });
    for (name, value) in [
        ("format.max_line", json!(1_048_576)),
        ("format.auto", json!("never")),
    ] {
        session
            .dispatch("config.set", json!({"name": name, "value": value}))
            .unwrap();
    }
    let size = Size {
        width: 60,
        height: 20,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    (view, started, dir)
}

#[test]
fn a_reload_of_a_large_file_shown_as_written_starts_no_formatting_job() {
    let text = large();
    let (mut view, started, dir) = counting(&text);
    std::fs::write(dir.path().join("big.json"), format!("{text}\n")).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    read_whole(&mut view);
    view.draw().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(started.load(Ordering::SeqCst), 0);
    // The reader asking for the rows is what starts one.
    ok(&mut view, "view.format", json!({"enabled": true}));
    let waited = std::time::Instant::now();
    while started.load(Ordering::SeqCst) == 0 {
        assert!(waited.elapsed().as_secs() < 10, "no job started");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
