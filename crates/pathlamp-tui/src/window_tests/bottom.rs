//! Where `view.goto target=bottom` puts the cursor, and what it lays out
//! (release 2, goto-bottom-long-last-line): the document's last row,
//! whatever that row shows, on the pieces near it only.

use super::*;

/// 30 columns and 8 rows of document.
const NARROW: Size = Size {
    width: 30,
    height: 10,
};

fn words(count: usize) -> String {
    (1..=count).map(|word| format!("w{word} ")).collect()
}

/// A view of `text` as a file named `name`, gone to the bottom.
fn at_the_bottom(name: &str, text: &str) -> (TempDir, EventLoop, Runs) {
    let (dir, path) = temp_file(name, text);
    let (mut view, runs) = viewing(&path, NARROW, false);
    runs.take();
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    (dir, view, runs)
}

/// The cursor is on the last row of the document, which is the last row
/// of the screen.
fn assert_on_the_last_row(view: &mut EventLoop, what: &str) {
    let area = view.view_mut().area_mut();
    let lines = area.lines_upto(usize::MAX);
    assert!(lines > 8, "{what}: longer than the screen");
    let place = (area.global_cursor(), area.global_top());
    assert_eq!(place, (lines - 1, lines - 8), "{what}");
}

#[test]
fn the_bottom_of_a_long_last_line_lays_out_the_pieces_near_the_screen_only() {
    let text = format!("first\n{}\n", words(1_000_000));
    for (chopped, keys) in [(false, "end"), (true, "end"), (false, "G"), (true, "G")] {
        let (_dir, path) = temp_file("long.txt", &text);
        let (mut view, runs) = viewing(&path, NARROW, false);
        let wrap = json!({"name": "view.wrap", "value": !chopped});
        ok(&mut view, "config.set", wrap);
        runs.take();
        feed(&mut view, keys);
        let pieces = view.view_mut().area().blocks;
        let laid_out = laid_out(&runs);
        assert!(pieces > 400, "{pieces} pieces");
        assert!(laid_out <= 12, "{keys}, chopped {chopped}: {laid_out}");
        assert_on_the_last_row(&mut view, keys);
    }
}

/// What ends a document on a row that is not the first row of its last
/// source line: the file's name, its text, and the source line the last
/// row shows last.
fn ends() -> Vec<(&'static str, &'static str, String, u64)> {
    let before = |text: &str| format!("# Title\n\n{}\n\n{text}", words(60));
    let joined: String = (0..40).map(|n| format!("item{n}\n")).collect();
    let wide = format!("| a | b |\n|---|---|\n| x | {} |\n", words(60));
    let csv: String = (0..20).map(|n| format!("{n},two,three\n")).collect();
    vec![
        ("wrapped", "a.txt", format!("one\n{}\n", words(90)), 2),
        ("blank lines", "a.txt", format!("{}\n\n\n", words(90)), 3),
        ("joined", "a.md", before(&joined), 44),
        ("a code block", "a.md", before("```\ncode\n```\n"), 7),
        ("a rule", "a.md", before("---\n"), 5),
        ("a table row", "a.md", before(&wide), 7),
        ("a definition", "a.md", before("[x]: http://a.b\n"), 3),
        ("csv", "a.csv", csv, 20),
    ]
}

#[test]
fn the_bottom_is_the_last_row_and_the_last_line_it_shows() {
    for (what, name, text, line) in ends() {
        let (_dir, mut view, _) = at_the_bottom(name, &text);
        assert_on_the_last_row(&mut view, what);
        let shown = rows(&mut view);
        assert_eq!(cursor_line(&mut view), Some(line), "{what}: {shown:#?}");
    }
}

#[test]
fn the_column_cursor_goes_to_the_last_row_or_stays_on_it() {
    for (what, name, text, _) in ends() {
        let (_dir, path) = temp_file(name, &text);
        let (mut view, _) = viewing(&path, NARROW, false);
        ok(&mut view, "view.column", json!({"enabled": true}));
        ok(&mut view, "view.goto", json!({"target": "bottom"}));
        assert_on_the_last_row(&mut view, what);
        let area = view.view_mut().area();
        let source = &area.layout.lines[area.cursor].source;
        let place = area.column_place().unwrap();
        let shows = source.start.offset <= place.offset && place.offset < source.end.offset;
        assert!(shows || !place.drawn, "{what}: {place:?} in {source:?}");
        let draws = area.places(area.cursor).next().is_some();
        assert_eq!(place.drawn, draws, "{what}");
    }
}

/// The bottom is the same place wherever the cursor was, also on the
/// last row already, put there by a goto of another line it shows.
#[test]
fn the_bottom_from_the_last_row_is_the_bottom() {
    for (what, name, text, line) in ends() {
        let (_dir, mut view, _) = at_the_bottom(name, &text);
        let path = view.view_mut().area().path.clone().unwrap();
        let area = view.view_mut().area();
        let first = area.layout.lines[area.cursor].source.start;
        let goto = json!({"path": path, "line": first.line, "col": first.col});
        ok(&mut view, "nav.goto", goto);
        ok(&mut view, "view.goto", json!({"target": "bottom"}));
        assert_on_the_last_row(&mut view, what);
        assert_eq!(cursor_line(&mut view), Some(line), "{what}");
    }
}

/// The cursor's source line and the screen but its status line, which
/// says what was done last.
fn shown(view: &mut EventLoop) -> (Option<u64>, Vec<String>) {
    let mut rows = rows(view);
    rows.pop();
    (cursor_line(view), rows)
}

/// The place the bottom is kept at is the last row's text: a reload, and
/// a new layout and back, show the same screen, and the cursor is on the
/// screen between them.
#[test]
fn the_bottom_is_kept_over_a_reload_and_a_new_layout() {
    for (what, name, text, line) in ends() {
        for column in [false, true] {
            let what = format!("{what}, column cursor {column}");
            let (_dir, path) = temp_file(name, &text);
            let (mut view, _) = viewing(&path, NARROW, false);
            ok(&mut view, "view.column", json!({"enabled": column}));
            ok(&mut view, "view.goto", json!({"target": "bottom"}));
            let before = shown(&mut view);
            let reload = json!({"path": path.to_str().unwrap()});
            ok(&mut view, "doc.reload", reload);
            assert_on_the_last_row(&mut view, &what);
            assert_eq!(shown(&mut view), before, "{what}");
            for numbers in [true, false] {
                let numbers = json!({"name": "view.line_numbers", "value": numbers});
                ok(&mut view, "config.set", numbers);
                let area = view.view_mut().area();
                assert!((area.top..area.top + 8).contains(&area.cursor), "{what}");
                let told = cursor_line(&mut view);
                assert!(column || told == Some(line), "{what}: {told:?}");
            }
            assert_on_the_last_row(&mut view, &what);
            assert_eq!(shown(&mut view), before, "{what}");
        }
    }
}

/// `G`, the last row of the last source line, has its cursor on the
/// screen too, also where that is not the document's last row.
#[test]
fn the_last_line_is_on_the_screen() {
    for (what, name, text, _) in ends() {
        let (_dir, path) = temp_file(name, &text);
        let (mut view, _) = viewing(&path, NARROW, false);
        feed(&mut view, "G");
        let area = view.view_mut().area();
        let (cursor, top) = (area.global_cursor(), area.global_top());
        assert!((top..top + 8).contains(&cursor), "{what}: {cursor}, {top}");
    }
}
