//! `esc` clears the search highlight in the vi and emacs profiles, by
//! key, on the virtual client.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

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

fn text() -> String {
    (1..=30).map(|n| format!("paragraph {n}\n\n")).collect()
}

fn viewing(profile: &str) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-clearkeys-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("start.md");
    std::fs::write(&path, text()).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    ok(&mut event_loop, "keys.profile", json!({"name": profile}));
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn key(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn search(view: &mut EventLoop, pattern: &str) {
    key(view, "/");
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": pattern}),
    );
    key(view, "enter");
}

fn match_count(view: &mut EventLoop) -> usize {
    ok(view, "search.matches", json!({}))["matches"]
        .as_array()
        .unwrap()
        .len()
}

/// Whether any cell of the document rows is drawn reversed.
fn highlighted(view: &mut EventLoop) -> bool {
    (1..=5u16).any(|y| (0..40u16).any(|x| view.front_end().style_at(x, y).unwrap().reverse))
}

const PROFILES: [&str; 2] = ["vi", "emacs"];

#[test]
fn esc_after_an_accepted_search_leaves_no_match_and_no_highlight() {
    for profile in PROFILES {
        let mut view = viewing(profile);
        search(&mut view, "para");
        assert!(match_count(&mut view) > 0, "{profile}");
        assert!(highlighted(&mut view), "{profile}");
        key(&mut view, "esc");
        assert_eq!(match_count(&mut view), 0, "{profile}");
        assert!(!highlighted(&mut view), "{profile}");
    }
}

#[test]
fn with_a_count_typed_the_first_esc_cancels_it_and_the_second_clears() {
    for profile in PROFILES {
        let mut view = viewing(profile);
        search(&mut view, "para");
        key(&mut view, "3");
        key(&mut view, "esc");
        assert!(match_count(&mut view) > 0, "{profile}");
        assert!(highlighted(&mut view), "{profile}");
        key(&mut view, "esc");
        assert_eq!(match_count(&mut view), 0, "{profile}");
        assert!(!highlighted(&mut view), "{profile}");
    }
}

#[test]
fn the_help_lists_esc_as_search_clear() {
    for profile in PROFILES {
        let mut view = viewing(profile);
        let listed = ok(&mut view, "keys.effective", json!({"context": "document"}));
        let esc = listed["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["keys"] == "esc")
            .unwrap_or_else(|| panic!("{profile}: esc is unbound"));
        assert_eq!(esc["command"], "search.clear", "{profile}");
    }
}
#[test]
fn esc_with_no_search_active_does_nothing_and_reports_no_error() {
    for profile in PROFILES {
        let mut view = viewing(profile);
        let before = ok(&mut view, "view.render", json!({}));
        let fed = dispatch(&mut view, "keys.feed", json!({"keys": "esc"}));
        assert!(fed.is_ok(), "{profile}: {fed:?}");
        assert_eq!(match_count(&mut view), 0, "{profile}");
        assert_eq!(ok(&mut view, "view.render", json!({})), before, "{profile}");
    }
}

#[test]
fn alt_chords_still_resolve_in_the_emacs_profile() {
    let mut view = viewing("emacs");
    let top = |view: &mut EventLoop| ok(view, "view.info", json!({}))["top"].as_u64().unwrap();
    key(&mut view, "alt->");
    assert!(top(&mut view) > 0);
    key(&mut view, "alt-<");
    assert_eq!(top(&mut view), 0);
}
