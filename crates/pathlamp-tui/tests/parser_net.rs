//! The viewer on a markdown file that the parser panics on: the text is
//! shown as it is written, the message line says why, and everything goes
//! on. The parser is made to panic, each test on a mark of its own.

mod written_common;

use pathlamp_markdown::panic_on;
use pathlamp_tui::{Event, Size};
use serde_json::json;
use written_common::*;

/// What the message line says.
const SAID: &str = "shown as text: the markdown parser failed on this file";

/// Wide enough for the message beside the path.
const WIDE: Size = Size {
    width: 200,
    height: 20,
};

/// A viewer on `text` as `doc.md`, beside a file that is parsed.
fn on(text: &str) -> Viewer {
    viewer_with(
        &[("doc.md", text), ("other.md", "# Other *b*\n")],
        WIDE,
        &[],
    )
}

/// `count` lines, of which the first has `mark` and *emphasis*.
fn lines(mark: &str, count: usize) -> String {
    let rest = (2..=count).map(|n| format!("\nline {n} **bold** needle{n}\n"));
    std::iter::once(format!("# {mark} *b*\n"))
        .chain(rest)
        .collect()
}

/// Writes `text` to the file and has it reloaded as the watcher does.
fn changed(v: &mut Viewer, text: &str) {
    v.write_file("doc.md", text);
    let path = v.path("doc.md");
    v.view
        .sender()
        .send(Event::Command {
            method: "doc.reload".into(),
            params: json!({"path": path}),
            reply: None,
        })
        .unwrap();
    v.view.turn().unwrap();
}

#[test]
fn opening_such_a_file_shows_its_text_and_says_why() {
    panic_on("tui-open");
    let text = lines("tui-open", 5);
    let mut v = on(&text);
    assert!(v.status().contains(SAID), "{}", v.status());
    v.assert_shows("# tui-open *b*");
    v.assert_shows("line 5 **bold** needle5");
    // As any message, until the next key.
    v.press(&["j"]);
    assert!(!v.status().contains(SAID), "{}", v.status());
    // Another file is not one of them, and going back says it again.
    let (other, doc) = (v.path("other.md"), v.path("doc.md"));
    v.ok("nav.goto", json!({"path": other}));
    v.assert_shows("Other b");
    assert!(!v.status().contains(SAID), "{}", v.status());
    v.ok("doc.close", json!({"path": doc}));
    v.ok("doc.open", json!({"path": doc}));
    assert!(v.status().contains(SAID), "{}", v.status());
}

#[test]
fn a_change_seen_by_the_watcher_goes_to_such_a_text_and_back() {
    panic_on("tui-watcher");
    let mut v = on("# A *b*\n\nc\n");
    v.assert_shows("A b");
    for _ in 0..2 {
        changed(&mut v, "# A *b*\n\ntui-watcher\n");
        v.assert_shows("# A *b*");
        v.assert_shows("tui-watcher");
        assert!(v.status().contains(SAID), "{}", v.status());
        changed(&mut v, "# A *b*\n\nd\n");
        v.assert_shows("A b");
        assert!(!v.shows("*b*"), "{:#?}", v.body());
        assert!(!v.status().contains(SAID), "{}", v.status());
    }
}

#[test]
fn doc_reload_goes_to_such_a_text_and_back() {
    panic_on("tui-command");
    let mut v = on("# A *b*\n\nc\n");
    v.write_file("doc.md", "# A *b*\n\ntui-command\n");
    v.ok("doc.reload", json!({}));
    v.assert_shows("# A *b*");
    assert!(v.status().contains(SAID), "{}", v.status());
    v.write_file("doc.md", "# A *b*\n\nd\n");
    v.ok("doc.reload", json!({}));
    assert!(!v.shows("*b*"), "{:#?}", v.body());
    assert!(!v.status().contains(SAID), "{}", v.status());
}

#[test]
fn the_cursor_stays_on_its_line_over_the_change_and_back() {
    panic_on("tui-cursor");
    let good = lines("title", 60);
    let mut v = on(&good);
    let line = good.lines().position(|l| l.contains("needle40")).unwrap() as u64 + 1;
    v.go_to(line);
    // Two lines more above it.
    let bad = format!("tui-cursor\n\n{good}");
    changed(&mut v, &bad);
    assert_eq!(v.line(), line + 2);
    assert_eq!(v.cursor_row(), "line 40 **bold** needle40");
    changed(&mut v, &good);
    assert_eq!(v.line(), line);
    assert_eq!(v.cursor_row(), "line 40 bold needle40");
}

#[test]
fn search_finds_and_marks_in_it() {
    panic_on("tui-search");
    let mut v = on(&lines("tui-search", 60));
    v.ok("search.start", json!({"pattern": "**bold** needle4"}));
    v.ok("search.accept", json!({}));
    assert_eq!(v.cursor_row(), "line 4 **bold** needle4");
    assert!(v.marked("**bold** needle4").iter().all(|mark| *mark));
    v.press(&["n"]);
    assert_eq!(v.cursor_row(), "line 40 **bold** needle40");
}

#[test]
fn what_is_copied_is_the_text_of_the_file() {
    panic_on("tui-copy");
    let text = lines("tui-copy", 9);
    let mut v = on(&text);
    v.ok("sel.yank", json!({"target": "line"}));
    assert_eq!(copied().unwrap().trim_end_matches('\n'), "# tui-copy *b*");
    v.go_to(1);
    v.ok("sel.start", json!({"mode": "line"}));
    v.go_to(3);
    v.ok("sel.yank", json!({"target": "selection"}));
    let first: Vec<_> = text.lines().take(3).collect();
    assert_eq!(copied().unwrap().trim_end_matches('\n'), first.join("\n"));
}

#[test]
fn it_has_one_view() {
    panic_on("tui-view");
    let mut v = on(&lines("tui-view", 9));
    assert!(v.info().get("format").is_none(), "{}", v.info());
    v.press(&["="]);
    assert!(v.status().contains("only one view"), "{}", v.status());
    v.assert_shows("# tui-view *b*");
}

/// A file shown as it is written keeps that choice over such a text.
#[test]
fn a_file_shown_as_written_is_so_again_after_such_a_text() {
    panic_on("tui-written");
    let mut v = on("# A *b*\n");
    v.write_out();
    changed(&mut v, "# A *b*\n\ntui-written\n");
    v.assert_shows("tui-written");
    changed(&mut v, "# A *b*\n\nd\n");
    v.assert_shows("# A *b*");
    assert_eq!(v.format(), as_written());
}
