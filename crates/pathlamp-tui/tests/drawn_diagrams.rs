//! The viewer draws the diagram of a `mermaid` block in its frame
//! (markdown 6, mermaid-diagrams): the source first, the drawing when its
//! job is done, and the source for what cannot be drawn. On the virtual
//! client, 80 columns by 60 rows.

mod draw_common;

use draw_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_term::{ColorDepth, Overrides, detect};
use pathlamp_theme::Theme;
use pathlamp_tui::Size;
use serde_json::json;

#[test]
fn the_source_is_shown_until_the_drawing_is_ready() {
    let text = format!("before\n\n{}\nafter\n", fenced(AB));
    let mut v = held(&text);
    assert_eq!(whole_screen(&mut v), never_drawn(&text));
    assert_eq!(drawings(&mut v.view), ["running"]);
    v.gate.open();
    settle(&mut v.view);
    let shown = body(&mut v.view);
    let mut want = vec!["before".to_owned(), String::new()];
    want.extend(frame_of(AB, 80));
    want.extend([String::new(), "after".to_owned()]);
    assert_eq!(shown[..want.len()], want);
    assert_eq!(drawings(&mut v.view), ["done"]);
}

/// The first frame starts the drawing, and its end draws the frame that
/// shows it: neither waits for a key.
#[test]
fn a_reader_who_presses_no_key_sees_the_drawing_come() {
    let mut v = held(&fenced(AB));
    assert_eq!(peek(&mut v.view, "│ Alpha │"), (1, false));
    v.gate.open();
    turn_until_shown(&mut v.view, "│ Alpha │");
}

/// Not a word of it on the screen, and it is not tried again and again.
#[test]
fn a_diagram_that_cannot_be_drawn_stays_its_source() {
    let many: String = (0..300).map(|n| format!("    n{n}[Node]\n")).collect();
    for source in [
        "pie title Pets\n    \"Dogs\" : 3\n",
        "flowchart LR\n  a[Open --> b]]\n  ((c\n",
        &format!("flowchart TD\n{many}"),
    ] {
        let text = format!("before\n\n{}\nafter\n", fenced(source));
        let mut v = drawn(&text);
        assert_eq!(whole_screen(&mut v), never_drawn(&text));
        assert_eq!(drawings(&mut v.view), ["done"], "one try: {source}");
        key(&mut v.view, "j");
        key(&mut v.view, "k");
        settle(&mut v.view);
        assert_eq!(drawings(&mut v.view), ["done"], "tried again: {source}");
    }
}

/// The gate stays shut for the whole test, and would hold the loop too
/// if the drawing were made on its thread.
#[test]
fn a_key_is_answered_while_a_diagram_is_drawn() {
    let text = format!("first\n\nsecond\n\n{}\nafter\n", fenced(AB));
    let mut v = held(&text);
    assert_eq!(running(&mut v.view), 1);
    let before = cursor(&mut v.view);
    key(&mut v.view, "j");
    key(&mut v.view, "j");
    assert!(cursor(&mut v.view) > before);
    assert_eq!(running(&mut v.view), 1, "the drawing is still held");
    assert!(frames(&mut v.view)[0][1].starts_with("│ flowchart TD"));
}

#[test]
fn a_diagram_in_a_list_and_in_a_quote_is_drawn_there() {
    let inside = |prefix: &str| -> String {
        fenced(AB)
            .lines()
            .map(|line| format!("{prefix}{line}\n"))
            .collect()
    };
    let text = format!("- item\n\n{}\ntext\n\n{}", inside("  "), inside("> "));
    let mut v = drawn(&text);
    let shown = frames(&mut v.view);
    assert_eq!(shown.len(), 2, "{shown:#?}");
    for frame in shown {
        let width = frame[0].chars().count();
        assert!((70..80).contains(&width), "{frame:#?}");
        assert_eq!(frame, frame_of(AB, width));
    }
}

#[test]
fn every_diagram_of_a_document_is_drawn_also_two_that_are_the_same() {
    let text = [
        fenced(AB),
        fenced(CD),
        fenced(AB),
        "```\nplain\n```\n".into(),
    ]
    .join("\ntext\n\n");
    let mut v = drawn(&text);
    let shown = frames(&mut v.view);
    assert_eq!(
        shown[..3],
        [frame_of(AB, 80), frame_of(CD, 80), frame_of(AB, 80)]
    );
}

