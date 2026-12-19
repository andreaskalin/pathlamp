//! What a reload measures and lays out of a long last line (release 2,
//! reload-place-regressions): the pieces down to the rows it shows, not
//! the line to its end.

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
