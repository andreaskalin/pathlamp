//! A selection across the large document costs two windows, not the
//! file: started at line 10 and extended by `view.goto target=line
//! value=99990`, it yanks the text between its two offsets, with at most
//! two windows' worth of blocks laid out in total, and the part of it on
//! the screen is painted as today's view paints it.
//!
//! Today's view, with the column cursor on line 10's first character
//! (where `sel.start` turns it on) and a line jump taking it to the first
//! character of line 99990, selects from the first character of line 10
//! to the first character of line 99990, both included (`sel.get`'s end
//! is the offset after that character). On the screen, which shows lines
//! 99979 to 100000 then, the cells of each line's text are reversed up to
//! line 99990, of which only the first cell is, and none below.

use serde_json::json;

use super::{
    EventLoop, SIZE, Viewing, assert_bounded, copied, laid_out, large, large_text, line_start, ok,
    text_of, viewing, window_bound,
};

/// Each document row of the screen, as a mask of its cells: `S` for a
/// cell drawn reversed (the selection's style, and the column cursor's),
/// `.` for any other.
fn masks(view: &mut EventLoop) -> Vec<String> {
    view.draw().unwrap();
    (1..SIZE.height - 1)
        .map(|y| {
            (0..SIZE.width)
                .map(|x| {
                    let style = view.front_end().style_at(x, y).unwrap();
                    if style.reverse { 'S' } else { '.' }
                })
                .collect()
        })
        .collect()
}

/// A row's mask with its first `cells` cells reversed.
fn mask(cells: usize) -> String {
    (0..usize::from(SIZE.width))
        .map(|x| if x < cells { 'S' } else { '.' })
        .collect()
}

#[test]
fn a_selection_from_line_10_to_line_99990_yanks_its_text_with_two_windows_laid_out() {
    let (_tmp, large_path) = large();
    let (mut view, runs) = viewing(&large_path, SIZE, false);
    let mut total = laid_out(&runs);
    let mut step = |view: &mut EventLoop, what: &str| {
        assert_bounded(view, SIZE.height, what);
        total += laid_out(&runs);
        assert!(
            total <= 2 * window_bound(SIZE.height),
            "{what}: {total} blocks laid out, at most two windows' worth ({}) allowed",
            2 * window_bound(SIZE.height)
        );
    };
    step(&mut view, "the first frame");

    ok(&mut view, "view.cursor", json!({"line": 10}));
    step(&mut view, "view.cursor line=10");
    ok(&mut view, "sel.start", json!({"mode": "char"}));
    step(&mut view, "sel.start mode=char");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 99_990}),
    );
    step(&mut view, "view.goto target=line value=99990");

    let (start, end) = (line_start(10), line_start(99_990) + 1);
    let got = ok(&mut view, "sel.get", json!({}));
    assert_eq!(got["range"]["start"]["offset"], json!(start), "sel.get");
    assert_eq!(got["range"]["end"]["offset"], json!(end), "sel.get");
    let want = large_text(start, end);
    assert!(
        got["text"].as_str() == Some(want.as_str()),
        "sel.get's text is the source between the two offsets"
    );
    step(&mut view, "sel.get");

    let shown = masks(&mut view);
    for (row, line) in (99_979..=100_000).enumerate() {
        let cells = match line {
            ..99_990 => text_of(line).len(),
            99_990 => 1,
            _ => 0,
        };
        assert_eq!(
            shown[row],
            mask(cells),
            "row {row}, line {line}: the selection is painted as before"
        );
    }
    step(&mut view, "drawn");

    let _ = copied();
    ok(&mut view, "sel.yank", json!({"target": "selection"}));
    let yanked = copied();
    assert_eq!(yanked.len(), 1, "one copy");
    assert!(
        yanked[0] == want,
        "the yank copies the text between the two offsets: {} bytes, {} wanted",
        yanked[0].len(),
        want.len()
    );
    step(&mut view, "sel.yank target=selection");
}

/// Where the wheel leaves a selection does not matter for what is laid out:
/// scrolling on far from it, a new layout there and the way back cost what
/// they cost without one, and a jump.
#[test]
fn far_from_the_selection_the_wheel_lays_out_what_it_does_without_one() {
    let (_tmp, large_path) = large();
    let far = json!({ "unit": "page", "count": 3000, "keep_selection": true });
    let mut costs = Vec::new();
    for select in [None, Some("line"), Some("char")] {
        let (mut view, runs) = viewing(&large_path, SIZE, false);
        ok(&mut view, "view.cursor", json!({ "line": 10 }));
        if let Some(mode) = select {
            ok(&mut view, "sel.start", json!({ "mode": mode }));
        }
        laid_out(&runs);
        ok(&mut view, "view.scroll", far.clone());
        let scrolled = laid_out(&runs);
        ok(
            &mut view,
            "view.resize",
            json!({ "width": 70, "height": 24 }),
        );
        view.draw().unwrap();
        let resized = laid_out(&runs);
        ok(
            &mut view,
            "view.scroll",
            json!({ "unit": "line", "count": 1, "keep_selection": true }),
        );
        let window = view.view_mut().area().window();
        assert!(window.len() <= window_bound(SIZE.height), "{window:?}");
        let ticked = laid_out(&runs);
        ok(&mut view, "view.cursor", json!({ "line": 11 }));
        let back = laid_out(&runs);
        costs.push([scrolled, resized, ticked, back]);
    }
    let plain = costs[0];
    for (what, cost) in ["line", "char"].iter().zip(&costs[1..]) {
        for (step, (cost, plain)) in cost.iter().zip(plain).enumerate() {
            assert!(
                *cost <= plain + window_bound(SIZE.height),
                "{what}: step {step} of {costs:?}"
            );
        }
    }
}
