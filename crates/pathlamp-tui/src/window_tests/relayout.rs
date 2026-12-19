//! The place kept over a new layout of the same text (release 2,
//! relayout-keeps-place), where the tests of the view from outside
//! (`tests/relayout_keeps_place.rs`) do not look: changes one after the
//! other, which must not drift, a view that is not the active one, and
//! what the marks of a large file cost.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::marks::FileMarks;

const NARROW: Size = Size {
    width: 41,
    height: 14,
};

/// Lines of numbered words, which wrap to several rows each.
fn words(lines: usize) -> String {
    (1..=lines)
        .map(|line| {
            let words = (0..40 + line % 7).map(|word| format!("w{line}-{word} "));
            words.collect::<String>() + "\n"
        })
        .collect()
}

/// The area's cursor and top rows, its sideways scroll and the source
/// offsets its cursor row shows.
fn place(view: &mut EventLoop) -> (usize, usize, usize, Range<usize>) {
    let area = view.view_mut().area();
    let source = &area.layout.lines[area.cursor].source;
    (
        area.global_cursor(),
        area.global_top(),
        area.hscroll,
        source.start.offset..source.end.offset,
    )
}

/// The cursor's row on the screen.
fn screen_row(view: &mut EventLoop) -> usize {
    let (cursor, top, ..) = place(view);
    cursor - top
}

fn set(view: &mut EventLoop, name: &str, value: &Value) {
    ok(view, "config.set", json!({"name": name, "value": value}));
}

/// A view of `words` with the cursor on the third row of line 30, in
/// the middle of the screen.
fn on_a_later_row() -> (TempDir, EventLoop) {
    let (dir, path) = temp_file("words.txt", &words(80));
    let (mut view, _) = viewing(&path, NARROW, false);
    let area = view.view_mut().area_mut();
    let first = area.locate(30);
    area.place(first - 3, first + 2);
    (dir, view)
}

/// The marks of the revision the area shows.
fn marks(view: &mut EventLoop) -> FileMarks {
    let area = view.view_mut().area();
    let path = area.path.clone().unwrap();
    FileMarks::changed(&path, area.revision().unwrap(), 2, 2)
}

#[test]
fn options_changed_one_after_the_other_and_back_do_not_drift() {
    let (_dir, mut view) = on_a_later_row();
    let before = (place(&mut view), rows(&mut view));
    let text = before.0.3.start;
    for round in 0..4 {
        for (name, on, off) in [
            ("view.line_numbers", json!(true), json!(false)),
            ("view.wrap", json!(false), json!(true)),
            ("view.line_numbers", json!(true), json!(false)),
        ] {
            set(&mut view, name, &on);
            assert!(place(&mut view).3.contains(&text), "{round}: {name}");
            assert_eq!(screen_row(&mut view), 5, "{round}: {name}");
            set(&mut view, name, &off);
        }
        assert_eq!((place(&mut view), rows(&mut view)), before, "{round}");
    }
}

#[test]
fn several_options_in_one_request_keep_the_place() {
    let (_dir, mut view) = on_a_later_row();
    let before = (place(&mut view), rows(&mut view));
    let request = |numbers: bool, tab: usize, join: bool| {
        move |state: &mut crate::view::ViewState| {
            state.set_join_lines(join);
            state.set_line_numbers(numbers);
            state.set_tab_width(tab);
        }
    };
    request(true, 2, false)(view.view_mut());
    assert_eq!(screen_row(&mut view), 5);
    request(false, 4, true)(view.view_mut());
    assert_eq!((place(&mut view), rows(&mut view)), before);
}

#[test]
fn a_motion_between_two_changes_is_the_place_to_keep() {
    let (_dir, mut view) = on_a_later_row();
    let (cursor, ..) = place(&mut view);
    set(&mut view, "view.line_numbers", &json!(true));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 9}),
    );
    let moved = place(&mut view);
    set(&mut view, "view.line_numbers", &json!(false));
    assert!(place(&mut view).0 > cursor + 5);
    set(&mut view, "view.line_numbers", &json!(true));
    assert_eq!(place(&mut view), moved);
}

#[test]
fn a_view_scrolled_sideways_comes_back_to_its_screen() {
    let (_dir, mut view) = on_a_later_row();
    let wrapped = (place(&mut view), rows(&mut view));
    ok(&mut view, "view.hscroll", json!({"count": 7}));
    let chopped = (place(&mut view), rows(&mut view));
    assert_eq!((screen_row(&mut view), chopped.0.2), (5, 7));
    for (name, on, off) in [
        ("view.line_numbers", json!(true), json!(false)),
        ("view.wrap", json!(false), json!(true)),
    ] {
        set(&mut view, name, &on);
        assert_eq!(place(&mut view).2, 7, "{name}");
        set(&mut view, name, &off);
        assert_eq!((place(&mut view), rows(&mut view)), chopped, "{name}");
    }
    ok(&mut view, "view.hscroll", json!({"count": 9}));
    ok(&mut view, "view.hscroll", json!({"offset": 0}));
    assert_eq!((place(&mut view), rows(&mut view)), wrapped);
}

