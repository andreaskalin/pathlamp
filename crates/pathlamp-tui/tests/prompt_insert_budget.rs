//! `prompt.edit action=insert` within its budget (release 2,
//! paste-into-prompt): a paste of 64 KiB is one insert, which runs on
//! the main loop and so must not take seconds. 64 KiB of two-byte
//! characters is inserted into the empty command prompt and timed; the
//! bound is loose enough for a debug build on a loaded machine, and
//! an insert that costs a pass over the line per character (32 768
//! passes) is well over it.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The bound on one insert of 64 KiB.
const BUDGET: Duration = Duration::from_millis(1500);

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing() -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-prompt-insert-budget-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("start.md");
    std::fs::write(&path, "one paragraph\n").unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, tmp)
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

#[test]
fn inserting_64_kib_into_a_prompt_stays_within_the_budget() {
    let text = "é".repeat(32_768);
    // A busy machine can make any one insert slow: the fastest of some
    // counts.
    let run = || {
        let (mut view, _tmp) = viewing();
        ok(&mut view, "keys.feed", json!({"keys": ":"}));
        let started = Instant::now();
        let result = ok(
            &mut view,
            "prompt.edit",
            json!({"action": "insert", "text": text}),
        );
        let elapsed = started.elapsed();
        println!("prompt.edit insert: {} ms for 64 KiB", elapsed.as_millis());
        assert!(result["text"] == text.as_str(), "the whole text went in");
        assert_eq!(result["cursor"], 32_768);
        [elapsed]
    };
    in_turns(1, run, |&[elapsed]| elapsed < BUDGET)
        .unwrap_or_else(|[elapsed]| panic!("{elapsed:?} for 64 KiB"));
}

#[test]
fn an_insert_goes_in_at_the_cursor() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "keys.feed", json!({"keys": ":"}));
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "aé\u{7}z"}),
    );
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "move_char", "direction": "back"}),
    );
    let result = ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "xy"}),
    );
    assert_eq!(result["text"], "aéxyz");
    assert_eq!(result["cursor"], 4);
}
