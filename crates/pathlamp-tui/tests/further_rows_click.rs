//! A click without the column cursor on a further row of a record of
//! several source lines goes to that row, and the screen stays.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

/// The viewer with the row that `word` starts two rows below the top, and
/// the next row that a line starts five below that: a click on either
/// scrolls nothing.
fn at_row(word: &str) -> (EventLoop, TempDir) {
    let (mut view, dir) = viewer();
    down_to(&mut view, word);
    (view, dir)
}

/// On each word, in the space after the text and in the empty cell left of
/// it.
#[test]
fn a_click_on_a_row_that_a_line_starts_puts_the_cursor_there() {
    for (above, i) in [("line00", 4), ("line12", 16)] {
        let word = format!("line{i:02}");
        let (mut view, _dir) = at_row(above);
        let top = top_row(&mut view);
        let (first, row) = cell_of(&mut view, &word, 0);
        for col in [2, first, first + 3, first + 8, first + 13, WIDTH] {
            let back = cell_of(&mut view, above, 0);
            click(&mut view, back.0, back.1);
            click(&mut view, col, row);
            let what = format!("{word}, column {col}: {:#?}", screen(&mut view));
            assert_eq!(top_row(&mut view), top, "{what}");
            assert_eq!(screen_row(&mut view) + 2, usize::from(row), "{what}");
            assert_eq!(status_line(&mut view), line_of(i), "{what}");
        }
    }
}

/// On a row whose first line starts on the row above, the cursor may be on
/// either: a click goes to a source line, as in a paragraph.
#[test]
fn a_click_on_any_row_of_the_record_leaves_the_screen_as_it_is() {
    let (mut view, _dir) = at_row("line12");
    let top = top_row(&mut view);
    let rows = screen(&mut view);
    for (row, shown) in rows.iter().enumerate().take(9).skip(4) {
        click(&mut view, 8, u16::try_from(row + 1).unwrap());
        assert_eq!(top_row(&mut view), top, "{shown}");
        let at = screen_row(&mut view) + 1;
        assert!(at == row || at + 1 == row, "{shown}: on {}", rows[at]);
    }
}

#[test]
fn a_copy_and_a_search_after_a_click_go_by_the_row_clicked() {
    let (mut view, _dir) = viewer();
    ok(&mut view, "search.start", json!({"pattern": "bbbb"}));
    down_to(&mut view, "line12");
    let (col, row) = cell_of(&mut view, "line16", 0);
    click(&mut view, col, row);
    press(&mut view, "Y n");
    assert_eq!(copied(), ["line16 aaaa bbbb cccc w16"]);
    assert_eq!(session_place(&mut view), (line_of(16), 13));
}
