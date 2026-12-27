//! Where the screen is when a search opens a drawn diagram, and when the
//! blocks are drawn again (markdown 6, mermaid-source): the row the block
//! begins on stays when the match fits on the screen below it, and a clear
//! leaves the cursor on its text and on its row.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const HEIGHT: u16 = 24;

/// Forward from above the block and backward from under it, by a script and
/// as a line is typed, wherever the block is on the screen.
#[test]
fn the_row_an_opened_block_begins_on_does_not_move() {
    // The cursor's line and row, and the search from there. The first block
    // begins 2 rows under line 23, the second 2 under line 36; the drawing of
    // the first ends 2 above line 30.
    let forward = [(23, 2), (23, 9), (23, 15), (36, 2), (36, 9)].map(|at| (at, "/"));
    let backward = [(30, 13), (30, 16), (30, 19)].map(|at| (at, "?"));
    for on in [false, true] {
        for ((line, row), prompt) in forward.into_iter().chain(backward) {
            for by_key in [false, true] {
                let what = format!("{prompt} from {line} on row {row}, {on}, by key {by_key}");
                let (pattern, begins) = if line < 36 {
                    ("Beta", 25)
                } else {
                    ("Delta", 38)
                };
                let mut v = sized(&two(), 60, HEIGHT);
                put(&mut v, line, row);
                let view = &mut v.view;
                cursor_mode(view, on);
                let below = usize::try_from(row).unwrap();
                let was = tops(view).into_iter();
                let mut was = was.filter(|top| {
                    if prompt == "/" {
                        *top > below
                    } else {
                        *top < below
                    }
                });
                let was = was.next().expect("the block is on the screen");
                if by_key {
                    key(view, prompt);
                    typed(view, pattern);
                } else {
                    let direction = if prompt == "/" { "forward" } else { "backward" };
                    let params = json!({"pattern": pattern, "direction": direction});
                    ok(view, "search.start", params);
                }
                let found = row_with(view, &format!("[{pattern}]"));
                assert_eq!(found, was + 2, "{what}: {:#?}", body(view));
                assert!(tops(view).contains(&was), "{what}");
                if by_key {
                    key(view, "enter");
                    assert_eq!(
                        row_with(view, &format!("[{pattern}]")),
                        was + 2,
                        "{what}: accepted"
                    );
                }
                assert_eq!(cursor(view), begins + 2, "{what}");
                assert_eq!(screen_row(view), found as u64, "{what}");
            }
        }
    }
}

/// The first rows of a tall block are at the bottom of the screen, and the
/// match is below that; or the block begins above the screen.
#[test]
fn a_match_that_does_not_fit_below_the_row_of_its_block_is_shown() {
    let nodes: String = (0..12)
        .map(|n| format!("    n{n}[Node{n}] --> n{}\n", n + 1))
        .collect();
    let text = format!(
        "{}{}\n{}",
        paragraphs(0..20),
        fenced(&format!("flowchart TD\n{nodes}")),
        paragraphs(20..60)
    );
    for on in [false, true] {
        // The block begins on line 41, Node9 is 11 rows below that.
        for (line, row, prompt) in [(39, 14, "/"), (57, 6, "?")] {
            let what = format!("{prompt} from {line}, {on}");
            let mut v = sized(&text, 60, HEIGHT);
            put(&mut v, line, row);
            let view = &mut v.view;
            cursor_mode(view, on);
            key(view, prompt);
            typed(view, "Node9");
            let found = row_with(view, "[Node9]");
            assert!(marks(view).contains(&(found, "Node9".to_owned())), "{what}");
            key(view, "enter");
            assert_eq!(cursor(view), 52, "{what}");
            assert_eq!(screen_row(view), row_with(view, "[Node9]") as u64, "{what}");
        }
    }
}

/// The cursor on the match, wherever that is on the screen.
#[test]
fn a_clear_leaves_the_cursor_in_its_block_and_on_its_row() {
    for on in [false, true] {
        for row in [2, 3, 7, 15, 19] {
            let what = format!("on row {row}, {on}");
            let mut v = sized(&two(), 60, HEIGHT);
            let view = &mut v.view;
            cursor_mode(view, on);
            key(view, "/");
            typed(view, "Delta");
            key(view, "enter");
            put(&mut v, 40, row);
            let view = &mut v.view;
            run(view, "search.clear");
            assert_eq!(screen_row(view), row, "{what}");
            assert!(
                (38..=41).contains(&cursor(view)),
                "{what}: {}",
                cursor(view)
            );
            let shown = body(view)[usize::try_from(row).unwrap()].clone();
            assert!(shown.starts_with('│'), "{what}: {shown}");
            assert_ne!(node(view, "Gamma"), As::Source, "{what}");
        }
    }
}

/// At the top of a document there is nothing to scroll: the cursor goes to
/// the row of the drawing that is on its row of the screen.
#[test]
fn a_clear_moves_nothing_at_the_top_of_a_document() {
    for on in [false, true] {
        for before in ["", "before\n\n"] {
            let mut v = sized(&format!("{before}{}\nafter\n", fenced(AB)), 60, HEIGHT);
            let view = &mut v.view;
            let drawn = body(view);
            cursor_mode(view, on);
            key(view, "/");
            typed(view, "Beta");
            key(view, "enter");
            assert_eq!(node(view, "Alpha"), As::Source, "{on} {before:?}");
            let row = screen_row(view);
            run(view, "search.clear");
            assert_eq!(screen_row(view), row, "{on} {before:?}");
            assert_eq!(body(view), drawn, "{on} {before:?}");
        }
    }
}