#[test]
fn the_wrap_command_and_back_shows_the_same_screen() {
    let (_dir, mut view) = on_a_later_row();
    let before = (place(&mut view), rows(&mut view));
    for enabled in [false, true] {
        ok(&mut view, "view.wrap", json!({"enabled": enabled}));
        assert_eq!(screen_row(&mut view), 5, "{enabled}");
    }
    assert_eq!((place(&mut view), rows(&mut view)), before);
}

#[test]
fn the_wrap_command_in_a_code_block_keeps_the_cursor_on_its_row() {
    let code: String = (0..30)
        .map(|n| format!("c{n} {}\n", format!("x{n} ").repeat(30)))
        .collect();
    let (_dir, path) = temp_file("a.md", &format!("before\n\n```\n{code}```\n\nafter\n"));
    let (mut view, _) = viewing(&path, NARROW, false);
    let area = view.view_mut().area_mut();
    let first = area.locate(20);
    area.place(first - 4, first + 1);
    let before = (place(&mut view), rows(&mut view));
    for enabled in [false, true] {
        ok(&mut view, "view.wrap", json!({"enabled": enabled}));
        assert_eq!(cursor_line(&mut view), Some(20), "{enabled}");
        assert_eq!(screen_row(&mut view), 5, "{enabled}");
    }
    assert_eq!((place(&mut view), rows(&mut view)), before);
}

/// The marks of the file in the area arrive while the directory pane
/// has the focus: the area is not the active view then.
#[test]
fn the_area_keeps_its_place_while_the_directory_pane_is_the_active_view() {
    let (_dir, mut view) = on_a_later_row();
    ok(&mut view, "pane.open", json!({"name": "dir"}));
    assert!(view.view_mut().dir_shown(), "the pane is the active view");
    let before = place(&mut view);
    let marks = marks(&mut view);
    view.view_mut().set_area_marks(Some(marks));
    let after = place(&mut view);
    assert!(after.3.contains(&before.3.start), "{before:?} -> {after:?}");
    assert_eq!(after.0 - after.1, before.0 - before.1);
    view.view_mut().set_area_marks(None);
    assert_eq!(place(&mut view), before);
}

/// Marks arrive after every save: they measure and lay out what the
/// screen needs, in a file of many lines and in one long line, wherever
/// the reader is, and measure no further than the cursor.
#[test]
fn marks_that_arrive_lay_out_no_more_than_the_screen_needs() {
    let long = format!("first\n{}\n", "lazy dogs jump ".repeat(400_000));
    for (text, pages, most) in [
        (large_source(), 30, 4 * window_bound(SIZE.height)),
        (long, 400, 16),
    ] {
        let (_dir, path) = temp_file("large.txt", &text);
        let (mut view, runs) = viewing(&path, SIZE, false);
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "page", "count": pages}),
        );
        let before = place(&mut view);
        let measured = Arc::new(AtomicUsize::new(0));
        let told = Arc::clone(&measured);
        view.view_mut().area_mut().measure_probe = Some(Arc::new(move |run| {
            told.fetch_add(run.len(), Ordering::Relaxed);
        }));
        let at = path.to_str().unwrap().to_owned();
        ok(&mut view, "doc.reload", json!({"path": at}));
        let down = view.view_mut().area().window.end;
        let marks = marks(&mut view);
        for marks in [Some(marks), None] {
            measured.store(0, Ordering::Relaxed);
            runs.take();
            view.view_mut().set_area_marks(marks);
            let (measured, laid_out) = (measured.load(Ordering::Relaxed), laid_out(&runs));
            assert!(measured <= down + 128, "{measured} measured, {down} down");
            assert!(laid_out <= most, "{laid_out} laid out, {most} at most");
        }
        assert_eq!(place(&mut view), before);
    }
}

/// Each size the terminal goes through while it is dragged is a new
/// layout: the place is the one before the first.
#[test]
fn resizes_one_after_the_other_do_not_drift() {
    let (_dir, mut view) = on_a_later_row();
    let before = (place(&mut view), rows(&mut view));
    for width in (20..=90).chain((20..90).rev()).step_by(3) {
        view.view_mut().attach(Size { width, ..NARROW });
        let after = place(&mut view);
        assert!(
            after.3.contains(&before.0.3.start),
            "{width}: {before:?} -> {after:?}"
        );
        assert_eq!(screen_row(&mut view), 5, "{width}");
    }
    view.view_mut().attach(NARROW);
    assert_eq!((place(&mut view), rows(&mut view)), before);
}

#[test]
fn a_pane_opened_and_closed_shows_the_same_screen() {
    let (_dir, mut view) = on_a_later_row();
    let before = (place(&mut view), rows(&mut view));
    ok(
        &mut view,
        "pane.open",
        json!({"name": "toc", "focus": false}),
    );
    assert!(place(&mut view).3.contains(&before.0.3.start));
    assert_eq!(screen_row(&mut view), 5);
    ok(&mut view, "pane.close", json!({"name": "toc"}));
    assert_eq!((place(&mut view), rows(&mut view)), before);
}
