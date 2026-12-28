//! A place in text that is not drawn, deep in a tall table row, shows the
//! line of the last text drawn before it in the same cell.

mod mouse_common;
mod undrawn_in_row_common;

use serde_json::json;
use undrawn_in_row_common::*;

/// Where a command puts the cursor for a place that is not drawn.
#[derive(Clone, Copy)]
enum Way {
    /// A search for this text.
    Search(&'static str),
    /// `nav.goto` on the column of the first of this text, and on so many
    /// characters after it.
    Goto(&'static str, usize),
    /// `nav.goto` on the bar after the tall cell.
    Bar,
}

impl Way {
    fn go(self, viewer: &mut Viewer) -> u64 {
        match self {
            Way::Search(pattern) => viewer.found(pattern),
            Way::Goto(text, after) => {
                let col = viewer.col_of(text) + after;
                viewer.gone_to(col)
            }
            Way::Bar => {
                let cell = viewer.col_of("w00000") - 1;
                let bar = viewer.source.chars().skip(cell).position(|c| c == '|');
                viewer.gone_to(cell + bar.unwrap() + 1)
            }
        }
    }
}

/// For each table and cell, with the tall cell ending in `ending`: `way` puts
/// the cursor on the line that draws `word`, the last text before its place.
#[track_caller]
fn shows(ending: &str, way: Way, word: &str) {
    let mut failures = Vec::new();
    for table in TABLES {
        for cell in CELLS {
            let mut viewer = Viewer::new(table, cell, ending);
            let col = viewer.col_of(word);
            let drawn = viewer.gone_to(col);
            let first = viewer.gone_to(viewer.col_of("w00000"));
            assert!(drawn > first + 10, "{}: the row is tall", viewer.what);
            assert!(viewer.cursor_row_shows("w00000"), "{}", viewer.what);
            let at = way.go(&mut viewer);
            if at != drawn || !viewer.cursor_row_shows(word) {
                failures.push(format!(
                    "{}: on layout line {at}, not {drawn} with {word} (the row starts on {first})",
                    viewer.what
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_search_in_a_links_address_shows_the_link() {
    shows("[lnk](zurl)", Way::Search("zurl"), "lnk");
}

#[test]
fn the_parenthesis_that_closes_a_link_shows_the_link() {
    shows("[lnk](zurl)", Way::Goto(")", 0), "lnk");
}

#[test]
fn the_stars_that_close_strong_text_show_it() {
    shows("**bld**", Way::Goto("bld", "bld".len()), "bld");
}

#[test]
fn the_backtick_that_closes_code_shows_it() {
    shows("`cde`", Way::Goto("cde", "cde".len()), "cde");
}

#[test]
fn the_bar_after_a_cell_shows_the_end_of_the_cell() {
    shows("end", Way::Bar, "end");
}

/// A word that does not fit after the link goes on the next line: the address
/// shows the link all the same, not the text after it.
#[test]
fn a_search_in_the_address_of_a_link_at_the_end_of_a_line_shows_the_link() {
    let long = "q".repeat(80);
    let ending = format!("[lnk](zurl) {long}");
    let cell = Cell {
        header: false,
        followed: false,
    };
    let mut viewer = Viewer::new(Table::Wrapped, cell, &ending);
    let col = viewer.col_of("lnk");
    let link = viewer.gone_to(col);
    let after = viewer.gone_to(viewer.col_of("qqq"));
    assert_ne!(link, after, "the premise");
    assert_eq!(viewer.found("zurl"), link);
}

#[test]
fn a_search_in_a_links_address_shows_the_link_with_the_column_cursor() {
    let mut failures = Vec::new();
    for table in TABLES {
        for cell in CELLS {
            let mut viewer = Viewer::new(table, cell, "[lnk](zurl)");
            let col = viewer.col_of("lnk");
            let drawn = viewer.gone_to(col);
            // A jump ends the cursor mode, so it is turned on after it.
            viewer.go_top();
            ok(&mut viewer.view, "view.column", json!({"enabled": true}));
            let link = viewer.found("lnk");
            assert_eq!(link, drawn, "{}: the premise", viewer.what);
            let at = viewer.found("zurl");
            if at != drawn {
                failures.push(format!("{}: on {at}, not {drawn}", viewer.what));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_place_in_an_empty_first_cell_shows_the_first_line_of_the_row() {
    an_empty_cell_shows_the_first_line(Empty::First, false);
}

#[test]
fn a_place_in_an_empty_last_cell_shows_the_first_line_of_the_row() {
    an_empty_cell_shows_the_first_line(Empty::Last, false);
}

#[test]
fn a_place_in_an_empty_last_cell_of_a_header_shows_its_first_line() {
    an_empty_cell_shows_the_first_line(Empty::Last, true);
}
