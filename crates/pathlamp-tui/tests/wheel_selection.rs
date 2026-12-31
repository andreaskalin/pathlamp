//! The wheel scrolls the text and leaves the selection: what is marked stays
//! marked, whether it is on the screen or not.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
/// Ten rows of document between the breadcrumbs and the status line.
const HEIGHT: u16 = 12;

/// 120 lines, `line 001 alpha` and on.
fn text() -> String {
    (1..=120)
        .map(|line| format!("line {line:03} alpha\n"))
        .collect()
}

fn viewer() -> (EventLoop, TempDir) {
    selecting(&text(), "log.txt", WIDTH, HEIGHT)
}

/// The rows of the document area as text.
fn document_rows(view: &mut EventLoop) -> Vec<String> {
    let mut rows = screen(view);
    rows.remove(0);
    rows.pop();
    rows
}

fn sel_get(view: &mut EventLoop) -> Value {
    ok(view, "sel.get", json!({}))
}

fn cursor(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

fn top(view: &mut EventLoop) -> u64 {
    info(view)["top"].as_u64().unwrap()
}

fn ticks(view: &mut EventLoop, down: bool, count: usize) {
    for _ in 0..count {
        wheel(view, down, 10, 5);
    }
}

// Far enough from the top that a wheel tick scrolls at once: the cursor of a
// view without a selection is inside the scroll margin.
fn by_lines(view: &mut EventLoop) {
    ok(view, "view.cursor", json!({ "line": 5 }));
    ok(view, "sel.start", json!({ "mode": "line" }));
    ok(view, "view.cursor", json!({ "line": 6 }));
}

fn by_characters(view: &mut EventLoop) {
    ok(view, "view.cursor", json!({ "line": 5, "col": 1 }));
    ok(view, "sel.start", json!({ "mode": "char" }));
    ok(view, "view.cursor", json!({ "line": 5, "col": 4 }));
}

fn by_drag(view: &mut EventLoop) {
    let from = cell_of(view, "003", 0);
    let to = cell_of(view, "004", 2);
    drag(view, from, to);
}

type Way = (&'static str, fn(&mut EventLoop));

const WAYS: [Way; 3] = [("V", by_lines), ("v", by_characters), ("drag", by_drag)];

#[test]
fn the_wheel_scrolls_the_text_and_leaves_the_selection() {
    for (name, select) in WAYS {
        let (mut view, _dir) = viewer();
        let (mut twin, _twin_dir) = viewer();
        select(&mut view);
        let marked = sel_get(&mut view);
        ok(&mut twin, "view.cursor", json!({ "line": 6 }));

        // Up as far as down, to the first line and no further: there the
        // cursor of a view without a selection takes ticks for itself.
        for (down, count) in [(true, 40), (false, 40), (true, 3)] {
            for tick in 0..count {
                ticks(&mut view, down, 1);
                ticks(&mut twin, down, 1);

                assert_eq!(sel_get(&mut view), marked, "{name} {down} {tick}");
                assert_eq!(top(&mut view), top(&mut twin), "{name} {down} {tick}");
                assert_eq!(
                    document_rows(&mut view),
                    document_rows(&mut twin),
                    "{name} {down} {tick}"
                );
            }
        }
    }
}

#[test]
fn the_cursor_of_the_mode_stays_at_its_place_in_the_text() {
    for (name, select) in &WAYS[..2] {
        let (mut view, _dir) = viewer();
        select(&mut view);
        let at = cursor(&mut view);

        ticks(&mut view, true, 40);

        assert_eq!(cursor(&mut view), at, "{name}");
        assert_eq!(info(&mut view)["cursor"], at["line"], "{name}");
        // Nothing of it is drawn on the screen it has left.
        assert_eq!(highlight(&view, WIDTH, HEIGHT), [], "{name}");

        ticks(&mut view, false, 40);

        assert_eq!(cursor(&mut view), at, "{name}");
        assert_ne!(highlight(&view, WIDTH, HEIGHT), [], "{name}");
    }
}

#[test]
fn j_moves_one_row_from_where_the_cursor_was_and_shows_it() {
    for (name, select) in &WAYS[..2] {
        let (mut view, _dir) = viewer();
        let (mut twin, _twin_dir) = viewer();
        select(&mut view);
        select(&mut twin);

        ticks(&mut view, true, 40);
        key(&mut view, "j");
        key(&mut twin, "j");

        assert_eq!(cursor(&mut view), cursor(&mut twin), "{name}");
        assert_eq!(sel_get(&mut view), sel_get(&mut twin), "{name}");
        let shown = format!("line {:03}", cursor(&mut view)["line"].as_u64().unwrap());
        assert!(
            document_rows(&mut view)
                .iter()
                .any(|row| row.contains(&shown)),
            "{name}: {:#?}",
            screen(&mut view)
        );
    }
}

#[test]
fn y_copies_what_was_marked_though_it_is_off_the_screen() {
    for (name, select) in WAYS {
        let (mut view, _dir) = viewer();
        let (mut twin, _twin_dir) = viewer();
        select(&mut twin);
        key(&mut twin, "y");
        let marked = copied();
        assert_eq!(marked.len(), 1, "{name}");

        select(&mut view);
        ticks(&mut view, true, 40);
        key(&mut view, "y");

        // The list of copies is the two viewers'.
        assert_eq!(copied(), [marked[0].clone(), marked[0].clone()], "{name}");
    }
}

#[test]
fn a_selection_in_the_record_view_is_left_too() {
    let mut table = String::from("| name | age |\n|---|---|\n");
    table.extend((0..30).map(|row| format!("| n{row:02} | {row} |\n")));
    let (mut view, _dir) = selecting(&table, "t.md", WIDTH, HEIGHT);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    ok(&mut view, "view.record", json!({ "enabled": true }));
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    let marked = sel_get(&mut view);
    let shown = screen(&mut view);

    ticks(&mut view, true, 3);

    assert_eq!(sel_get(&mut view), marked);
    assert_eq!(screen(&mut view), shown);
}

/// The cursor line is one of the lines shown.
fn cursor_is_shown(view: &mut EventLoop) -> bool {
    let shown = format!("line {:03}", cursor(view)["line"].as_u64().unwrap());
    document_rows(view).iter().any(|row| row.contains(&shown))
}

#[test]
fn keys_that_scroll_go_on_from_the_screen_and_leave_the_cursor_behind() {
    for (name, select) in &WAYS[..2] {
        for chord in ["ctrl-d", "ctrl-u", "ctrl-f", "ctrl-b", "pgdn"] {
            let (mut view, _dir) = viewer();
            select(&mut view);
            let (marked, at) = (sel_get(&mut view), cursor(&mut view));
            ticks(&mut view, true, 60);
            let before = top(&mut view);

            key(&mut view, chord);

            assert_ne!(top(&mut view), before, "{name} {chord}");
            assert!(top(&mut view).abs_diff(before) <= 10, "{name} {chord}");
            assert_eq!(sel_get(&mut view), marked, "{name} {chord}");
            assert_eq!(cursor(&mut view), at, "{name} {chord}");
        }
    }
}

#[test]
fn a_key_that_changes_the_selection_brings_the_view_back_to_the_cursor() {
    for (name, select) in &WAYS[..2] {
        for chord in ["esc", "v", "V"] {
            let (mut view, _dir) = viewer();
            select(&mut view);
            ticks(&mut view, true, 40);
            assert!(!cursor_is_shown(&mut view), "{name}");

            key(&mut view, chord);

            assert!(
                cursor_is_shown(&mut view),
                "{name} {chord}: {:#?}",
                screen(&mut view)
            );
        }
    }
}

#[test]
fn leaving_the_mode_brings_the_view_back_to_the_cursor() {
    for (method, params) in [
        ("view.column", json!({ "enabled": false })),
        ("pane.focus", json!({ "name": "toc" })),
    ] {
        let (mut view, _dir) = viewer();
        by_lines(&mut view);
        ticks(&mut view, true, 40);
        if method == "pane.focus" {
            ok(&mut view, "pane.open", json!({ "name": "toc" }));
        }

        ok(&mut view, method, params);

        assert!(
            cursor_is_shown(&mut view),
            "{method}: {:#?}",
            screen(&mut view)
        );
    }
}

/// A click ends the selection and puts the cursor where it was made, so the
/// view has nowhere to go back to.
#[test]
fn a_click_while_the_cursor_is_off_the_screen_moves_no_text() {
    for (name, select) in WAYS {
        // On a line, and past the last column of one.
        for col in [8, 39] {
            let (mut view, _dir) = viewer();
            focus_lost(&mut view);
            select(&mut view);
            ticks(&mut view, true, 40);
            let (before, rows) = (top(&mut view), document_rows(&mut view));

            click(&mut view, col, 5);

            assert_eq!(selected(&mut view), None, "{name} {col}");
            assert_eq!(top(&mut view), before, "{name} {col}");
            assert_eq!(document_rows(&mut view), rows, "{name} {col}");
            assert!(cursor_is_shown(&mut view), "{name} {col}");
        }
    }
}

/// So does one on the row of the status line, where nothing is.
#[test]
fn a_click_beside_the_text_while_the_cursor_is_off_the_screen_moves_no_text() {
    let (mut view, _dir) = viewer();
    focus_lost(&mut view);
    by_lines(&mut view);
    ticks(&mut view, true, 40);
    let before = top(&mut view);

    click(&mut view, 8, HEIGHT);

    assert_eq!(selected(&mut view), None);
    assert_eq!(top(&mut view), before);
}

/// Whether the cursor line is among the ten or so rows the document has.
fn cursor_is_on_screen(view: &mut EventLoop) -> bool {
    let info = info(view);
    let top = info["top"].as_u64().unwrap();
    let rows = info["document"]["rows"].as_u64().unwrap();
    (top..top + rows).contains(&cursor(view)["index"].as_u64().unwrap())
}

fn resize(view: &mut EventLoop, width: u16, height: u16) {
    ok(
        view,
        "view.resize",
        json!({ "width": width, "height": height }),
    );
}

fn file_of(view: &mut EventLoop) -> String {
    ok(view, "session.info", json!({}))["location"]["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The text of the cursor's line.
fn cursor_text(view: &mut EventLoop) -> String {
    let line = usize::try_from(cursor(view)["line"].as_u64().unwrap()).unwrap();
    std::fs::read_to_string(file_of(view))
        .unwrap()
        .lines()
        .nth(line - 1)
        .unwrap()
        .to_owned()
}

/// What became of the text of the file, by its name.
type Change = (&'static str, fn(&str) -> String);

#[test]
fn a_reload_while_the_cursor_is_off_the_screen_keeps_the_places() {
    let changes: [Change; 3] = [
        ("unchanged", str::to_owned),
        ("appended to", |text| format!("{text}one more\n")),
        ("added to above", |text| format!("new\nnew\n{text}")),
    ];
    for (name, select) in &WAYS[..2] {
        for (change, changed) in changes {
            // Far above the screen, and far below it.
            for below in [false, true] {
                let (mut view, _dir) = viewer();
                select(&mut view);
                if below {
                    key(&mut view, "esc");
                    ok(&mut view, "view.cursor", json!({ "line": 100 }));
                    ok(&mut view, "sel.start", json!({ "mode": "line" }));
                    ticks(&mut view, false, 60);
                } else {
                    ticks(&mut view, true, 40);
                }
                assert!(!cursor_is_on_screen(&mut view));
                let (rows, at) = (document_rows(&mut view), cursor_text(&mut view));

                std::fs::write(file_of(&mut view), changed(&text())).unwrap();
                ok(&mut view, "doc.reload", json!({}));

                let case = format!("{name}, {change}, below: {below}");
                assert_eq!(document_rows(&mut view), rows, "{case}");
                assert_eq!(cursor_text(&mut view), at, "{case}");
                assert!(!cursor_is_on_screen(&mut view), "{case}");
            }
        }
    }
}

#[test]
fn a_resize_while_the_cursor_is_off_the_screen_keeps_the_places() {
    for (name, select) in WAYS {
        for below in [false, true] {
            let (mut view, _dir) = viewer();
            if below {
                ok(&mut view, "view.cursor", json!({ "line": 100 }));
                if name != "drag" {
                    ok(&mut view, "sel.start", json!({ "mode": "line" }));
                } else {
                    let from = cell_of(&mut view, "099", 0);
                    let to = cell_of(&mut view, "100", 2);
                    drag(&mut view, from, to);
                }
                ticks(&mut view, false, 60);
            } else {
                select(&mut view);
                ticks(&mut view, true, 40);
            }
            let (marked, at) = (sel_get(&mut view), cursor(&mut view));
            let first = document_rows(&mut view)[0].clone();

            for (width, height) in [(30, 8), (50, 20), (WIDTH, HEIGHT)] {
                resize(&mut view, width, height);

                let case = format!("{name}, below: {below}, {width}x{height}");
                assert_eq!(sel_get(&mut view), marked, "{case}");
                // Without the mode the cursor came along with the screen, and
                // the text follows it as on any resize.
                if name != "drag" {
                    assert_eq!(document_rows(&mut view)[0], first, "{case}");
                    assert_eq!(cursor(&mut view), at, "{case}");
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
enum Step {
    Wheel(bool, usize),
    Scroll(&'static str),
    Reload,
    Resize(u16, u16),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (any::<bool>(), 1..50_usize).prop_map(|(down, ticks)| Step::Wheel(down, ticks)),
        2 => prop::sample::select(vec!["ctrl-d", "ctrl-u", "ctrl-f", "ctrl-b", "pgdn", "pgup"])
            .prop_map(Step::Scroll),
        1 => Just(Step::Reload),
        1 => (30..60_u16, 6..24_u16).prop_map(|(width, height)| Step::Resize(width, height)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(64) })]

    /// Whatever scrolls and resizes: what is selected stays, until a key
    /// moves the cursor. In the cursor mode a key that scrolls does that
    /// where the cursor is on the screen; after a drag it always does, and
    /// moves the end no further than the screen is high, however far the
    /// wheel went. A reload ends a selection, wheel or not.
    #[test]
    fn a_selection_stays_until_a_key_moves_the_cursor(
        way in 0..WAYS.len(),
        steps in prop::collection::vec(step(), 1..25),
    ) {
        let (name, select) = WAYS[way];
        let (mut view, _dir) = viewer();
        select(&mut view);
        let mut marked = selected(&mut view);
        for step in &steps {
            let moves = match *step {
                Step::Wheel(down, count) => {
                    ticks(&mut view, down, count);
                    false
                }
                Step::Scroll(chord) if name == "drag" => {
                    let before = end_line(&mut view);
                    key(&mut view, chord);
                    if let (Some(before), Some(after)) = (before, end_line(&mut view)) {
                        // The lower of the two ends: it is the one a key
                        // moves, or that one passed the other.
                        prop_assert!(before.abs_diff(after) <= 24, "{before} {after} {chord}");
                    }
                    true
                }
                Step::Scroll(chord) => {
                    let moves = cursor_is_on_screen(&mut view);
                    key(&mut view, chord);
                    moves
                }
                Step::Reload => {
                    ok(&mut view, "doc.reload", json!({}));
                    marked = None;
                    false
                }
                Step::Resize(width, height) => {
                    resize(&mut view, width, height);
                    false
                }
            };
            if moves {
                marked = selected(&mut view);
            }
            prop_assert_eq!(&selected(&mut view), &marked, "{} {:?}", name, step);
        }
    }
}

/// A drag scrolls nothing, past the edge of the document as anywhere, and
/// stretches what it selects, also after the wheel.
#[test]
fn a_drag_past_the_edge_stretches_the_selection() {
    let (mut view, _dir) = viewer();
    by_drag(&mut view);
    ticks(&mut view, true, 40);
    let from = cell_of(&mut view, "043", 0);

    drag(&mut view, from, (20, HEIGHT));

    let text = selected(&mut view).unwrap();
    assert!(text.starts_with("043 alpha\n"), "{text:?}");
    let last = document_rows(&mut view)[9].clone();
    assert!(text.ends_with(last.trim_end()), "{text:?} {last:?}");
}

/// The last line of the selection, when there is one.
fn end_line(view: &mut EventLoop) -> Option<u64> {
    let got = dispatch(view, "sel.get", json!({})).ok()?;
    got["range"]["end"]["line"].as_u64()
}

fn drag_to_line_6(view: &mut EventLoop) {
    let from = cell_of(view, "005", 0);
    let to = cell_of(view, "006", 2);
    drag(view, from, to);
}

fn triple_click(view: &mut EventLoop) {
    let at = cell_of(view, "006", 0);
    for _ in 0..3 {
        click(view, at.0, at.1);
    }
}

fn by_sel_set(view: &mut EventLoop) {
    let range = json!({"start": {"line": 5, "col": 1}, "end": {"line": 6, "col": 4}});
    ok(view, "sel.set", json!({ "range": range }));
}

/// The ways to a selection outside the cursor mode, each ending on line 6.
const POINTED: [Way; 3] = [
    ("drag", drag_to_line_6),
    ("triple click", triple_click),
    ("sel.set", by_sel_set),
];

/// The first and the last line that the selection has anything of.
fn lines_selected(view: &mut EventLoop) -> (u64, u64) {
    let got = sel_get(view);
    let line = |end: &str| got["range"][end]["line"].as_u64().unwrap();
    let col = got["range"]["end"]["col"].as_u64().unwrap();
    (line("start"), line("end") - u64::from(col == 1))
}

/// Line `line` of the file is on the screen.
fn shows(view: &mut EventLoop, line: u64) -> bool {
    let shown = format!("line {line:03}");
    document_rows(view).iter().any(|row| row.contains(&shown))
}

#[test]
fn after_the_wheel_a_key_moves_the_end_of_a_pointed_selection_from_where_it_was() {
    // Ten rows: half a page is five.
    let keys = [("j", 7), ("ctrl-d", 11), ("space", 16), ("k", 5)];
    for (name, select) in POINTED {
        for (chord, end) in keys {
            // Far away, and a few rows: the end still on the screen.
            for count in [40, 4] {
                let (mut view, _dir) = viewer();
                select(&mut view);
                let first = lines_selected(&mut view).0;
                ticks(&mut view, true, count);

                key(&mut view, chord);

                let case = format!("{name} {chord} {count}");
                assert_eq!(
                    lines_selected(&mut view),
                    (first.min(end), first.max(end)),
                    "{case}"
                );
                assert!(shows(&mut view, end), "{case}: {:#?}", screen(&mut view));
                assert_eq!(cursor(&mut view)["line"], end, "{case}");
            }
        }
    }
}

#[test]
fn a_pointed_selection_that_the_wheel_left_below_goes_on_from_its_end_too() {
    let (mut view, _dir) = viewer();
    ok(&mut view, "view.cursor", json!({ "line": 100 }));
    let from = cell_of(&mut view, "099", 0);
    let to = cell_of(&mut view, "100", 2);
    drag(&mut view, from, to);
    ticks(&mut view, false, 60);

    key(&mut view, "j");

    assert_eq!(lines_selected(&mut view), (99, 101));
    assert!(shows(&mut view, 101), "{:#?}", screen(&mut view));
}

#[test]
fn what_changes_a_pointed_selection_brings_the_view_back_to_its_end() {
    for (name, select) in POINTED {
        for chord in ["esc", "v", "V", "y"] {
            let (mut view, _dir) = viewer();
            select(&mut view);
            ticks(&mut view, true, 40);
            assert!(!shows(&mut view, 6), "{name}");

            key(&mut view, chord);

            assert!(
                shows(&mut view, 6),
                "{name} {chord}: {:#?}",
                screen(&mut view)
            );
        }
    }
}

/// A second selection by the mouse, made far from the first: the wheel and
/// the keys go by its end, and nothing moves while it is made.
#[test]
fn a_selection_dragged_after_the_wheel_is_the_one_that_keys_go_on_from() {
    for copies in [false, true] {
        let (mut view, _dir) = viewer();
        copy_on_select(&mut view, copies);
        by_drag(&mut view);
        ticks(&mut view, true, 40);
        let shown = document_rows(&mut view);
        let from = cell_of(&mut view, "043", 0);
        let to = cell_of(&mut view, "044", 2);

        drag(&mut view, from, to);

        assert_eq!(document_rows(&mut view), shown, "{copies}");
        ticks(&mut view, true, 30);
        key(&mut view, "j");
        assert_eq!(lines_selected(&mut view), (43, 45), "{copies}");
    }
}
