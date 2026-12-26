//! Shared by the tests of what a selection made with the keyboard is
//! while a prompt is open and after it (release 5,
//! prompt-keeps-the-selection).
#![allow(dead_code)]

use std::path::Path;

use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::column_motions_common::report;
use crate::mouse_select_common::*;

/// Five lines, each a row of its own.
pub const TEXT: &str = "alpha one\nbravo two\ncharlie three\ndelta four\necho five\n";

/// The text of the selection of the first two lines, and of the first
/// three characters.
pub const LINES: &str = "alpha one\nbravo two\n";
pub const CHARS: &str = "alp";

pub const PROFILES: [&str; 3] = ["vi", "emacs", "less"];

/// The motions that tell one selection from another: they grow it, take
/// it back over its anchor and go on the other side.
pub const AFTER: [&str; 7] = ["l", "j", "h", "h", "k", "k", "h"];

/// The keys that select [`LINES`] in `profile`: less enters the mode with
/// `esc v`, the others have `V` in the document.
pub fn line_keys(profile: &str) -> &'static str {
    match profile {
        "less" => "esc v V j",
        _ => "V j",
    }
}

/// The keys that select [`CHARS`]: the mode, the anchor and two to the
/// right.
pub fn char_keys(profile: &str) -> &'static str {
    match profile {
        "less" => "esc v v l l",
        _ => "v v l l",
    }
}

/// Each way of selecting with the keys that the tests go through, and the
/// column cursor with no selection.
pub fn ways(profile: &str) -> Vec<String> {
    let enter = if profile == "less" { "esc v" } else { "v" };
    [
        line_keys(profile).to_owned(),
        char_keys(profile).to_owned(),
        // Backward: the free end is before the anchor.
        format!("{enter} j j l l l v k h"),
        format!("{enter} j j V k"),
        // No selection.
        format!("{enter} j l l"),
    ]
    .into()
}

pub fn viewer(profile: &str) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(TEXT, "doc.txt", 100, 20);
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    (view, dir)
}

/// Types `keys`, a key at a time as a terminal sends them.
pub fn keys(view: &mut EventLoop, keys: &str) {
    for notation in keys.split(' ') {
        key(view, notation);
    }
}

/// Types the characters of `text`.
pub fn chars(view: &mut EventLoop, text: &str) {
    for c in text.chars() {
        match c {
            ' ' => key(view, "space"),
            c => key(view, &c.to_string()),
        }
    }
}

/// `:`, the line `command` and Enter.
pub fn typed(view: &mut EventLoop, command: &str) {
    key(view, ":");
    chars(view, command);
    key(view, "enter");
}

/// Where the cursor is (with `col` while the column cursor is on) and
/// what is selected.
pub fn snapshot(view: &mut EventLoop) -> Value {
    json!({ "cursor": report(view), "selected": sel_range(view) })
}

/// The snapshot now and after each of [`AFTER`].
pub fn then(view: &mut EventLoop) -> Vec<Value> {
    let mut seen = vec![snapshot(view)];
    for step in AFTER {
        key(view, step);
        seen.push(snapshot(view));
    }
    seen
}

/// In `profile`, after `before`: what `interrupt` does leaves everything
/// as `alone` does, which is what happens without the prompt, and the
/// motions go on as they would have. Tells what differs.
pub fn difference(
    profile: &str,
    before: &str,
    alone: impl Fn(&mut EventLoop, &Path),
    interrupt: impl Fn(&mut EventLoop, &Path),
) -> Option<String> {
    let (mut control, dir) = viewer(profile);
    keys(&mut control, before);
    alone(&mut control, dir.path());
    let wanted = then(&mut control);
    let (mut view, dir) = viewer(profile);
    keys(&mut view, before);
    interrupt(&mut view, dir.path());
    let got = then(&mut view);
    let step = (0..got.len()).find(|&i| got[i] != wanted[i])?;
    Some(format!(
        "{profile}, `{before}`, at step {step} after: {} for {}",
        got[step], wanted[step]
    ))
}

/// [`difference`] in every profile and for every one of [`ways`].
pub fn assert_every_way(
    alone: impl Fn(&mut EventLoop, &Path),
    interrupt: impl Fn(&mut EventLoop, &Path),
) {
    let mut different = Vec::new();
    for profile in PROFILES {
        for before in ways(profile) {
            different.extend(difference(profile, &before, &alone, &interrupt));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

pub fn nothing(_: &mut EventLoop, _: &Path) {}

/// Whether the column cursor is on.
pub fn column_is_on(view: &mut EventLoop) -> bool {
    report(view).get("col").is_some()
}

pub fn resize(view: &mut EventLoop, width: u16, height: u16) {
    view.sender()
        .send(Event::Resize(Size { width, height }))
        .unwrap();
    view.turn().unwrap();
}
