//! What an empty entry of a list that can be followed leaves as it was:
//! a list with text in every entry, a link with no text in rendered
//! markdown, how an empty row looks without the focus, and what copying
//! it gives.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

use empty_entry_common::*;
use serde_json::json;

const FULL: &str = "alpha\nbeta\ngamma\n";

#[test]
fn a_list_with_text_in_every_entry_is_drawn_and_stepped_through_as_before() {
    let (mut view, _dir) = filtered(FULL, FILTER, WIDTH, HEIGHT);
    assert_eq!(screen(&mut view)[1..4], ["alpha", "beta", "gamma"]);
    for (entry, text) in [(1, "alpha"), (2, "beta"), (3, "gamma"), (3, "gamma")] {
        step(&mut view, "next");
        assert_eq!(yanked_line(&mut view), Some(entry as u64));
        let cells: Vec<u16> = (1..=u16::try_from(text.len()).unwrap()).collect();
        for row in 1..=3 {
            let want = if row == entry { &cells[..] } else { &[] };
            assert_eq!(reversed_on(&mut view, row_of(row), WIDTH), want, "{text}");
        }
    }
    step(&mut view, "prev");
    assert_eq!(yanked_line(&mut view), Some(2));
    let shown = ok(&mut view, "hints.show", json!({}));
    assert_eq!(shown["labels"].as_array().unwrap().len(), 3, "{shown}");
    assert_eq!(screen(&mut view)[1..4], ["alpha", "seta", "damma"]);
}

#[test]
fn a_click_on_an_entry_with_text_follows_it_and_one_past_its_end_does_not() {
    let (mut view, _dir) = filtered(FULL, FILTER, WIDTH, HEIGHT);
    click(&mut view, 12, row_of(2));
    assert_eq!(at(&mut view).0, "results");
    click(&mut view, 4, row_of(2));
    assert_eq!(at(&mut view), in_file(2));
}

#[test]
fn a_click_right_of_the_one_cell_of_an_empty_row_follows_nothing() {
    for entry in EMPTY {
        let (mut view, _dir) = list();
        click(&mut view, 2, row_of(entry));
        assert_eq!(at(&mut view).0, "results", "entry {entry}");
    }
}

#[test]
fn an_empty_row_without_the_focus_is_blank_and_plain_but_for_the_cursor_line() {
    let (mut view, _dir) = list();
    let assert_plain = |view: &mut pathlamp_tui::EventLoop, when: &str| {
        let rows = screen(view);
        for entry in EMPTY {
            let row = row_of(entry);
            assert_eq!(rows[usize::from(row) - 1].trim(), "", "{when}: {entry}");
            // The cursor line on a row that draws nothing is one cell.
            let at_cursor = cursor(view) == u64::try_from(entry).unwrap();
            for col in 1..=WIDTH {
                let style = style(view, col, row);
                let marked = at_cursor && col == 1;
                assert_eq!(
                    reversed(style),
                    marked,
                    "{when}: entry {entry}, column {col}"
                );
                assert!(!underlined(style), "{when}: entry {entry}, column {col}");
            }
        }
    };
    assert_plain(&mut view, "as opened");
    go(&mut view, 3);
    assert_plain(&mut view, "with the cursor on one");
    // The first step is to entry 1, the second to `alpha`.
    step(&mut view, "next");
    step(&mut view, "next");
    assert_plain(&mut view, "with the focus on another row");
}

#[test]
fn copying_an_empty_row_gives_an_empty_line() {
    let (mut view, _dir) = list();
    go(&mut view, 3);
    ok(&mut view, "sel.yank", json!({ "target": "line" }));
    assert_eq!(copied(), [""]);

    // Whole rows from the first entry to the last.
    go(&mut view, 1);
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    go(&mut view, 6);
    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    assert_eq!(copied()[1..], ["\nalpha\n\n\nbeta\n\n"]);
}

#[test]
fn a_link_with_no_text_in_markdown_has_no_cell() {
    for text in [
        "[](x.md)\n",
        "before\n\n[](x.md)\n\nafter\n",
        "* [](x.md)\n* two\n",
    ] {
        let (mut view, dir) = selecting(text, "doc.md", WIDTH, HEIGHT);
        std::fs::write(dir.path().join("x.md"), "x\n").unwrap();
        let rows = screen(&mut view);
        step(&mut view, "next");
        assert_eq!(yanked_line_error(&mut view), "view.no_link", "{text:?}");
        let follow = dispatch(&mut view, "view.follow", json!({}));
        assert_eq!(follow.unwrap_err()["data"]["kind"], "view.no_link");
        let hints = dispatch(&mut view, "hints.show", json!({}));
        assert_eq!(hints.unwrap_err()["data"]["kind"], "hints.no_links");
        for row in 2..HEIGHT - 1 {
            click(&mut view, 1, row);
            click(&mut view, 3, row);
            assert_eq!(current(&mut view), "doc.md", "{text:?} row {row}");
        }
        assert_eq!(screen(&mut view)[..5], rows[..5], "{text:?}");
    }
}

fn yanked_line_error(view: &mut pathlamp_tui::EventLoop) -> String {
    dispatch(view, "sel.yank", json!({ "target": "link" })).unwrap_err()["data"]["kind"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn a_list_of_no_entries_has_no_link() {
    let (mut view, _dir) = filtered(FULL, "nothing", WIDTH, HEIGHT);
    let follow = dispatch(&mut view, "view.follow", json!({}));
    assert_eq!(follow.unwrap_err()["data"]["kind"], "view.no_link");
    let hints = dispatch(&mut view, "hints.show", json!({}));
    assert_eq!(hints.unwrap_err()["data"]["kind"], "hints.no_links");
}
