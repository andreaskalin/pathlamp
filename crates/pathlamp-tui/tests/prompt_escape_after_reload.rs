//! Escape from the command prompt or a finder after a reload that put rows
//! in before the cursor in its own line: the screen goes with the character,
//! as it does without a prompt (typed-place-after-resize, release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_escape_common;
mod reload_while_typing_common;

use mouse_select_common::*;
use prompt_escape_common::*;
use reload_while_typing_common::{reload, type_keys};
use serde_json::json;

#[test]
fn the_screen_goes_with_the_character_after_escape_from_a_prompt() {
    let (old, new) = (long_line(), longer_line());
    let reader = Reader {
        name: "a.txt",
        text: &old,
        at: IN_LONG_LINE,
    };
    let (before, plain) = reader.reloaded(&[&new]);
    assert_eq!(before.top + 2, plain.top, "the fixture: the screen went");
    let found: Vec<_> = WAYS
        .iter()
        .map(|&way| (way, reader.escaped(way, &new)))
        .collect();
    for (way, place) in &found {
        assert_eq!(*place, plain, "{way}, of {found:?}");
    }
}

/// The prompt has the place the search began at.
#[test]
fn the_same_for_a_prompt_opened_over_a_search() {
    let (old, new) = (long_line(), longer_line());
    let reader = Reader {
        name: "a.txt",
        text: &old,
        at: IN_LONG_LINE,
    };
    let (_, plain) = reader.reloaded(&[&new]);
    for way in WAYS {
        let (mut view, _tmp) = reader.viewer();
        key(&mut view, "/");
        type_keys(&mut view, "word1");
        ok(&mut view, "prompt.open", json!({ "kind": way }));
        reload(&mut view, &new);
        key(&mut view, "esc");
        assert_eq!(shown(&mut view), plain, "{way}");
    }
}

/// One reload while the search is typed, and another in the prompt over it.
#[test]
fn the_same_when_the_search_was_reloaded_too() {
    let (old, new) = (long_line(), longer_line());
    let newer = new.replacen("word100 ", &"yet more text ".repeat(9), 1);
    let reader = Reader {
        name: "a.txt",
        text: &old,
        at: IN_LONG_LINE,
    };
    let (_, plain) = reader.reloaded(&[&new, &newer]);
    for way in WAYS {
        let (mut view, _tmp) = reader.viewer();
        key(&mut view, "/");
        type_keys(&mut view, "word1");
        reload(&mut view, &new);
        ok(&mut view, "prompt.open", json!({ "kind": way }));
        reload(&mut view, &newer);
        key(&mut view, "esc");
        assert_eq!(shown(&mut view), plain, "{way}");
    }
}
