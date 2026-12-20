//! A reload while a search is typed (reload-while-typing, release 2),
//! where the acceptance tests do not look: what else happened while the
//! prompt was open, other documents, and searches that are not typed.
//!
//! The reference is the viewer of the acceptance tests: the one that had
//! the new text first, and then the same done in the same order.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use mouse_select_common::{key, ok};
use pathlamp_tui::EventLoop;
use reload_while_typing_common::*;
use serde_json::{Value, json};

/// What is done while the prompt is open.
#[derive(Clone, Debug)]
enum Step {
    Key(&'static str),
    Run(&'static str, Value),
}
use Step::{Key, Run};

fn numbers(on: bool) -> Step {
    Run(
        "config.set",
        json!({ "name": "view.line_numbers", "value": on }),
    )
}

fn width(width: u16) -> Step {
    Run("view.resize", json!({ "width": width, "height": HEIGHT }))
}

fn take(view: &mut EventLoop, steps: &[Step]) {
    for step in steps {
        match step {
            Key(chord) => key(view, chord),
            Run(method, params) => drop(ok(view, method, params.clone())),
        }
    }
}

/// `steps` with the prompt open, then the reload: what the reader sees
/// before it and after it.
fn over_reload(steps: &[Step], new: &str) -> (Seen, Seen) {
    let (mut view, _dir) = viewer(true);
    key(&mut view, "/");
    take(&mut view, steps);
    let before = seen_now(&mut view);
    reload(&mut view, new);
    (before, seen_now(&mut view))
}

/// What is seen when the viewer had `new` before the same `steps`.
fn had_first(steps: &[Step], new: &str) -> Seen {
    let (mut view, _dir) = viewer(true);
    reload(&mut view, new);
    key(&mut view, "/");
    take(&mut view, steps);
    seen_now(&mut view)
}

/// A new layout is no motion: the reload after it is one while typing.
#[test]
fn a_new_layout_while_typing_changes_nothing_for_the_reload_after_it() {
    for layout in [numbers(true), width(24)] {
        for pattern in [["z", "e", "b"], ["5", "backspace", "5"]] {
            let typed = pattern.map(Key);
            let steps = [&typed[..], &[layout.clone()]].concat();
            for how in [Reload::Same, Reload::Nearer] {
                let new = how.text(ZEBRA);
                let (before, after) = over_reload(&steps, &new);
                assert_eq!(after, had_first(&steps, &new), "{steps:?} {how:?}");
                if matches!(how, Reload::Same) {
                    assert_eq!(after, before, "{steps:?}");
                }
            }
        }
    }
}

/// The same without a reload: the change marks of a reload are such a new
/// layout, a moment after it.
#[test]
fn a_new_layout_while_typing_keeps_the_cursor_on_its_text() {
    for layout in [numbers(true), width(24)] {
        for pattern in [["z", "e", "b"], ["5", "backspace", "5"]] {
            let typed = pattern.map(Key);
            let (mut view, _dir) = viewer(true);
            key(&mut view, "/");
            take(&mut view, &typed);
            let before = seen_now(&mut view);
            take(&mut view, std::slice::from_ref(&layout));
            let after = seen_now(&mut view);
            let offset = |seen: &Seen| seen.at["offset"].clone();
            assert_eq!(offset(&after), offset(&before), "{typed:?} {layout:?}");
        }
    }
}
