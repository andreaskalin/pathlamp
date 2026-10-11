//! The cursor mode under any sequence of its keys, over random
//! documents: what `sel.get` returns is the source between the anchor's
//! character and the cursor's, both included (whole lines once `V` was
//! typed), it is `doc.text` of that range, and `clip.copy` is called
//! only by the copy keys, with that text. The column cursor is on
//! exactly while the mode lasts.
//!
//! Outside the mode the only key typed is `v`, which enters it: the
//! other keys are the document's there.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use column_motions_common::*;
use mouse_select_common::*;
use proptest::prelude::*;
use serde_json::json;
use unicode_segmentation::UnicodeSegmentation;

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "alpha",
        "beta",
        "é",
        "日本",
        "e\u{301}x",
        "ab",
        "x",
        "gamma",
        "z9",
        "**b**",
        "a.b",
        "=>",
    ])
}

fn words() -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 1..5).prop_map(|w| w.join(" "))
}

fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => words(),
        1 => words().prop_map(|w| format!("# {w}")),
        2 => prop::collection::vec(words(), 1..3)
            .prop_map(|items| items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n")),
        2 => prop::collection::vec((word(), word()), 1..3).prop_map(|rows| {
            let mut table = String::from("| head a | head b |\n|---|---|");
            for (a, b) in rows {
                table.push_str(&format!("\n| {a} | {b} |"));
            }
            table
        }),
        2 => prop::collection::vec(words(), 1..3)
            .prop_map(|lines| format!("```text\n{}\n```", lines.join("\n"))),
        1 => Just("---".to_string()),
    ]
}

fn document() -> impl Strategy<Value = String> {
    prop::collection::vec(block(), 1..5).prop_map(|blocks| blocks.join("\n\n") + "\n")
}

/// A key of the mode, as it is typed; `f` and its kin with a character.
fn typed() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "h", "l", "l", "w", "w", "b", "e", "e", "0", "$", "j", "j", "k", "f a", "F e", "t x",
        "T b", "f 9", "3 l", "2 w", "v", "v", "space", "V", "y", "enter", "esc", "q",
    ])
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Char,
    Line,
}

/// The bytes of the character that starts at `offset`.
fn character(text: &str, offset: usize) -> usize {
    text[offset..].graphemes(true).next().map_or(0, str::len)
}

/// The start of the line `offset` is on, and the end of it with its
/// terminator.
fn line_of(text: &str, offset: usize) -> (usize, usize) {
    let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at + 1);
    (start, end)
}

/// Where the column cursor is, while it is on.
fn column(view: &mut EventLoop) -> Option<usize> {
    report(view)
        .get("offset")
        .map(|offset| usize::try_from(offset.as_u64().unwrap()).unwrap())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_keys_of_the_mode_select_between_the_anchor_and_the_cursor_and_copy_only_on_the_copy_key(
        doc in document(),
        line in 1usize..12,
        typed in prop::collection::vec(typed(), 1..40),
    ) {
        let mut view = selecting(&doc, "doc.md", 60, 30);
        ok(&mut view, "view.cursor", json!({ "line": line }));
        ok(&mut view, "view.column", json!({ "enabled": false }));
        let mut anchor: Option<(usize, By)> = None;
        let mut copies: Vec<String> = Vec::new();
        for notation in typed {
            let before = column(&mut view);
            let notation = if before.is_some() { notation } else { "v" };
            let selection = selected(&mut view);
            for one in notation.split(' ') {
                key(&mut view, one);
            }
            let stays = match (before, notation) {
                (Some(at), "v" | "space") => {
                    anchor = Some((anchor.map_or(at, |a| a.0), By::Char));
                    true
                }
                (Some(at), "V") => {
                    anchor = Some((anchor.map_or(at, |a| a.0), By::Line));
                    true
                }
                (Some(_), "y" | "enter") => match selection {
                    Some(text) => {
                        copies.push(text);
                        anchor = None;
                        false
                    }
                    None => true,
                },
                (Some(_), "esc" | "q") => {
                    anchor = None;
                    false
                }
                _ => true,
            };
            let cursor = column(&mut view);
            prop_assert_eq!(copied(), copies.clone(), "after {}", notation);
            match anchor {
                None => prop_assert_eq!(selected(&mut view), None, "after {}", notation),
                Some((anchor, by)) => {
                    let cursor = cursor.expect("an anchored selection is in the mode");
                    let (low, high) = (anchor.min(cursor), anchor.max(cursor));
                    let wanted = match by {
                        By::Char => (low, high + character(&doc, high)),
                        By::Line => (line_of(&doc, low).0, line_of(&doc, high).1),
                    };
                    prop_assert_eq!(sel_range(&mut view), Some(wanted), "after {}", notation);
                    let text = selected(&mut view).unwrap();
                    prop_assert_eq!(&text, &doc[wanted.0..wanted.1], "after {}", notation);
                    prop_assert_eq!(text, doc_text(&mut view, wanted.0, wanted.1));
                }
            }
            prop_assert_eq!(cursor.is_some(), stays, "the mode after {}", notation);
        }
    }
}
