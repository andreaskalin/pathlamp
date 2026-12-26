//! Findings of the review of mermaid-diagrams: each test fails at 06bb253a.
mod draw_common;
use draw_common::*;
use pathlamp_tui::{Event, Size};
use serde_json::json;

const STATE: &str = "stateDiagram-v2\n    [*] --> Six\n\n    Six --> Ten: go on\n    Ten --> [*]\n";

/// The fences are the lines 41 and 47, the code is between them.
fn text() -> String {
    let below: String = (0..30).map(|n| format!("below {n}\n\n")).collect();
    format!("{}{}\n{below}", "above\n\n".repeat(20), fenced(STATE))
}

fn small(open: bool) -> Setup {
    let size = Size {
        width: 60,
        height: 24,
    };
    Setup {
        size,
        open,
        ..Setup::default()
    }
}

/// The cursor's source line, its row on the screen and what that shows.
/// Only for a settled viewer.
fn at(v: &mut Viewer) -> (u64, usize, String) {
    let index = ok(&mut v.view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    let row = usize::try_from(index - top(&mut v.view)).unwrap();
    let shown = body(&mut v.view)[row].clone();
    (cursor(&mut v.view), row, shown)
}

fn save(v: &mut Viewer, text: &str) {
    std::fs::write(&v.path, text).unwrap();
    ok(&mut v.view, "doc.reload", json!({}));
    settle(&mut v.view);
}

/// A key pressed while many drawings come is shown before all have come.
#[test]
fn a_key_is_shown_before_all_the_drawings_have_come() {
    let list: String = (0..80)
        .map(|n| {
            let one = fenced(&format!(
                "flowchart TD\n    a[A{n}] --> b[B{n}]\n    b --> c[C{n}]\n"
            ));
            let one: String = one.lines().map(|l| format!("  {l}\n")).collect();
            format!("- item {n}\n\n{one}\n")
        })
        .collect();
    let mut v = viewer(&list, Setup::default());
    let before = peek(&mut v.view, "").0;
    let key = Event::Key(pathlamp_keymap::parse("j").unwrap());
    v.view.sender().send(key).unwrap();
    let began = std::time::Instant::now();
    v.view.turn().unwrap();
    let took = began.elapsed();
    let more = peek(&mut v.view, "").0 - before;
    assert!(
        more < 20,
        "{more} more drawings begun in the turn of one key, {took:?}"
    );
}

/// The cursor mode on a line of the source, the drawing comes, the
/// diagram is edited: the cursor stays in the diagram.
#[test]
fn an_edited_diagram_keeps_the_column_cursor_in_it() {
    for line in [44, 45, 46] {
        let mut v = viewer(&text(), small(false));
        ok(&mut v.view, "view.column", json!({}));
        ok(&mut v.view, "view.cursor", json!({"line": line}));
        v.gate.open();
        settle(&mut v.view);
        save(&mut v, &text().replace("go on", "go further"));
        let now = at(&mut v);
        assert!((41..=47).contains(&now.0), "from line {line} to {now:?}");
    }
}

/// The cursor mode on a row of a drawing, another place of the file is
/// changed: the screen stays.
#[test]
fn a_reload_keeps_the_row_of_a_drawing_the_column_cursor_is_on() {
    let mut v = viewer(&text(), small(true));
    settle(&mut v.view);
    ok(&mut v.view, "view.cursor", json!({"line": 42}));
    ok(
        &mut v.view,
        "view.scroll",
        json!({"unit": "line", "count": 5}),
    );
    ok(&mut v.view, "view.column", json!({}));
    let was = at(&mut v);
    save(&mut v, &(text() + "more\n"));
    assert_eq!(at(&mut v), was);
}

/// From a numbered source file: drawn once, at the width shown.
#[test]
fn a_diagram_opened_from_a_numbered_file_is_drawn_once() {
    let mut v = viewer("text\n", Setup::default());
    let (c, d) = (v.dir.path().join("c.rs"), v.dir.path().join("d.md"));
    std::fs::write(&c, "fn a() {}\n".repeat(50)).unwrap();
    std::fs::write(&d, fenced(AB)).unwrap();
    ok(
        &mut v.view,
        "config.set",
        json!({"name": "view.line_numbers", "value": true}),
    );
    ok(&mut v.view, "doc.open", json!({"path": c}));
    ok(&mut v.view, "doc.open", json!({"path": d}));
    settle(&mut v.view);
    assert_eq!(drawings(&mut v.view).len(), 1);
}

/// The result of a script's job is not pushed out by the viewer's own.
#[test]
fn the_job_of_a_script_is_kept_when_many_diagrams_are_drawn() {
    let many: String = (0..150)
        .map(|n| fenced(&format!("flowchart TD\n    a[A{n}] --> b[B{n}]\n")) + "\n")
        .collect();
    let mut v = viewer("text\n", Setup::default());
    let path = v.dir.path().join("many.md");
    std::fs::write(&path, &many).unwrap();
    let dir = v.dir.path().to_owned();
    let job = ok(
        &mut v.view,
        "search.tree",
        json!({"pattern": "body", "path": dir}),
    )["job"]
        .clone();
    while ok(&mut v.view, "job.status", json!({"job": job}))["state"] == "running" {
        std::thread::yield_now();
    }
    ok(&mut v.view, "doc.open", json!({"path": path}));
    settle(&mut v.view);
    dispatch(&mut v.view, "job.status", json!({"job": job})).expect("the job is still known");
}

/// The same for a place come back to from another document.
#[test]
fn going_back_shows_the_row_of_a_drawing_the_column_cursor_was_on() {
    let mut v = viewer(&text(), small(true));
    settle(&mut v.view);
    let other = v.dir.path().join("other.md");
    std::fs::write(&other, "other\n").unwrap();
    ok(&mut v.view, "view.cursor", json!({"line": 42}));
    ok(
        &mut v.view,
        "view.scroll",
        json!({"unit": "line", "count": 5}),
    );
    ok(&mut v.view, "view.column", json!({}));
    let was = at(&mut v);
    ok(&mut v.view, "doc.open", json!({"path": other}));
    settle(&mut v.view);
    ok(&mut v.view, "nav.back", json!({}));
    settle(&mut v.view);
    assert_eq!(at(&mut v), was);
}

/// The first are begun from the top; then the reader is at the end, whose
/// diagrams come before the others.
#[test]
fn the_diagrams_on_the_screen_come_first() {
    let many: String = (0..30)
        .map(|n| fenced(&format!("flowchart TD\n    a[A{n}] --> b[B{n}]\n")) + "\n")
        .collect();
    let mut v = viewer(&many, small(false));
    ok(&mut v.view, "view.goto", json!({"target": "bottom"}));
    let begun = drawings(&mut v.view).len();
    v.gate.open();
    turn_until_shown(&mut v.view, "│ B29 │");
    let began = std::time::Instant::now();
    while drawings(&mut v.view).len() < 30 {
        assert!(began.elapsed().as_secs() < 60, "not all are begun");
    }
    settle(&mut v.view);
    let jobs = ok(&mut v.view, "job.list", json!({}))["jobs"].clone();
    let blocks: Vec<usize> = jobs
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "doc.draw")
        .map(|job| ok(&mut v.view, "job.status", json!({"job": job["job"]})))
        .map(|job| {
            job["result"]["block"].as_str().unwrap()[1..]
                .parse()
                .unwrap()
        })
        .collect();
    assert_eq!(blocks.len(), 30, "each once");
    assert_eq!(blocks[..begun], (1..=begun).collect::<Vec<_>>());
    // Five lines and a blank one each: at least three are on the screen.
    let next = &blocks[begun..begun + 3];
    assert!(next.iter().all(|&block| block > 24), "{blocks:?}");
    let rest: Vec<usize> = blocks[begun..]
        .iter()
        .copied()
        .filter(|b| *b < 20)
        .collect();
    assert!(rest.is_sorted(), "{blocks:?}");
}

