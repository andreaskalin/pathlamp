//! The cursor mode under any sequence of its keys, over random
//! documents: what `sel.get` returns is the source between the anchor's
//! character and the cursor's, both included (whole lines once `V` was
//! typed), it is `doc.text` of that range, and `clip.copy` is called
//! only by the copy keys, with that text. The column cursor is on
//! exactly while the mode lasts.
//!
//! By lines each end gives what its row shows (P53): a source line with
//! its line end, an empty one included, and nothing on a spacer, a
//! blank row the layout put above a block, which stands for no source
//! line of its own. So `V` on a spacer alone selects nothing, `sel.get`
//! is 1002 and the mode stays, and a motion extends from that row.
//!
//! Outside the mode the only key typed is `v`, which enters it: the
//! other keys are the document's there.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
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

/// An end of a selection: the offset the cursor reports, and whether
/// its row is a spacer.
type End = (usize, bool);

/// Where the column cursor is, while it is on. Its row is a spacer when
/// it is drawn blank above a row that is not, and the source line it
/// reports is not empty: the row stands for a line that is drawn below
/// it. (A document that is front matter alone draws no row at all, and
/// the cursor is on no spacer there.)
fn column(view: &mut EventLoop, doc: &str) -> Option<End> {
    let at = report(view);
    at.get("offset")?;
    let row = num(&at, "index") - usize::try_from(top(view)).unwrap() + 1;
    let shown = screen(view);
    let rows = &shown[..shown.len() - 1];
    let blank = rows[row].is_empty() && rows[row + 1..].iter().any(|below| !below.is_empty());
    let line = doc.lines().nth(num(&at, "line") - 1).unwrap_or("");
    Some((num(&at, "offset"), blank && !line.is_empty()))
}

/// What the row of an end contributes to a selection by lines: its
/// source line with the terminator, and nothing on a spacer.
fn contribution(text: &str, (offset, spacer): End) -> (usize, usize) {
    if spacer {
        (offset, offset)
    } else {
        line_of(text, offset)
    }
}

/// Types `typed` in the mode from source line `line` of `doc` and
/// checks the selection, the copies and the mode after every key.
fn check(doc: &str, line: usize, typed: &[&str]) -> Result<(), TestCaseError> {
    let (mut view, _tmp) = selecting(doc, "doc.md", 60, 30);
    ok(&mut view, "view.cursor", json!({ "line": line }));
    ok(&mut view, "view.column", json!({ "enabled": false }));
    let mut anchor: Option<(End, By)> = None;
    let mut copies: Vec<String> = Vec::new();
    for &notation in typed {
        let before = column(&mut view, doc);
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
        let cursor = column(&mut view, doc);
        prop_assert_eq!(copied(), copies.clone(), "after {}", notation);
        match anchor {
            None => prop_assert_eq!(selected(&mut view), None, "after {}", notation),
            Some((anchor, by)) => {
                let cursor = cursor.expect("an anchored selection is in the mode");
                let (low, high) = (anchor.0.min(cursor.0), anchor.0.max(cursor.0));
                let wanted = match by {
                    By::Char => (low, high + character(doc, high)),
                    By::Line => {
                        let (a, c) = (contribution(doc, anchor), contribution(doc, cursor));
                        (a.0.min(c.0), a.1.max(c.1))
                    }
                };
                if by == By::Line && wanted.0 == wanted.1 {
                    // Spacers alone: nothing is selected, and the
                    // mode stays (`stays` below).
                    prop_assert!(anchor.1 && cursor.1, "only spacers select nothing");
                    let none = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
                    prop_assert_eq!(&none["code"], &json!(1002), "after {}", notation);
                } else {
                    prop_assert_eq!(sel_range(&mut view), Some(wanted), "after {}", notation);
                    let text = selected(&mut view).unwrap();
                    prop_assert_eq!(
                        text.as_str(),
                        &doc[wanted.0..wanted.1],
                        "after {}",
                        notation
                    );
                    prop_assert_eq!(text, doc_text(&mut view, wanted.0, wanted.1));
                }
            }
        }
        prop_assert_eq!(cursor.is_some(), stays, "the mode after {}", notation);
    }
    Ok(())
}

/// The two inputs CI found when blank rows became rows (P53): `V` on the
/// blank above a heading, and on the blank between two items of a loose
/// list. Each stands for the line below it and selects nothing.
#[test]
fn rows_from_a_spacer_alone_select_nothing() {
    check("- alpha\n\n# alpha\n", 1, &["h", "2 w", "k", "V", "y", "j"]).unwrap();
    check(
        "- alpha\n- alpha\n\n- alpha\n",
        2,
        &["h", "k", "V", "y", "j"],
    )
    .unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_keys_of_the_mode_select_between_the_anchor_and_the_cursor_and_copy_only_on_the_copy_key(
        doc in document(),
        line in 1usize..12,
        typed in prop::collection::vec(typed(), 1..40),
    ) {
        check(&doc, line, &typed)?;
    }
}
