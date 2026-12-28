//! What holds before the change: a place in most empty cells of a tall table
//! row shows the row's first line, and a place that is drawn is shown on the line
//! that draws it.

mod mouse_common;
mod undrawn_in_row_common;

use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{Size, Viewing};
use serde_json::json;
use undrawn_in_row_common::*;

#[test]
fn a_place_in_an_empty_cell_with_another_after_it_shows_the_first_line() {
    an_empty_cell_shows_the_first_line(Empty::Middle, false);
    an_empty_cell_shows_the_first_line(Empty::Middle, true);
    an_empty_cell_shows_the_first_line(Empty::First, true);
}

const WIDTH: u16 = 40;
const HEIGHT: u16 = 80;

/// A table whose rows take several lines, with markup in its cells.
const DRAWN: &str = "\
| key *kk* | wide column | last |
|---|---|---|
| **ab** cd | alpha beta [lnk](zurl) gamma `code` delta (eps) zeta **bold** eta theta iota kappa lambda mu nu xi omicron [end](u) | one two three four five six |
|  | rho sigma tau upsilon phi chi psi omega, é and ö, ~~gone~~ _em_ <https://x.example> | `z` |
| q |  | [last](v) **w** |
";

/// Every character drawn: its place on the screen, and in the file.
fn drawn_places(viewer: &mut Viewer) -> Vec<(u64, usize)> {
    let rows = screen(&mut viewer.view);
    let mut places = Vec::new();
    for row in 2..HEIGHT {
        let shown: Vec<char> = rows[usize::from(row - 1)].chars().collect();
        for x in 1..=WIDTH {
            let Some(&c) = shown.get(usize::from(x - 1)) else {
                continue;
            };
            let Some(offset) = source_offset(viewer.view.view_mut(), x, row) else {
                continue;
            };
            // A bar is drawn by another glyph, and a blank may be padding.
            if DRAWN[offset..].starts_with(c) && !c.is_whitespace() {
                places.push((u64::from(row - 2), offset));
            }
        }
    }
    places
}

#[test]
fn a_place_that_is_drawn_is_shown_on_the_line_that_draws_it() {
    for column in [false, true] {
        let what = format!("column {column}");
        let mut viewer = Viewer::of(DRAWN, 1, Table::Wrapped, what);
        let size = Size {
            width: WIDTH,
            height: HEIGHT,
        };
        viewer
            .view
            .sender()
            .send(pathlamp_tui::Event::Resize(size))
            .unwrap();
        viewer.view.turn().unwrap();
        ok(
            &mut viewer.view,
            "view.column",
            json!({ "enabled": column }),
        );
        viewer.go_top();
        let places = drawn_places(&mut viewer);
        assert!(places.len() > 150, "{}", places.len());
        let path = ok(&mut viewer.view, "doc.info", json!({}))["path"].clone();
        let mut failures = Vec::new();
        for (index, offset) in places {
            let start = DRAWN[..offset].rfind('\n').map_or(0, |at| at + 1);
            let line = DRAWN[..offset].matches('\n').count() + 1;
            let col = DRAWN[start..offset].chars().count() + 1;
            ok(&mut viewer.view, "view.goto", json!({"target": "top"}));
            // A jump to another line ends the cursor mode: the column cursor
            // is put on a place by `view.cursor`.
            if column {
                ok(
                    &mut viewer.view,
                    "view.cursor",
                    json!({"line": line, "col": col}),
                );
            } else {
                let place = json!({"path": path, "line": line, "col": col});
                ok(&mut viewer.view, "nav.goto", place);
            }
            let cursor = ok(&mut viewer.view, "view.cursor", json!({}));
            let on_it = !column || cursor["offset"] == offset;
            if cursor["index"] != index || !on_it {
                failures.push(format!(
                    "{line}:{col} is drawn on layout line {index}: the cursor is {cursor}"
                ));
            }
        }
        assert!(failures.is_empty(), "{column}: {}", failures.join("\n"));
    }
}

/// Markup that drawn text follows directly is of that text: where the line
/// wraps just before a link, or strong text, a place on what opens it shows
/// its line, not that of the word before.
#[test]
fn markup_that_opens_text_at_the_start_of_a_line_shows_that_line() {
    let words: Vec<String> = (0..600).map(|i| format!("w{i:05}")).collect();
    let words = words.join(" ");
    // Too long for what the last line of the words has left.
    let long = "q".repeat(90);
    for (ending, pattern) in [
        (format!("[{long}](zurl)"), "[qqq"),
        (format!("**{long}**"), "**qqq"),
    ] {
        let text = format!("| k | wide |\n|--|--|\n| b | {words} {ending} |\n");
        let mut viewer = Viewer::of(&text, 3, Table::Wrapped, pattern.to_string());
        let col = viewer.col_of("w00599");
        let before = viewer.gone_to(col);
        let col = viewer.col_of("qqq");
        let opened = viewer.gone_to(col);
        assert_ne!(before, opened, "{pattern}: the premise");
        assert_eq!(viewer.found(pattern), opened, "{pattern}: a search");
        let col = viewer.col_of(pattern);
        assert_eq!(viewer.gone_to(col), opened, "{pattern}: nav.goto");
    }
}
