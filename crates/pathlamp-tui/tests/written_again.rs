//! `view.format` twice, with no move between, gives back the screen a
//! markdown file was left on, from either view (markdown 6,
//! markdown-as-written): the top, the cursor and the column cursor, however
//! often it is done. The rows of the two views begin at other places in the
//! text, so a place taken from the one and then from the other would creep.

mod written_common;

use pathlamp_tui::Size;
use proptest::prelude::*;
use serde_json::json;
use written_common::*;

const SMALL: Size = Size {
    width: 60,
    height: 14,
};

/// `count` words, `per_line` to a source line; all on one with 0.
fn paragraph(count: usize, per_line: usize) -> String {
    let mut text = String::new();
    for n in 0..count {
        let ends = per_line > 0 && n % per_line == per_line - 1;
        text.push_str(&format!("w{n}{}", if ends { "\n" } else { " " }));
    }
    text + "\n\n"
}

/// The screen as it is, with where the view says it is.
fn screen(v: &mut Viewer) -> (serde_json::Value, Place) {
    (v.info()["top"].clone(), v.place())
}

#[test]
fn a_long_paragraph_does_not_creep() {
    for per_line in [0, 4, 9, 14] {
        let text = format!(
            "# T\n\n{}{}",
            paragraph(900, per_line),
            "tail\n\n".repeat(30)
        );
        for column in [false, true] {
            for from_source in [false, true] {
                let mut v = viewer_with(&[("doc.md", &text)], SMALL, &[]);
                if from_source {
                    v.write_out();
                }
                v.ok("view.scroll", json!({"unit": "line", "count": 40}));
                v.ok("view.scroll", json!({"unit": "line", "count": -5}));
                v.ok("view.column", json!({"enabled": column}));
                let before = screen(&mut v);
                for pair in 1..=6 {
                    v.press(&["=", "="]);
                    let after = screen(&mut v);
                    assert_eq!(after, before, "{per_line} {column} {from_source} {pair}");
                }
            }
        }
    }
}

/// A move between is a move from where the other view stands.
#[test]
fn after_a_move_between_the_place_is_the_one_moved_to() {
    let text = format!("# T\n\n{}", "one line\n\n".repeat(60));
    let mut v = viewer(&text);
    v.go_to(21);
    v.write_out();
    v.go_to(81);
    v.render();
    assert_eq!(v.line(), 81);
    // A scroll that leaves the cursor on its line.
    v.go_to(61);
    let before = v.place();
    v.write_out();
    v.ok("view.goto", json!({"target": "line", "value": 61}));
    let there = v.place();
    assert_ne!(there.row, before.row, "the premise");
    v.render();
    assert_eq!(v.place().row, there.row);
}

/// Another width or another text between has other rows: the cursor is on
/// its text, on the screen.
#[test]
fn after_a_resize_or_a_reload_between_the_cursor_is_on_its_line() {
    let text = format!("# T\n\n{}NEEDLE\n\nend\n", paragraph(300, 9));
    let line = text.lines().position(|line| line == "NEEDLE").unwrap() as u64 + 1;
    for resize in [true, false] {
        let mut v = viewer_with(&[("doc.md", &text)], SMALL, &[]);
        v.go_to(line);
        v.write_out();
        if resize {
            v.ok("view.resize", json!({"width": 31, "height": 9}));
        } else {
            v.write_file("doc.md", &format!("new\n\nnew\n\n{text}"));
            v.ok("doc.reload", json!({}));
        }
        v.render();
        assert_eq!(v.cursor_row(), "NEEDLE", "resize {resize}");
    }
}

fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        (1usize..200, 0usize..15).prop_map(|(count, per_line)| paragraph(count, per_line)),
        (1usize..5).prop_map(|n| format!("{}\n", "- item with [a link](a.md)\n".repeat(n))),
        (1usize..4).prop_map(|n| format!(
            "| a | b |\n|---|---|\n{}\n",
            format!("| c | {} |\n", "cell words ".repeat(5 * n)).repeat(n)
        )),
        (1usize..5).prop_map(|n| format!("```\n{}```\n\n", "code line that goes on \n".repeat(n))),
        (1usize..5).prop_map(|n| format!("{}\n", "[ref]: a.md\n".repeat(n))),
        (1usize..5).prop_map(|n| format!("{}\n", "> quoted *words* here\n> \n".repeat(n))),
        Just("```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n\n".to_owned()),
        Just("<!-- a\ncomment -->\n\n***\n\n".to_owned()),
        Just("## Heading\n\n".to_owned()),
        Just("\u{6f22}\u{5b57} e\u{301} ".repeat(30) + "\n\n"),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    #[test]
    fn two_switches_give_back_the_screen(
        blocks in prop::collection::vec(block(), 1..10),
        (width, height) in (20u16..90, 6u16..24),
        percent in 0u8..=100,
        scroll in -15i64..15,
        (sideways, heading) in (prop_oneof![3 => Just(0u32), 1 => 1u32..30], any::<bool>()),
        (from_source, column, numbers) in (any::<bool>(), any::<bool>(), any::<bool>()),
        (pairs, settles) in (1usize..4, any::<bool>()),
    ) {
        let options = [("view.line_numbers", json!(numbers))];
        let size = Size { width, height };
        let mut v = viewer_with(&[("doc.md", &blocks.concat())], size, &options);
        // The drawings have come.
        v.settle();
        if from_source {
            v.write_out();
        }
        v.ok("view.goto", json!({"target": "percent", "value": percent}));
        v.ok("view.scroll", json!({"unit": "line", "count": scroll}));
        if heading {
            // It may put the top past the last full screen.
            v.ok("view.goto", json!({"target": "heading", "direction": "next"}));
        }
        v.ok("view.hscroll", json!({"offset": sideways}));
        v.ok("view.column", json!({"enabled": column}));
        let before = screen(&mut v);
        for pair in 1..=pairs {
            v.ok("view.format", json!({}));
            if settles {
                v.settle();
            }
            v.ok("view.format", json!({}));
            prop_assert_eq!(&screen(&mut v), &before, "pair {}", pair);
        }
    }
}
