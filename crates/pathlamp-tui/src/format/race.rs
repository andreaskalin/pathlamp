//! A formatting job that ends without a plan while a turn is looking at
//! it is not followed by another. The test lets it end at a place of
//! its own choosing, [`between`], with no clock and no thread to wait
//! for: the job is held at a gate and cancelled there.

use std::cell::RefCell;
use std::sync::{Mutex, mpsc};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{ColorDepth, Overrides, detect};
use serde_json::{Value, json};

use crate::window_tests::read_whole;
use crate::{Client, Event, EventLoop, Size, Viewing};

type Hook = Box<dyn FnOnce(&mut Session)>;

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

/// Called by [`super::refresh`] and [`super::follow_auto`] after they
/// have asked whether the job has ended, and before they go on.
pub(super) fn between(session: &mut Session) {
    let hook = HOOK.with(|hook| hook.borrow_mut().take());
    if let Some(hook) = hook {
        hook(session);
    }
}

fn run(view: &mut EventLoop, method: &str, params: Value) -> Value {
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
            return result.unwrap_or_else(|_| panic!("{method} failed"));
        }
    }
}

fn formatting_jobs(view: &mut EventLoop) -> Vec<Value> {
    let list = run(view, "job.list", json!({}));
    let jobs = list["jobs"].as_array().unwrap().iter();
    jobs.filter(|job| job["command"] == "doc.format")
        .cloned()
        .collect()
}

/// Opens `text`, a JSON file that needs a job, with the job held, and
/// cancels it at the next [`between`]; no other job may follow.
fn a_job_that_ends_between_is_the_only_one(text: String) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    let path = dir.path().join("big.json");
    std::fs::write(&path, text).unwrap();
    let mut session = Session::with_extensions(&[crate::register]);
    session.set_cache_dir(None);
    let set = json!({"name": "format.max_line", "value": 1_048_576});
    session.dispatch("config.set", set).unwrap();
    let (gate, gated) = mpsc::channel::<()>();
    let gated = Mutex::new(gated);
    // Held until `gate` is dropped, at the end of the test.
    session.hold_formatting(move || {
        let _ = gated.lock().unwrap().recv();
    });
    let overrides = Overrides {
        color: Some(ColorDepth::Rgb),
        synchronized_output: Some(false),
        ..Overrides::default()
    };
    let caps = detect(&|_| None, &overrides).caps;
    let size = Size {
        width: 80,
        height: 20,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    // The job that formats is for the parsed document.
    read_whole(&mut view);
    let jobs = formatting_jobs(&mut view);
    assert_eq!(jobs.len(), 1, "{jobs:?}");

    let job = jobs[0]["job"].clone();
    HOOK.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move |session: &mut Session| {
            session.dispatch("job.cancel", json!({"job": job})).unwrap();
        }));
    });
    for _ in 0..5 {
        run(&mut view, "view.info", json!({}));
    }
    assert!(HOOK.with(|hook| hook.borrow().is_none()), "never asked");
    let jobs = formatting_jobs(&mut view);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(jobs[0]["state"], "cancelled", "{jobs:?}");
    drop(gate);
}

/// More than the 256 KiB up to which a plan is made on the spot.
fn items(separator: &str) -> String {
    let items: Vec<String> = (0..12_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    format!("[{}]\n", items.join(separator))
}

#[test]
fn while_the_view_waits_for_the_rows() {
    // One long line: the view waits for the job.
    a_job_that_ends_between_is_the_only_one(items(","));
}

#[test]
fn while_the_view_follows_format_auto_without_waiting() {
    // Short lines: the job was started, and the view shows the file as
    // written without waiting for it.
    a_job_that_ends_between_is_the_only_one(items(",\n"));
}