/// Drawn at the width it needs, in a frame that much wider, which
/// scrolls sideways as a wide code block does; the text round it stays.
#[test]
fn a_diagram_too_wide_for_the_view_scrolls_sideways() {
    let text = format!("before\n\n{}\nafter\n", fenced(WIDE));
    let mut v = viewer(
        &text,
        Setup {
            size: Size {
                width: 24,
                height: 60,
            },
            ..Setup::default()
        },
    );
    settle(&mut v.view);
    let needs = match pathlamp_draw::mermaid_text(WIDE, 20, pathlamp_draw::Glyphs::Unicode) {
        Err(pathlamp_draw::NotDrawn::TooNarrow { needs }) => needs,
        other => panic!("{other:?}"),
    };
    let whole = frame_of(WIDE, needs + 4);
    let at = |offset: usize| -> Vec<String> {
        let mut rows = vec!["before".to_owned(), String::new()];
        rows.extend(whole.iter().map(|row| {
            let cut: String = row.chars().skip(offset).take(24).collect();
            cut.trim_end().to_owned()
        }));
        rows.extend([String::new(), "after".to_owned()]);
        rows
    };
    let count = whole.len() + 4;
    assert_eq!(body(&mut v.view)[..count], at(0));
    ok(&mut v.view, "view.hscroll", json!({"offset": 3}));
    assert_eq!(body(&mut v.view)[..count], at(3));
    let end = ok(&mut v.view, "view.hscroll", json!({"offset": 1000}));
    let end = usize::try_from(end["offset"].as_u64().unwrap()).unwrap();
    assert!(end >= needs + 4 - 24, "short of the right border: {end}");
    assert_eq!(body(&mut v.view)[..count], at(end));
    assert_eq!(drawings(&mut v.view).last().unwrap(), "done");
}

/// `W` on a drawing: it stays as it is, in the frame it has.
#[test]
fn the_wrap_key_on_a_drawing_leaves_it_whole() {
    let text = format!("before\n\n{}\nafter\n", fenced(WIDE));
    for width in [80, 24] {
        let size = Size { width, height: 60 };
        let mut v = viewer(
            &text,
            Setup {
                size,
                ..Setup::default()
            },
        );
        settle(&mut v.view);
        ok(&mut v.view, "view.cursor", json!({"line": 5}));
        let before = body(&mut v.view);
        assert!(
            before.iter().any(|row| row.contains("Reader")),
            "{before:#?}"
        );
        assert!(
            !before.iter().any(|row| row.contains("participant")),
            "{before:#?}"
        );
        for _ in 0..2 {
            key(&mut v.view, "W");
            settle(&mut v.view);
            assert_eq!(body(&mut v.view), before);
        }
    }
}

#[test]
fn a_label_with_control_and_bidi_characters_is_shown_harmless() {
    let source = "flowchart TD\n    a[\"Al\u{202e}pha\"] --> b[\"Be\u{1b}[31mta\"]\n";
    let mut v = drawn(&fenced(source));
    assert_eq!(frames(&mut v.view), [frame_of(source, 80)]);
    let all = screen(&mut v.view).join("\n");
    assert!(all.contains("│ Be^[[31mta │"), "{all}");
    assert!(!all.contains(['\u{1b}', '\u{202e}']), "{all:?}");
}

#[test]
fn with_ascii_glyphs_the_drawing_is_ascii() {
    let glyphs = Glyphs::Ascii;
    let mut v = viewer(
        &fenced(AB),
        Setup {
            glyphs,
            ..Setup::default()
        },
    );
    settle(&mut v.view);
    let shown = body(&mut v.view);
    assert!(shown[1].starts_with("| +-------+ "), "{shown:#?}");
    assert!(shown[2].starts_with("| | Alpha | "), "{shown:#?}");
    assert!(shown.concat().is_ascii(), "{shown:#?}");
}

/// Each part of a drawing has the theme's colour of its class, and
/// without colour the same characters are there.
#[test]
fn a_drawing_has_the_colours_of_its_parts_and_is_whole_without() {
    let mut v = drawn(&fenced(AB));
    let shown = screen(&mut v.view);
    let theme = Theme::builtin("dark").unwrap();
    // Not on the cursor's row, whose style has more in it.
    for (row, col, c, class) in [
        (3, 2, '│', "diagram.node"),
        (3, 4, 'A', "diagram.label"),
        (5, 6, '│', "diagram.edge"),
        (7, 6, '▾', "diagram.edge"),
    ] {
        assert_eq!(shown[row].chars().nth(col), Some(c), "{shown:#?}");
        let (x, y) = (u16::try_from(col).unwrap(), u16::try_from(row).unwrap());
        let style = v.view.front_end().style_at(x, y).unwrap();
        assert_eq!(style.fg, theme.resolve(class).fg, "{class} at {row}:{col}");
    }
    let caps = detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::None),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps;
    let mut plain = viewer(
        &fenced(AB),
        Setup {
            caps,
            ..Setup::default()
        },
    );
    settle(&mut plain.view);
    assert_eq!(whole_screen(&mut plain), whole_screen(&mut v));
}
