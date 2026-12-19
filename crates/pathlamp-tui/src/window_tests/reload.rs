//! What a reload measures and lays out of a long last line (release 2,
//! reload-place-regressions): the pieces down to the rows it shows, not
//! the line to its end.
//!
//! And the row it puts the cursor on (reload-place-markdown) after a jump
//! to a line that shows nothing, and when the text or the width changed.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// A short line and a last line of `bytes` bytes.
fn long_last_line(bytes: usize) -> String {
    let pattern = "the quick brown fox jumps over the lazy dog, 0123456789; ";
    format!("first\n{}\n", pattern.repeat(bytes / pattern.len() + 1))
}

/// The last line's length: 512 pieces of 16 KiB.
const LINE: usize = 8 * 1024 * 1024;

/// Reloads the file at `path`: the pieces measured and laid out by it.
fn reload(view: &mut EventLoop, runs: &Runs, path: &Path) -> (usize, usize) {
    let measured = Arc::new(AtomicUsize::new(0));
    let told = Arc::clone(&measured);
    view.view_mut().area_mut().measure_probe = Some(Arc::new(move |run| {
        told.fetch_add(run.len(), Ordering::Relaxed);
    }));
    runs.take();
    ok(view, "doc.reload", json!({"path": path.to_str().unwrap()}));
    (measured.load(Ordering::Relaxed), laid_out(runs))
}

/// The cursor's and the top layout line.
fn place(view: &mut EventLoop) -> (usize, usize) {
    let area = view.view_mut().area();
    (area.global_cursor(), area.global_top())
}

#[test]
fn a_reload_at_the_start_of_a_long_last_line_measures_no_more_than_the_screen_needs() {
    let (_dir, path) = temp_file("long.txt", &long_last_line(LINE));
    let (mut view, runs) = viewing(&path, SIZE, false);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 2}),
    );
    let before = place(&mut view);
    let pieces = view.view_mut().area().blocks;
    let (measured, laid_out) = reload(&mut view, &runs, &path);
    assert_eq!(place(&mut view), before);
    assert!(measured <= 8, "{measured} of {pieces} pieces measured");
    assert!(laid_out <= 8, "{laid_out} of {pieces} pieces laid out");
}

#[test]
fn a_reload_far_down_a_long_last_line_measures_no_further_than_the_cursor() {
    let (_dir, path) = temp_file("long.txt", &long_last_line(LINE));
    let (mut view, runs) = viewing(&path, SIZE, false);
    for count in [400, -1] {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "page", "count": count}),
        );
    }
    let before = place(&mut view);
    let pieces = view.view_mut().area().blocks;
    let down = view.view_mut().area().window.end;
    assert!(down < pieces / 4, "piece {down} of {pieces}");
    let (measured, laid_out) = reload(&mut view, &runs, &path);
    assert_eq!(place(&mut view), before);
    assert!(
        measured <= down + 8,
        "{measured} of {pieces} pieces measured, the window ends at {down}"
    );
    assert!(laid_out <= 12, "{laid_out} of {pieces} pieces laid out");
}

/// The line the cursor is on is shorter after the reload than the row
/// the cursor was on: it goes to the line's last row, also when the
/// line is the last, or was far longer than the screen.
#[test]
fn a_reload_to_a_shorter_line_puts_the_cursor_on_its_last_row() {
    let text = |words: usize, tail: &str| format!("first\n{}\n{tail}", "word ".repeat(words));
    for (words, left) in [(400, 40), (400, 1), (60_000, 40), (60_000, 30_000)] {
        for tail in ["", "third\nfourth\n"] {
            let (_dir, path) = temp_file("shorter.txt", &text(words, tail));
            let (mut view, _) = viewing(&path, SIZE, false);
            ok(&mut view, "view.cursor", json!({"line": 2}));
            ok(
                &mut view,
                "nav.goto",
                json!({"path": path.to_str().unwrap(), "line": 2, "col": words * 5 - 2}),
            );
            let before = place(&mut view);
            std::fs::write(&path, text(left, tail)).unwrap();
            ok(
                &mut view,
                "doc.reload",
                json!({"path": path.to_str().unwrap()}),
            );
            let after = place(&mut view).0;
            let what = format!("{words} words, then {left}, before {tail:?}, from {before:?}");
            assert!(after < before.0, "{what}");
            let lines = view.view_mut().area_mut().lines_upto(usize::MAX);
            assert_eq!(after, lines - 1 - tail.lines().count(), "{what}");
        }
    }
}

/// The narrow client of the tests of markdown: 40 columns, 12 rows.
const NARROW: Size = Size {
    width: 40,
    height: 12,
};

/// The cursor's source line, its row on the screen and that row's text.
fn cursor_on_screen(view: &mut EventLoop) -> (Option<u64>, usize, String) {
    let (cursor, top) = place(view);
    let row = cursor - top;
    (cursor_line(view), row, rows(view)[row + 1].clone())
}

/// Writes `text` to the file at `path` and reloads it.
fn change(view: &mut EventLoop, path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    ok(view, "doc.reload", json!({"path": path.to_str().unwrap()}));
}

/// Scrolls down from the top, the cursor with it, until the cursor's row
/// holds `text`.
fn cursor_to(view: &mut EventLoop, text: &str) {
    for _ in 0..200 {
        if cursor_on_screen(view).2.contains(text) {
            return;
        }
        feed(view, "j");
    }
    panic!("no row holds {text:?}: {:#?}", rows(view));
}

