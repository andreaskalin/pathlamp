//! `view.scroll keep_selection=true`: the text scrolls and what is selected
//! stays. The wheel over the document is this command.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

/// 120 lines on a screen with ten rows of document.
fn viewer() -> (EventLoop, TempDir) {
    let text: String = (1..=120)
        .map(|line| format!("line {line:03} alpha\n"))
        .collect();
    selecting(&text, "log.txt", 40, 12)
}

fn cursor(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

fn scroll(view: &mut EventLoop, unit: &str, count: i64, keep: bool) -> Value {
    let params = json!({ "unit": unit, "count": count, "keep_selection": keep });
    ok(view, "view.scroll", params)
}

fn by_lines(view: &mut EventLoop) {
    ok(view, "view.cursor", json!({ "line": 5 }));
    ok(view, "sel.start", json!({ "mode": "line" }));
    ok(view, "view.cursor", json!({ "line": 6 }));
}

fn by_range(view: &mut EventLoop) {
    let range = json!({"start": {"line": 5, "col": 1}, "end": {"line": 6, "col": 4}});
    ok(view, "sel.set", json!({ "range": range }));
}

type Way = (&'static str, fn(&mut EventLoop));

const WAYS: [Way; 2] = [("in the mode", by_lines), ("outside it", by_range)];

#[test]
fn keep_selection_scrolls_the_text_alone_by_any_unit() {
    for (name, select) in WAYS {
        for (unit, count, top) in [("line", 30, 30), ("half_page", 3, 15), ("page", 2, 20)] {
            let (mut view, _dir) = viewer();
            select(&mut view);
            let marked = ok(&mut view, "sel.get", json!({}));

            let got = scroll(&mut view, unit, count, true);

            let case = format!("{name} {unit}");
            assert_eq!(got, json!({ "top": top, "line": top + 1 }), "{case}");
            assert_eq!(ok(&mut view, "sel.get", json!({})), marked, "{case}");
            // The cursor of the mode is told where it was left; outside it
            // the cursor is on the screen, as ever.
            let line = cursor(&mut view)["line"].as_u64().unwrap();
            if name == "in the mode" {
                assert_eq!(line, 6, "{case}");
            } else {
                assert!((top + 1..=top + 10).contains(&line), "{case}: {line}");
            }

            scroll(&mut view, unit, -count, true);

            assert_eq!(info(&mut view)["top"], 0, "{case}");
            assert_eq!(ok(&mut view, "sel.get", json!({})), marked, "{case}");
        }
    }
}

#[test]
fn without_a_selection_keep_selection_makes_no_difference() {
    for count in [1, 3, 9, 40, -5] {
        let (mut view, _dir) = viewer();
        let (mut twin, _twin_dir) = viewer();
        for each in [&mut view, &mut twin] {
            ok(each, "view.cursor", json!({ "line": 3 }));
        }

        assert_eq!(
            scroll(&mut view, "line", count, true),
            scroll(&mut twin, "line", count, false)
        );

        // Not the status line: it names each viewer's own temporary folder.
        assert_eq!(screen(&mut view)[..11], screen(&mut twin)[..11], "{count}");
        assert_eq!(cursor(&mut view), cursor(&mut twin), "{count}");
    }
}

#[test]
fn keep_selection_is_false_when_it_is_not_given() {
    let (mut view, _dir) = viewer();
    by_lines(&mut view);
    let marked = ok(&mut view, "sel.get", json!({}));

    ok(&mut view, "view.scroll", json!({ "unit": "page" }));

    assert_ne!(ok(&mut view, "sel.get", json!({})), marked);
}

#[test]
fn in_the_record_view_nothing_scrolls_under_a_selection() {
    let mut table = String::from("| name | age |\n|---|---|\n");
    table.extend((0..30).map(|row| format!("| n{row:02} | {row} |\n")));
    let (mut view, _dir) = selecting(&table, "t.md", 40, 12);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    ok(&mut view, "view.record", json!({ "enabled": true }));
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    let marked = ok(&mut view, "sel.get", json!({}));
    let shown = screen(&mut view);

    scroll(&mut view, "line", 3, true);

    assert_eq!(ok(&mut view, "sel.get", json!({})), marked);
    assert_eq!(screen(&mut view), shown);
}