/// The cursor on a paragraph, over the opened block and under it: it stays
/// on its line and its row, and the rows between it and the edge of the
/// screen that has no block are the same.
#[test]
fn a_clear_with_the_cursor_elsewhere_leaves_that_where_it_is() {
    for on in [false, true] {
        for (line, row) in [(21, 5), (23, 12), (30, 9), (32, 17), (34, 19)] {
            let what = format!("{line} on row {row}, {on}");
            let mut v = sized(&two(), 60, HEIGHT);
            found(&mut v.view, "Beta");
            put(&mut v, line, row);
            let view = &mut v.view;
            cursor_mode(view, on);
            assert_eq!(node(view, "Alpha"), As::Source, "{what}: the premise");
            let (before, shown) = (body(view), location(view));
            run(view, "search.clear");
            assert_eq!((cursor(view), screen_row(view)), (line, row), "{what}");
            assert_eq!(location(view), shown, "{what}");
            let row = usize::try_from(row).unwrap();
            let same = if line < 25 { 0..=row } else { row..=row };
            assert_eq!(body(view)[same.clone()], before[same], "{what}");
            assert_ne!(node(view, "Alpha"), As::Source, "{what}");
        }
    }
}

/// Neither the clear nor an abort moves a screen that has none of the block
/// on it.
#[test]
fn a_block_above_the_screen_that_is_drawn_again_does_not_move_it() {
    for on in [false, true] {
        for (line, row) in [(63, 2), (63, 11), (75, 19)] {
            let what = format!("{line} on row {row}, {on}");
            let mut v = sized(&two(), 60, HEIGHT);
            found(&mut v.view, "Beta|Delta");
            run(&mut v.view, "search.next");
            put(&mut v, line, row);
            let view = &mut v.view;
            cursor_mode(view, on);
            let before = (body(view), cursor(view), screen_row(view), location(view));
            let top_line = top(view);
            run(view, "search.clear");
            let after = (body(view), cursor(view), screen_row(view), location(view));
            assert_eq!(after, before, "{what}");
            // The two are drawn: there are more rows above.
            assert!(top(view) > top_line, "{what}");
        }
    }
}

/// The first letters lead to the block above, round the end of the document,
/// and the last back to the paragraphs: the screen is the one of the whole
/// line given at once.
#[test]
fn a_block_above_opened_and_closed_while_typing_leaves_no_trace() {
    // `b` is first in the brackets of the first diagram.
    let text = two()
        .replace("paragraph 20\n", "bettered\n")
        .replace("Beta", "bet");
    for on in [false, true] {
        for (line, row) in [(47, 3), (47, 17), (61, 8)] {
            let what = format!("{line} on row {row}, {on}");
            let twins = ["/", "?"].map(|prompt| {
                let mut v = sized(&text, 60, HEIGHT);
                put(&mut v, line, row);
                cursor_mode(&mut v.view, on);
                key(&mut v.view, prompt);
                v
            });
            for mut v in twins {
                let view = &mut v.view;
                typed(view, "bet\\]");
                assert_ne!(node(view, "Alpha"), As::Drawing, "{what}: led to the block");
                for _ in 0..5 {
                    key(view, "backspace");
                }
                typed(view, "bettered");
                let marked = marks(view);
                assert!(marked.iter().any(|(_, m)| m == "bettered"), "{what}");
                let mut once = sized(&text, 60, HEIGHT);
                put(&mut once, line, row);
                cursor_mode(&mut once.view, on);
                find(&mut once.view, "bettered");
                assert_eq!(body(view), body(&mut once.view), "{what}");
                assert_eq!(top(view), top(&mut once.view), "{what}: the rows above");
            }
        }
    }
}

/// A wide table and a wide code block scrolled sideways stay so while a
/// block beside them is opened in the cursor mode, which keeps the scroll,
/// and when it is drawn again.
#[test]
fn rows_scrolled_sideways_stay_where_they_are() {
    let wide: String = (0..30).map(|n| format!("column{n} ")).collect();
    let cells: String = (0..12).map(|n| format!(" column {n} |")).collect();
    let line: String = "---|".repeat(12);
    let text = format!(
        "```\n{wide}\n```\n\n{}\n|{cells}\n|{line}\n|{cells}\n",
        fenced(AB)
    );
    let mut v = sized(&text, 40, 60);
    let view = &mut v.view;
    cursor_mode(view, true);
    ok(view, "view.hscroll", json!({"offset": 12}));
    let beside = |view: &mut EventLoop| -> Vec<String> {
        let rows = body(view).into_iter();
        rows.filter(|row| row.contains("umn")).collect()
    };
    let (before, whole) = (beside(view), body(view));
    assert!(before.len() >= 3, "{whole:#?}");
    find(view, "Alpha");
    assert_eq!(node(view, "Alpha"), As::Source);
    assert_eq!(info(view)["hscroll"], 12);
    assert_eq!(beside(view), before);
    run(view, "search.accept");
    let scrolled = info(view)["hscroll"].clone();
    run(view, "search.clear");
    assert_eq!(info(view)["hscroll"], scrolled);
    ok(view, "view.hscroll", json!({"offset": 12}));
    assert_eq!(body(view), whole);
}