/// More than are begun in one turn, and nothing is sent to the loop.
#[test]
fn every_drawing_comes_by_itself() {
    let many: String = (0..14)
        .map(|n| fenced(&format!("flowchart TD\n    a[A{n}] --> b[B{n}]\n")) + "\n")
        .collect();
    let size = Size {
        width: 60,
        height: 200,
    };
    let mut v = viewer(
        &many,
        Setup {
            size,
            ..Setup::default()
        },
    );
    for n in 0..14 {
        turn_until_shown(&mut v.view, &format!("│ B{n} │"));
    }
}

fn line_and_row(v: &mut Viewer) -> (u64, usize) {
    let (line, row, _) = at(v);
    (line, row)
}

fn settled(text: &str) -> Viewer {
    let size = Size {
        width: 40,
        height: 14,
    };
    let mut v = viewer(
        text,
        Setup {
            size,
            ..Setup::default()
        },
    );
    settle(&mut v.view);
    v
}

fn numbered(name: &str) -> String {
    (0..12).map(|n| format!("{name} {n}\n\n")).collect()
}

/// The cursor mode on a lower row of a drawing, the diagram is taken out
/// of the file, then the window is made wider: only the last is no reason
/// for another line. Without the cursor mode, and on row 0, it stays.
#[test]
fn a_diagram_that_is_gone_leaves_no_row_behind() {
    for column in [false, true] {
        let mut v = settled(&format!(
            "{}{}\n{}",
            numbered("before"),
            fenced(AB),
            numbered("after")
        ));
        if column {
            ok(&mut v.view, "view.column", json!({}));
        }
        ok(&mut v.view, "view.cursor", json!({"line": 26}));
        ok(
            &mut v.view,
            "view.scroll",
            json!({"unit": "line", "count": 3}),
        );
        std::fs::write(&v.path, numbered("before") + &numbered("after")).unwrap();
        ok(&mut v.view, "doc.reload", json!({}));
        settle(&mut v.view);
        let was = line_and_row(&mut v);
        resize(&mut v.view, 50, 14);
        assert_eq!(line_and_row(&mut v), was, "cursor mode {column}");
    }
}

/// A script that asks for many widths of a diagram does not take the
/// drawing the reader looks at.
#[test]
fn doc_draw_at_many_widths_leaves_the_drawing_shown() {
    let mut v = settled(&fenced(AB));
    v.gate.shut();
    for width in 20..32 {
        ok(
            &mut v.view,
            "doc.draw",
            json!({"block": "b1", "width": width}),
        );
    }
    v.gate.open();
    std::thread::sleep(std::time::Duration::from_millis(200));
    v.gate.shut();
    for _ in 0..3 {
        ok(&mut v.view, "view.info", json!({}));
    }
    let shown = body(&mut v.view);
    assert!(
        shown.iter().any(|row| row.contains("│ Alpha │")),
        "{shown:#?}"
    );
}
