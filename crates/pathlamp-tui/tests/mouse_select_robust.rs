//! Whatever the mouse and the keyboard do, in any order, the loop
//! neither panics nor fails, the screen renders, the cursor stays in the
//! document, and nothing that reaches `clip.copy` is anything but a
//! piece of the sanitised text of the document that is current when it
//! is copied (a click can follow a link). Drags with no press before
//! them, motions of any button, releases with no press, coordinates up
//! to `u16::MAX` and resizes are all in the mix.
//!
//! These pass while drags are ignored and hold the loop to the same once
//! they select.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_tui::{Event, Size};
use proptest::prelude::*;
use serde_json::json;

const DOC: &str = "\
# Title

Some words before the [link text that wraps across rows](other.md) and then more.

x\u{1b}[31mred\u{7}bell\u{85}c1\u{202e}rtl line

| a | b |
|---|---|
| [cell](other.md) | x |
| 日本語 | e\u{301}tc |

```rust
fn main() {
    let x = 1;
}
```

a plain paragraph here

short

end
";

#[derive(Debug, Clone)]
enum Op {
    Click(MouseButton, u16, u16),
    Drag(MouseButton, (u16, u16), (u16, u16)),
    Motion(MouseButton, (u16, u16), (u16, u16)),
    Wheel(bool, u16, u16),
    Key(&'static str),
    Resize(u16, u16),
}

fn coordinate() -> impl Strategy<Value = u16> {
    prop_oneof![
        8 => 0u16..=45,
        1 => Just(u16::MAX),
        1 => 46u16..=u16::MAX,
    ]
}

fn button() -> impl Strategy<Value = MouseButton> {
    prop_oneof![
        6 => Just(MouseButton::Left),
        1 => Just(MouseButton::Middle),
        1 => Just(MouseButton::Right),
    ]
}

fn cell() -> impl Strategy<Value = (u16, u16)> {
    (coordinate(), coordinate())
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (button(), coordinate(), coordinate()).prop_map(|(b, c, r)| Op::Click(b, c, r)),
        4 => (button(), cell(), cell()).prop_map(|(b, from, to)| Op::Drag(b, from, to)),
        4 => (button(), cell(), cell()).prop_map(|(b, from, to)| Op::Motion(b, from, to)),
        2 => (any::<bool>(), coordinate(), coordinate()).prop_map(|(d, c, r)| Op::Wheel(d, c, r)),
        2 => prop::sample::select(vec![
            "j", "k", "G", "h", "l", "esc", "enter", "tab", "f", "/", "g", "ctrl-l", "n", "v",
            "R",
        ])
        .prop_map(Op::Key),
        1 => (10u16..=80, 6u16..=30).prop_map(|(w, h)| Op::Resize(w, h)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_sequence_of_drags_clicks_keys_and_resizes_is_survived_and_copies_only_document_text(
        ops in prop::collection::vec(op(), 0..40),
    ) {
        let (mut view, _tmp) = selecting(DOC, "doc.md", 40, 20);
        let text = |view: &mut pathlamp_tui::EventLoop| {
            ok(view, "doc.text", json!({}))["text"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let mut seen = 0;
        for op in ops {
            // A drag copies from the document it is made in: the one
            // that is current before the gesture.
            let before = text(&mut view);
            match op {
                Op::Click(button, col, row) => click_with(&mut view, button, col, row),
                Op::Drag(button, from, to) => mouse(&mut view, Mouse::Drag { button, from, to }),
                Op::Motion(button, from, to) => mouse(&mut view, Mouse::Motion { button, from, to }),
                Op::Wheel(down, col, row) => wheel(&mut view, down, col, row),
                Op::Key(notation) => key(&mut view, notation),
                Op::Resize(width, height) => {
                    view.sender().send(Event::Resize(Size { width, height })).unwrap();
                    view.turn().unwrap();
                }
            }
            prop_assert!(!screen(&mut view).is_empty());
            let info = ok(&mut view, "doc.info", json!({}));
            prop_assert!(info.get("parse_failed").is_none(), "{info}");
            let sanitised = text(&mut view);
            let lines = sanitised.lines().count() as u64;
            let line = cursor(&mut view);
            prop_assert!((1..=lines.max(1)).contains(&line), "cursor {line} of {lines}");
            let all = copied();
            for text in &all[seen..] {
                prop_assert!(
                    before.contains(text.as_str()),
                    "{text:?} is not a piece of the document"
                );
            }
            seen = all.len();
            if let Some(text) = selected(&mut view) {
                prop_assert!(sanitised.contains(&text), "{text:?}");
            }
        }
    }
}
