//! Which rows without text have the mark of an empty line that is found
//! (release 2, search-finds-empty-lines): the row that shows the line, and
//! not the space the layout puts between blocks or above a formatted line.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use search_pattern_common::*;
use serde_json::json;

const WIDTH: u16 = 30;
const HEIGHT: u16 = 24;

/// The rows of the screen that have marks after `/^$`, each with the text
/// of the row above it and how many cells are marked.
fn marked(view: &mut pathlamp_tui::EventLoop) -> Vec<(String, usize)> {
    ok(
        view,
        "search.start",
        json!({ "pattern": "^$", "mode": "regex" }),
    );
    ok(view, "search.accept", json!({}));
    // The cursor line on an empty row has a cell of its own.
    ok(view, "view.cursor", json!({ "line": 1 }));
    let mut cells = highlight(view, WIDTH, HEIGHT);
    cells.retain(|cell| cell.1 < HEIGHT - 1);
    let rows = screen(view);
    let mut found: Vec<(u16, usize)> = Vec::new();
    for (_, row) in cells {
        match found.last_mut() {
            Some(last) if last.0 == row => last.1 += 1,
            _ => found.push((row, 1)),
        }
    }
    // The rows of cells are counted from 1.
    let above = |row: u16| {
        rows[usize::from(row) - 2]
            .trim_matches(['│', ' '])
            .to_owned()
    };
    found
        .into_iter()
        .map(|(row, count)| (above(row), count))
        .collect()
}

#[test]
fn the_space_between_blocks_is_not_marked() {
    let text = "# T\n\nalpha\n\n- a\n\n- b\n\n  c\n\n> q\n>\n> r\n\n```\naaa\n\nbbb\n```\n\nend\n";
    let (mut view, _dir) = selecting(text, "a.md", WIDTH, HEIGHT);

    assert_eq!(marked(&mut view), [("aaa".to_owned(), 1)]);
}

#[test]
fn the_empty_lines_of_an_html_block_are_marked() {
    let text = "intro\n\n<pre>\naaa\n\n\nbbb\n</pre>\n";
    let (mut view, _dir) = selecting(text, "a.md", WIDTH, HEIGHT);

    let wanted = [("aaa".to_owned(), 1), (String::new(), 1)];
    assert_eq!(marked(&mut view), wanted, "{:#?}", screen(&mut view));
}

/// A formatted line of JSON Lines has a blank row above it, and so has an
/// empty one: the second row is the line's.
#[test]
fn a_formatted_empty_line_is_marked_once() {
    let text = "{\"a\":1}\n\n{\"b\":2}\n";
    let (mut view, _dir) = selecting(text, "a.jsonl", WIDTH, HEIGHT);
    ok(&mut view, "view.format", json!({ "enabled": true }));

    let wanted = [(String::new(), 1)];
    assert_eq!(marked(&mut view), wanted, "{:#?}", screen(&mut view));
}
