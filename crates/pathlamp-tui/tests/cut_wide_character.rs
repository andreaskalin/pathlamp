//! A wide character that the right edge cuts: its cell is blank, in the
//! style and with the link of the character, and nothing that follows it
//! is drawn there; the same scrolled sideways and not.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Screen, Size, Viewing};
use ratatui::style::{Color, Modifier};
use serde_json::json;
use tempfile::TempDir;

const HEIGHT: u16 = 12;

/// `text` in the file `name`, its lines and the table at its top cut.
fn cut(name: &str, text: &str, width: u16) -> (EventLoop, TempDir) {
    let size = Size {
        width,
        height: HEIGHT,
    };
    let (mut view, dir) = viewing_file(name, text, size, true);
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    (view, dir)
}

fn drawn(view: &mut EventLoop, width: u16) -> Screen {
    let size = Size {
        width,
        height: HEIGHT,
    };
    render_screen(view.view_mut(), size)
}

/// The screen row that has `text` in it, from its left edge on.
fn row_with(screen: &Screen, text: &str) -> u16 {
    let rows = pathlamp_tui::view::text_lines(&screen.buffer);
    let found = rows.iter().skip(1).position(|row| row.contains(text));
    let found = found.unwrap_or_else(|| panic!("no {text:?} in {rows:#?}"));
    u16::try_from(found + 1).unwrap()
}

/// The last cell of row `y` is blank and looks as the character two
/// columns before it, of the same run.
fn blank_as_the_run(screen: &Screen, y: u16, what: &str) {
    let last = screen.buffer.area.right() - 1;
    let (cell, before) = (&screen.buffer[(last, y)], &screen.buffer[(last - 2, y)]);
    assert_eq!(before.symbol(), "日", "{what}: the premise");
    assert_eq!(cell.symbol(), " ", "{what}");
    assert_eq!(cell.style(), before.style(), "{what}");
    assert_eq!(
        screen.link_at(last, y),
        screen.link_at(last - 2, y),
        "{what}"
    );
}

fn table() -> String {
    let wide = "日".repeat(15);
    format!(
        "| {wide}**bold** | second column | third |\n|---|---|---|\n\
         | a{wide}[link](https://example.com/o) | b | c |\n\
         | c[{wide}](https://example.com/w)tail | b | c |\n"
    )
}

#[test]
fn a_frozen_column_as_wide_as_the_view_ends_in_a_blank_cell() {
    for (width, rows) in [(20, &["日日"][..]), (21, &["a日", "c日"])] {
        for offset in [0, 3] {
            let (mut view, _dir) = cut("a.md", &table(), width);
            let answer = ok(&mut view, "view.hscroll", json!({ "offset": offset }));
            assert_eq!(answer["offset"], offset);
            let screen = drawn(&mut view, width);
            for text in rows {
                let y = row_with(&screen, text);
                blank_as_the_run(&screen, y, &format!("{text}, {width}, {offset}"));
            }
            if width == 21 {
                let linked = |text| screen.link_at(20, row_with(&screen, text));
                assert_eq!(linked("c日"), Some("https://example.com/w"));
                assert_eq!(linked("a日"), None);
            }
        }
    }
}

const COLOURED: &str = "\x1b[31mabcde日日\x1b[32mgreen\n";

#[test]
fn coloured_text_cut_in_a_wide_character_ends_in_a_blank_cell() {
    // The second wide character is cut, unscrolled and scrolled by one.
    for (width, offset) in [(8, 0), (7, 1)] {
        let (mut view, _dir) = cut("a.txt", COLOURED, width);
        ok(&mut view, "view.hscroll", json!({ "offset": offset }));
        let screen = drawn(&mut view, width);
        blank_as_the_run(&screen, 1, &format!("{width}, {offset}"));
        let last = &screen.buffer[(width - 1, 1)];
        assert_ne!(last.fg, Color::Reset, "the colour of the run");
    }
}

/// A character of no width at the edge takes no cell, and does not hide
/// that the wide one after it is cut.
#[test]
fn a_character_of_no_width_before_the_cut_one_changes_nothing() {
    let text = COLOURED.replacen("日日", "日\u{200b}日", 1);
    let (mut view, _dir) = cut("a.txt", &text, 8);
    let screen = drawn(&mut view, 8);
    blank_as_the_run(&screen, 1, "after a zero-width space");
}

/// The cell stands for the character cut: a match and a selection of it
/// are marked there.
#[test]
fn a_match_and_a_selection_mark_the_blank_cell_of_the_character_cut() {
    for method in ["search.start", "sel.set"] {
        for (width, offset) in [(8, 0), (7, 1)] {
            let (mut view, _dir) = cut("a.txt", "abcde日本green\n", width);
            ok(&mut view, "view.hscroll", json!({ "offset": offset }));
            let params = if method == "search.start" {
                json!({ "pattern": "本" })
            } else {
                json!({ "range": { "start": { "line": 1, "col": 7 }, "end": { "line": 1, "col": 8 } } })
            };
            ok(&mut view, method, params);
            ok(&mut view, "view.hscroll", json!({ "offset": offset }));
            let screen = drawn(&mut view, width);
            let cell = |x: u16| &screen.buffer[(x, 1)];
            let marked = |x| cell(x).modifier.contains(Modifier::REVERSED);
            assert_eq!(cell(width - 1).symbol(), " ", "{method}");
            assert!(marked(width - 1), "{method} at {offset}");
            assert!(!marked(width - 3), "{method} at {offset}");
        }
    }
}

/// A link whose only cell on the screen is the blank one has its hint
/// there; one right of the edge has none.
#[test]
fn a_hint_is_drawn_on_the_blank_cell_of_its_own_link_only() {
    let table = "| k | two |\n|---|---|\n\
                 | abcdefg[日日](https://example.com/w)[tail](https://example.com/t) | x |\n";
    // ` abcdefg` and one cell more.
    let (mut view, _dir) = cut("a.md", table, 9);
    let labels = ok(&mut view, "hints.show", json!({}))["labels"].clone();
    let label = labels[0]["label"].as_str().unwrap();
    assert_eq!(labels[0]["target"], "https://example.com/w");
    let screen = drawn(&mut view, 9);
    let y = row_with(&screen, "abcdefg");
    assert_eq!(screen.buffer[(8, y)].symbol(), label);
}
