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

/// The marks of the text the area shows.
fn marks(view: &mut EventLoop) -> FileMarks {
    let area = view.view_mut().area();
    let path = area.path.clone().unwrap();
    FileMarks::changed(&path, area.edition().unwrap(), 2, 2)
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

/// Everything of the place a change and back must leave as it was.
type Whole = (
    (usize, usize, usize, Range<usize>),
    Option<crate::column::Place>,
    Option<usize>,
    Vec<String>,
);

fn whole(view: &mut EventLoop) -> Whole {
    let area = view.view_mut().area();
    let (character, line) = (area.column_place(), area.cursor_source_line());
    (place(view), character, line, rows(view))
}

/// Every option and back, marks and back, a resize and back, at places
/// down each fixture, with the column cursor on and off.
#[test]
fn a_change_and_back_at_any_place_of_the_fixtures_shows_the_same_screen() {
    let mut problems = vec![];
    let fixtures = [
        "markdown/blocks.md",
        "markdown/gfm.md",
        "markdown/nested-lists.md",
        "markdown/wide-tables.md",
        "data/short-log.jsonl",
        "data/api-answer.json",
        "text/cjk.txt",
        "text/prose.txt",
        "code/nested.py",
    ];
    for name in fixtures {
        let fixture = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures")).join(name);
        let text = std::fs::read_to_string(fixture).unwrap();
        let (_dir, path) = temp_file(name.split_once('/').unwrap().1, &text);
        for column in [false, true] {
            let (mut view, _) = viewing(&path, NARROW, false);
            ok(&mut view, "view.column", json!({"enabled": column}));
            for step in 0..8 {
                ok(
                    &mut view,
                    "view.scroll",
                    json!({"unit": "line", "count": 3 + step * 4}),
                );
                for change in 0..8 {
                    let before = whole(&mut view);
                    let marks = marks(&mut view);
                    let state = view.view_mut();
                    match change {
                        0 => state.set_line_numbers(true),
                        1 => state.set_join_lines(false),
                        2 => state.set_tab_width(7),
                        3 => state.set_wrap_lines(false),
                        4 => state.set_code_line_numbers(true),
                        5 => state.set_area_marks(Some(marks)),
                        6 => state.attach(Size {
                            width: 63,
                            ..NARROW
                        }),
                        _ => {
                            state.scroll_sideways(3);
                        }
                    }
                    let area = view.view_mut().area();
                    let line = area.cursor_source_line();
                    let character = area.column_place();
                    let what = format!("{name} column {column} step {step} change {change}");
                    let offsets = |place: Option<crate::column::Place>| place.map(|p| p.offset);
                    if line != before.2 || offsets(character) != offsets(before.1) {
                        problems.push(format!(
                            "{what}: {:?} {:?} -> {line:?} {character:?}",
                            before.2, before.1
                        ));
                    }
                    let state = view.view_mut();
                    state.scroll_sideways(0);
                    state.set_line_numbers(false);
                    state.set_join_lines(true);
                    state.set_tab_width(4);
                    state.set_wrap_lines(true);
                    state.set_code_line_numbers(false);
                    state.set_area_marks(None);
                    state.attach(NARROW);
                    let after = whole(&mut view);
                    if after != before {
                        problems.push(format!("{what} and back: {before:?} -> {after:?}"));
                    }
                }
            }
        }
    }
    let count = problems.len();
    assert!(
        problems.is_empty(),
        "{count}: {:#?}",
        &problems[..count.min(12)]
    );
}

/// Whether formatting jobs may make their plans now.
type Gate = Arc<(Mutex<bool>, std::sync::Condvar)>;

fn set_gate(gate: &Gate, open: bool) {
    *gate.0.lock().unwrap() = open;
    gate.1.notify_all();
}

/// Turns the loop until the view shows the rows of the plan.
fn wait_formatted(view: &mut EventLoop) {
    let started = std::time::Instant::now();
    while view.view_mut().area().options.format.is_none() {
        assert!(started.elapsed().as_secs() < 60, "no plan was shown");
        ok(view, "job.list", json!({}));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// The marks of the revision shown arrive, as at the end of their job.
fn marks_arrive(view: &mut EventLoop) {
    let area = view.view_mut().area();
    let (path, edition) = (area.path.clone(), area.edition());
    let data = json!({
        "command": "git.marks",
        "state": "done",
        "result": {
            "path": path,
            "revision": edition.map(|edition| edition.revision),
            "marks": [{"start": 2, "end": 900, "kind": "changed"}],
        },
    });
    view.view_mut().change_marks.take(&data, edition);
    ok(view, "rpc.ping", json!({}));
    assert_eq!(view.view_mut().area().mark_width, 2);
}

/// A JSON file that needs a job, shown formatted and with its marks, the
/// cursor on a later row of a record that wraps; reloaded, and the job
/// held at the gate. What the view was before the reload.
fn reloaded_with_the_job_held() -> (TempDir, EventLoop, Gate, Whole) {
    let records: Vec<String> = (0..2500)
        .map(|n| {
            let words: String = (0..12).map(|word| format!("w{n}-{word} ")).collect();
            format!("{{\"seq\":{n},\"words\":\"{words}\"}}")
        })
        .collect();
    let text = format!("[\n{}\n]\n", records.join(",\n"));
    assert!(text.len() > 256 * 1024, "the file needs a job");
    let (dir, path) = temp_file("big.json", &text);
    let (mut view, _) = viewing(&path, NARROW, false);
    let gate = Gate::new((Mutex::new(true), std::sync::Condvar::new()));
    let held = Arc::clone(&gate);
    view.session_mut().hold_formatting(move || {
        let open = held.0.lock().unwrap();
        drop(held.1.wait_while(open, |open| !*open).unwrap());
    });
    ok(&mut view, "view.format", json!({"enabled": true}));
    wait_formatted(&mut view);
    marks_arrive(&mut view);
    let area = view.view_mut().area_mut();
    let first = area.locate(800);
    area.place(first - 2, first + 4);
    let before = whole(&mut view);
    set_gate(&gate, false);
    let at = path.to_str().unwrap().to_owned();
    ok(&mut view, "doc.reload", json!({"path": at}));
    read_whole(&mut view);
    assert!(view.view_mut().area().format_pending.is_some());
    (dir, view, gate, before)
}

#[test]
fn marks_and_the_plan_that_end_in_either_order_show_the_same_screen() {
    for marks_first in [true, false] {
        let (_dir, mut view, gate, before) = reloaded_with_the_job_held();
        if marks_first {
            marks_arrive(&mut view);
        }
        set_gate(&gate, true);
        wait_formatted(&mut view);
        if !marks_first {
            marks_arrive(&mut view);
        }
        assert_eq!(whole(&mut view), before, "marks first: {marks_first}");
    }
}

#[test]
fn a_motion_before_the_marks_and_the_plan_is_the_place_they_keep() {
    for marks_first in [true, false] {
        let (_dir, mut view, gate, before) = reloaded_with_the_job_held();
        let step = json!({"unit": "page", "count": 3});
        ok(&mut view, "view.scroll", step);
        let text = place(&mut view).3.start;
        let row = screen_row(&mut view);
        assert!(text > before.0.3.end, "the reader moved");
        if marks_first {
            marks_arrive(&mut view);
        }
        set_gate(&gate, true);
        wait_formatted(&mut view);
        if !marks_first {
            marks_arrive(&mut view);
        }
        let after = place(&mut view);
        assert!(after.3.contains(&text), "{marks_first}: {text}, {after:?}");
        assert_eq!(screen_row(&mut view), row, "{marks_first}");
    }
}

#[test]
fn resizes_while_the_job_runs_and_back_show_the_same_screen() {
    let (_dir, mut view, gate, before) = reloaded_with_the_job_held();
    for width in [30, 55, 24, 80] {
        view.view_mut().attach(Size { width, ..NARROW });
        ok(&mut view, "rpc.ping", json!({}));
        assert!(place(&mut view).3.contains(&before.0.3.start), "{width}");
    }
    view.view_mut().attach(NARROW);
    set_gate(&gate, true);
    wait_formatted(&mut view);
    marks_arrive(&mut view);
    assert_eq!(whole(&mut view), before);
}

/// Asked for by the reader, the rows start at the left edge; a job that
/// ends after a reload leaves the scroll alone, also when the reader has
/// moved meanwhile.
#[test]
fn only_a_format_the_reader_asks_for_goes_back_to_the_left_edge() {
    let (_dir, mut view, gate, _) = reloaded_with_the_job_held();
    ok(&mut view, "view.hscroll", json!({"offset": 4}));
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    set_gate(&gate, true);
    wait_formatted(&mut view);
    assert_eq!(place(&mut view).2, 4);
    for enabled in [false, true] {
        ok(&mut view, "view.hscroll", json!({"offset": 4}));
        ok(&mut view, "view.format", json!({"enabled": enabled}));
        assert_eq!(place(&mut view).2, 0, "{enabled}");
        if enabled {
            wait_formatted(&mut view);
        }
        assert_eq!(place(&mut view).2, 0, "{enabled}");
    }
}

/// A reload that changes the line itself puts the cursor on another row
/// of it: a later layout and back keeps that row, not the one counted in
/// the text before. With the column cursor, and without.
#[test]
fn a_layout_changed_and_back_after_a_reload_of_the_line_keeps_its_row() {
    for column in [true, false] {
        for first in [false, true] {
            let text: String = (1..=60)
                .map(|line| format!("long {line} {}\n", "alpha beta gamma delta ".repeat(5)))
                .collect();
            let (_dir, path) = temp_file("long.txt", &text);
            let (mut view, _) = viewing(&path, NARROW, false);
            set(&mut view, "view.line_numbers", &json!(first));
            ok(&mut view, "view.column", json!({"enabled": true}));
            ok(&mut view, "view.cursor", json!({"line": 30, "col": 101}));
            ok(&mut view, "view.column", json!({"enabled": column}));
            set(&mut view, "view.line_numbers", &json!(false));
            std::fs::write(&path, text.replace("gamma", "gam")).unwrap();
            ok(&mut view, "doc.reload", json!({"path": path}));
            let reloaded = (place(&mut view), rows(&mut view));
            for _ in 0..2 {
                set(&mut view, "view.line_numbers", &json!(true));
                set(&mut view, "view.line_numbers", &json!(false));
            }
            let now = (place(&mut view), rows(&mut view));
            assert_eq!(now, reloaded, "column {column}, numbers first {first}");
        }
    }
}

/// A pane that opens ends the cursor mode, and a reload then knows the
/// line only. The place is still the text in the line the reader was on,
/// not the start of the row it was shown on: the rows of the pane's width
/// break elsewhere.
#[test]
fn a_reload_beside_a_pane_keeps_the_text_the_reader_was_on_in_the_line() {
    let text: String = (1..=60)
        .map(|line| match line % 3 {
            0 => format!("long {line} {}\n", "alpha beta gamma delta ".repeat(5)),
            _ => format!("short {line}\n"),
        })
        .collect();
    let (_dir, path) = temp_file("long.txt", &text);
    let size = Size {
        width: 40,
        height: 12,
    };
    let (mut view, _) = viewing(&path, size, false);
    for col in [78, 82, 118] {
        ok(&mut view, "view.column", json!({"enabled": true}));
        ok(&mut view, "view.cursor", json!({"line": 30, "col": col}));
        let before = place(&mut view);
        ok(&mut view, "pane.toggle", json!({"name": "history"}));
        let old = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, old + "last line\n").unwrap();
        ok(&mut view, "doc.reload", json!({"path": path}));
        ok(&mut view, "pane.toggle", json!({"name": "history"}));
        assert_eq!(place(&mut view), before, "column {col}");
    }
}

/// A reload that leaves the line fewer rows than the one the cursor was
/// on: the row it goes to, here a blank line, is the place, not the row
/// counted in the text before.
#[test]
fn a_reload_that_leaves_the_line_fewer_rows_keeps_the_row_it_goes_to() {
    let text = "alpha 1 beta gamma\ndelta epsilon zeta eta theta see src/a1.rs\n\
                iota kappa\n\n- item 1 with **bold** words that go on for a while\n";
    let (_dir, path) = temp_file("a.md", text);
    let size = Size {
        width: 25,
        height: 7,
    };
    let (mut view, _) = viewing(&path, size, false);
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(&mut view, "view.cursor", json!({"line": 2, "col": 30}));
    let left: String = text.split_inclusive('\n').skip(2).collect();
    std::fs::write(&path, left).unwrap();
    ok(&mut view, "doc.reload", json!({"path": path}));
    let reloaded = place(&mut view);
    assert!(reloaded.3.is_empty(), "the blank line: {reloaded:?}");
    // A paragraph wraps whatever the option says.
    for wrap in [false, true] {
        set(&mut view, "view.wrap", &json!(wrap));
        assert_eq!(place(&mut view), reloaded, "wrap {wrap}");
    }
}
