//! Diagrams that do not all fit in the memory there is for them come to rest
//! (release 5, diagrams-take-little-memory). What is on the screen depends on
//! which are drawn, since a drawing has other rows than its source: so one that
//! is dropped for another could come onto the screen by that, be drawn again,
//! and push the other off it, and so on with nobody at the keys.
//!
//! Random documents and keys, from fixed seeds, with the limit set low by
//! `Session::limit_diagrams`. Drawings are counted, and no time is measured.

mod draw_common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use draw_common::*;
use pathlamp_core::Session;
use pathlamp_core::jobs::State;
use pathlamp_draw::Run;
use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::json;

struct Rng(u64);

impl Rng {
    fn of(seed: u64) -> Rng {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        // The first ones of small seeds are alike.
        for _ in 0..5 {
            rng.below(2);
        }
        rng
    }

    fn below(&mut self, end: u16) -> u16 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % u64::from(end)) as u16
    }
}

fn small(n: u16) -> String {
    format!("flowchart TD\n    a[Alpha{n}] --> b[Beta]\n")
}

/// Far more rows as its source than drawn.
fn commented(n: u16) -> String {
    small(n) + &format!("%% note {n}\n").repeat(40)
}

/// Some ten times as large as a small one.
fn big(n: u16) -> String {
    let chain: String = (0..20)
        .map(|i| format!("    n{i}[Step {i} of {n}] --> n{}\n", i + 1))
        .collect();
    format!("flowchart TD\n{chain}")
}

/// A viewer that keeps `all` bytes of drawings, and how many were begun.
fn limited(text: &str, size: Size, all: usize) -> (Viewer, Arc<AtomicUsize>) {
    let begun = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&begun);
    let prepare = move |_: &std::path::Path, session: &mut Session| {
        session.limit_diagrams(1_000_000, all);
        session.hold_drawing(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
    };
    let setup = Setup {
        size,
        prepare: Some(Box::new(prepare)),
        ..Setup::default()
    };
    (viewer(text, setup), begun)
}

/// Turns the loop with nothing sent to it that moves the reader until no job
/// runs and some turns have started none, or `is_enough`.
fn left_alone(view: &mut EventLoop, is_enough: impl Fn() -> bool) {
    let mut quiet = 0;
    while quiet < 4 && !is_enough() {
        let jobs = view.session_mut().jobs_as_known().into_iter();
        let mut states = jobs.map(|(.., state)| state);
        if states.any(|state| state == State::Running) {
            quiet = 0;
        } else {
            quiet += 1;
            let nothing = Event::Focus {
                gained: true,
                at: None,
            };
            view.sender().send(nothing).unwrap();
        }
        view.turn().unwrap();
    }
}

/// A random document, limit and size, and `keys` random keys and resizes: after
/// each the drawings come to rest.
fn walk(seed: u64, keys: usize) {
    let mut rng = Rng::of(seed);
    let count = 2 + rng.below(6);
    let mut text = String::new();
    for n in 0..count {
        text += &fenced(&match rng.below(4) {
            0 | 1 => small(n),
            2 => commented(n),
            _ => big(n),
        });
        text += "\n";
        for line in 0..rng.below(3) {
            text += &format!("words {n} {line}\n\n");
        }
    }
    let all = 1_000 + usize::from(rng.below(12_000));
    let mut size = Size {
        width: 40 + rng.below(60),
        height: 8 + rng.below(40),
    };
    let (mut v, begun) = limited(&text, size, all);
    let mut done = vec!["open"];
    // Each once or twice at the width, and one that is too narrow twice.
    let most = 3 * usize::from(count);
    for at in 0..=keys {
        if at > 0 && rng.below(8) == 0 {
            size.width = 40 + rng.below(60);
            done.push("resize");
            v.view.sender().send(Event::Resize(size)).unwrap();
            v.view.turn().unwrap();
        } else if at > 0 {
            let all = ["j", "k", "pgdn", "pgup", "G", "g", "space", "down", "up"];
            let notation = all[usize::from(rng.below(9))];
            done.push(notation);
            key(&mut v.view, notation);
        }
        let before = begun.load(Ordering::SeqCst);
        let made = || begun.load(Ordering::SeqCst) - before;
        left_alone(&mut v.view, || made() > most);
        let made = made();
        assert!(
            made <= most,
            "seed {seed}: {made} drawings of {count} after {done:?}"
        );
    }
}

/// The seed that was found first: a small diagram with a long source, which
/// pushes the two before it off the screen when it is not drawn.
#[test]
fn a_diagram_that_shifts_the_others_off_the_screen_is_not_drawn_without_end() {
    walk(250, 14);
}

#[test]
fn whatever_the_keys_are_the_drawings_come_to_rest() {
    for seed in 1..=60 {
        walk(seed, 14);
    }
}

/// A viewer with 14 small diagrams, and room for those of a screen only.
fn with_room_for_a_screen() -> (Viewer, Arc<AtomicUsize>) {
    let text: String = (0..14).map(|n| fenced(&small(n)) + "\n").collect();
    let glyphs = pathlamp_draw::Glyphs::Unicode;
    let drawing = pathlamp_draw::mermaid_text(&small(10), 76, glyphs).unwrap();
    let runs = drawing.rows.iter().flatten();
    let unit: usize = runs.map(|run| size_of::<Run>() + run.text.len()).sum();
    let size = Size {
        width: 80,
        height: 16,
    };
    let (mut v, begun) = limited(&text, size, unit * 11 / 2);
    left_alone(&mut v.view, || false);
    (v, begun)
}

/// The screen has diagrams, and each of them is drawn.
fn assert_drawn(v: &mut Viewer, after: &str) {
    let shown = body(&mut v.view).join("\n");
    assert!(shown.contains('│'), "{after}:\n{shown}");
    assert!(!shown.contains("flowchart"), "{after}:\n{shown}");
}

/// Wherever the reader goes, and comes back to, those on the screen are drawn.
#[test]
fn what_is_on_the_screen_that_the_reader_has_moved_to_is_drawn() {
    let (mut v, begun) = with_room_for_a_screen();
    for keys in [
        "", "G", "g g", "pgdn", "pgdn", "pgdn", "G", "pgup", "pgup", "g g",
    ] {
        for notation in keys.split_whitespace() {
            key(&mut v.view, notation);
        }
        left_alone(&mut v.view, || false);
        assert_drawn(&mut v, keys);
    }
    assert!(begun.load(Ordering::SeqCst) > 14, "the premise: some again");
}

/// The reader has moved also when nothing was drawn just then.
#[test]
fn a_move_while_nothing_is_drawn_counts_when_drawing_is_on_again() {
    let (mut v, _) = with_room_for_a_screen();
    let set = |v: &mut Viewer, on: bool| {
        let params = json!({ "name": "view.draw", "value": on });
        dispatch(&mut v.view, "config.set", params).unwrap();
        left_alone(&mut v.view, || false);
    };
    set(&mut v, false);
    key(&mut v.view, "G");
    left_alone(&mut v.view, || false);
    set(&mut v, true);
    assert_drawn(&mut v, "off, G, on");
}
