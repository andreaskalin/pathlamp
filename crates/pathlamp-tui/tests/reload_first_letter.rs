//! A column cursor on the first letter of a heading stays on it over a
//! reload, and the session is at the same offset (heading-letter-over-reload,
//! release 5). So does one on the first letter of what else opens with markup
//! that is not drawn.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use reload_while_typing_common::reload;
use serde_json::{Value, json};

/// What opens with markup, and the word whose first letter the cursor is on.
const BLOCKS: [(&str, &str); 7] = [
    ("## Title here", "Title"),
    ("# Title here", "Title"),
    ("Title here\n=====", "Title"),
    ("- item one", "item"),
    ("**bold** text", "bold"),
    ("[link](x.md) text", "link"),
    ("| ab |\n|----|\n| cell |", "cell"),
];

/// Twenty paragraphs, more than a screen.
fn filler() -> String {
    (0..20).map(|n| format!("p{n}\n\n")).collect()
}

/// The offsets of the cursor and of the session's location.
fn offsets(view: &mut EventLoop) -> (Value, Value) {
    let cursor = report(view)["offset"].clone();
    let history = ok(view, "nav.history", json!({}));
    let current = usize::try_from(history["index"].as_u64().unwrap_or(0)).unwrap();
    let session = history["entries"][current]["location"]["pos"]["offset"].clone();
    (cursor, session)
}

/// Puts the cursor on the first letter of `word` in `block`, has `before`
/// done, and reloads the same text, then one with lines added above, far off
/// and right above the block.
fn stays(block: &str, word: &str, before: impl Fn(&mut EventLoop)) {
    let text = |top: &str, above: &str| {
        let filler = filler();
        format!("{top}{filler}{above}{block}\n\n{filler}end\n")
    };
    let first = text("", "");
    let (mut view, _tmp) = selecting(&first, "a.md", 40, 10);
    column_on(&mut view);
    let at = first.find(word).unwrap();
    let line = first[..at].matches('\n').count() + 1;
    let col = at - first[..at].rfind('\n').unwrap();
    assert_eq!(place(&mut view, line, col), (line, col), "{block:?}");
    before(&mut view);
    for after in [
        first.clone(),
        text("new\n\n", ""),
        text("new\n\n", "newer\n"),
    ] {
        reload(&mut view, &after);
        let wanted = json!(after.find(word).unwrap());
        assert_eq!(
            offsets(&mut view),
            (wanted.clone(), wanted),
            "(cursor, session) of {block:?} in {after:?}"
        );
    }
}

#[test]
fn guard_the_cursor_stays_on_a_first_letter_over_a_reload() {
    for (block, word) in BLOCKS {
        stays(block, word, |_| {});
    }
}

/// The wheel has scrolled away from a selection, so the place is remembered.
#[test]
fn guard_a_first_letter_the_wheel_left_is_kept_over_a_reload() {
    for (block, word) in BLOCKS {
        stays(block, word, |view| {
            ok(view, "sel.start", json!({ "mode": "char" }));
            let away = json!({ "unit": "line", "count": -15, "keep_selection": true });
            ok(view, "view.scroll", away);
        });
    }
}