/// A jump may go to a line that starts no row and shows nothing (a blank
/// line, a table's delimiter line): the cursor is then on the row of
/// another line, and stays there.
#[test]
fn a_reload_after_a_jump_to_any_line_moves_nothing() {
    for name in ["gfm.md", "blocks.md", "nested-lists.md"] {
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/markdown");
        let text = std::fs::read_to_string(Path::new(fixture).join(name)).unwrap();
        let (_dir, path) = temp_file(name, &text);
        let at = path.to_str().unwrap();
        for line in 1..=text.lines().count() {
            for column in [false, true] {
                let (mut view, _) = viewing(&path, NARROW, false);
                ok(&mut view, "nav.goto", json!({"path": at, "line": line}));
                if column {
                    ok(&mut view, "view.column", json!({"enabled": true}));
                }
                let before = (place(&mut view), cursor_line(&mut view));
                for reloads in 1..=2 {
                    change(&mut view, &path, &text);
                    let after = (place(&mut view), cursor_line(&mut view));
                    let what = format!("{name}:{line}, column {column}, {reloads} reloads");
                    assert_eq!(after, before, "{what}");
                }
            }
        }
    }
}

/// Lines inserted above that make the line numbers a column wider wrap a
/// long line at other places: the cursor is on the row of its text, not
/// on the row as many rows down.
#[test]
fn a_reload_that_changes_the_width_keeps_the_cursor_on_its_text() {
    let words: String = (0..1500).map(|n| format!("w{n:04} ")).collect();
    let text = format!("{}{words}\nlast\n", "short\n".repeat(90));
    let (_dir, path) = temp_file("numbers.txt", &text);
    let (mut view, _) = viewing(&path, NARROW, true);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 91}),
    );
    cursor_to(&mut view, "w0500");
    let (_, row, _) = cursor_on_screen(&mut view);
    change(&mut view, &path, &format!("{}{text}", "new\n".repeat(20)));
    let (line, after, shown) = cursor_on_screen(&mut view);
    assert_eq!((line, after), (Some(111), row));
    assert!(shown.contains("w0500"), "{shown}");
}

/// A joined paragraph between two others and a table, `second` the
/// paragraph's second line, which starts in the middle of a row.
fn joined_with(above: &str, second: &str) -> String {
    let third = "cc ".repeat(30);
    format!(
        "{above}\n\nfirst {}\n{second}\nthird {third}\n\nlast\n",
        "aa ".repeat(8)
    )
}

#[test]
fn a_block_above_that_changes_height_leaves_the_cursor_on_its_row() {
    let second = format!("second {}END", "bb ".repeat(40));
    let table = "| a | b |\n|---|---|\n| 1 | 2 |";
    let (_dir, path) = temp_file("a.md", &joined_with(table, &second));
    let (mut view, _) = viewing(&path, NARROW, false);
    cursor_to(&mut view, "END");
    let before = cursor_on_screen(&mut view);
    let taller = format!("{table}\n| 3 | {} |\n| 5 | 6 |", "cell ".repeat(40));
    change(&mut view, &path, &joined_with(&taller, &second));
    let after = cursor_on_screen(&mut view);
    assert_eq!(after, (before.0.map(|line| line + 2), before.1, before.2));
}

#[test]
fn a_joined_line_that_is_changed_shortened_or_removed_keeps_the_cursor_on_it() {
    let second = format!("second {}END", "bb ".repeat(40));
    let (_dir, path) = temp_file("a.md", &joined_with("above", &second));
    let (mut view, _) = viewing(&path, NARROW, false);
    cursor_to(&mut view, "END");
    let (line, row, _) = cursor_on_screen(&mut view);
    // A letter more near its start, then a short line that ends in the
    // row it starts in, then a paragraph without it.
    change(
        &mut view,
        &path,
        &joined_with("above", &second.replace("second", "seconds")),
    );
    let after = cursor_on_screen(&mut view);
    assert_eq!((after.0, after.1), (line, row), "changed");
    assert!(after.2.contains("END"), "changed: {}", after.2);
    change(&mut view, &path, &joined_with("above", "second"));
    let after = cursor_on_screen(&mut view);
    assert!(after.2.contains("second"), "shortened: {}", after.2);
    change(&mut view, &path, "above\n\nfirst\n\nlast\n");
    assert!(cursor_line(&mut view) >= Some(3), "removed");
}

/// The blank row above a block is found again from the block, and is
/// never a row of the block before.
#[test]
fn an_empty_row_above_a_heading_stays_above_the_block_in_its_place() {
    let text = "Intro.\n\n\n## Title\n\nclosing\n";
    let (_dir, path) = temp_file("a.md", text);
    for presses in ["j", "j j"] {
        let (mut view, _) = viewing(&path, NARROW, false);
        ok(&mut view, "view.column", json!({"enabled": true}));
        feed(&mut view, presses);
        let before = place(&mut view);
        assert_eq!(cursor_on_screen(&mut view).2.trim(), "", "{presses}");
        change(&mut view, &path, &format!("new\n\n{text}"));
        let after = place(&mut view);
        assert_eq!(after, (before.0 + 2, before.1), "{presses}");
        change(&mut view, &path, "Intro.\nTitle\n");
        let (_, _, shown) = cursor_on_screen(&mut view);
        assert!(!shown.trim().is_empty(), "{presses}: {shown}");
        std::fs::write(&path, text).unwrap();
    }
}
