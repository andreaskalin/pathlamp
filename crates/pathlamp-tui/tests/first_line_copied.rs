//! The text of a selection, and of the cursor's line, leaves out the byte
//! order mark a file starts with, wherever that text goes. The offsets of
//! the range and `doc.text` are about the file and keep it, and a U+FEFF
//! that is not the file's first character is text and is copied.
//!
//! What a pane is sent is in `first_line_copied_send.rs`, and what stays as
//! it was in `first_line_copied_guards.rs`.

mod first_line_copied_common;
mod mouse_common;
mod mouse_select_common;

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use first_line_copied_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Set in the process whose standard input a test reads.
const CHILD: &str = "PATHLAMP_TEST_FIRST_LINE_COPIED";

/// Far more than reading a few bytes takes on a loaded machine.
const LIMIT: Duration = Duration::from_secs(60);

/// A file's name, whether its markdown is shown as it is written, and its
/// text after the mark; the first row shows the first line.
type Case = (&'static str, bool, &'static str);

const CASES: [Case; 7] = [
    ("a.md", false, "# one\n\ntwo\n"),
    ("a.md", true, "# one\n\ntwo\n"),
    ("a.md", false, "# one\r\n\r\ntwo\r\n"),
    ("a.md", true, "# one\r\n\r\ntwo\r\n"),
    ("a.md", false, "```\n  a\nb\n```\n"),
    ("a.rs", false, "fn a() {}\nfn b() {}\n"),
    ("a.csv", false, "h1,h2\nx,y\n"),
];

/// Selects by `mode` from the cursor to the end of the document.
fn select_to_the_end(view: &mut EventLoop, mode: &str) {
    ok(view, "sel.start", json!({"mode": mode}));
    ok(view, "view.goto", json!({"target": "bottom"}));
}

/// `take` of each of [`CASES`] behind a mark is `expected` of its text.
#[track_caller]
fn assert_each(take: impl Fn(&mut EventLoop) -> String, expected: impl Fn(&str) -> String) {
    let got = CASES.map(|(name, written, text)| {
        let (mut view, _tmp) = opened(name, written, &format!("{MARK}{text}"));
        (name, written, take(&mut view))
    });
    assert_eq!(
        got,
        CASES.map(|(name, written, text)| (name, written, expected(text)))
    );
}

#[test]
fn the_first_line_is_copied_without_the_mark() {
    let take = |view: &mut EventLoop| {
        ok(view, "sel.yank", json!({"target": "line"}));
        copied().pop().unwrap()
    };
    assert_each(take, |text| text.lines().next().unwrap().to_owned());
}

#[test]
fn the_first_row_selected_by_lines_is_without_the_mark() {
    let take = |view: &mut EventLoop| {
        ok(view, "sel.start", json!({"mode": "line"}));
        taken(view)
    };
    assert_each(take, |text| {
        text.split_inclusive('\n').next().unwrap().to_owned()
    });
}

#[test]
fn all_lines_are_without_the_mark() {
    let take = |view: &mut EventLoop| {
        select_to_the_end(view, "line");
        taken(view)
    };
    assert_each(take, str::to_owned);
}

const CODE: &str = "\u{feff}```\n  a\nb\n```\n";

#[test]
fn by_characters_from_the_top_border_of_code_the_text_is_without_the_mark() {
    let (mut view, _tmp) = opened("a.md", false, CODE);
    select_to_the_end(&mut view, "char");
    let (start, end) = sel_range(&mut view).unwrap();
    assert!(
        start == 0 && end > CODE.find('b').unwrap(),
        "{start}..{end}"
    );
    assert_eq!(taken(&mut view), CODE[MARK.len()..end]);
}

#[test]
fn a_drag_from_an_empty_first_line_copies_without_the_mark() {
    let (mut view, _tmp) = opened("a.txt", false, "\u{feff}\nx\n");
    copy_on_select(&mut view, true);
    drag(&mut view, (1, 2), (1, 3));
    assert_eq!(sel_range(&mut view), Some((0, 5)));
    assert_eq!(copied(), ["\nx"]);
}

#[test]
fn of_two_marks_at_the_start_only_the_first_is_left_out() {
    let text = "\u{feff}\u{feff}a\nb\n";
    let (mut view, _tmp) = opened("a.txt", false, text);
    ok(&mut view, "sel.yank", json!({"target": "line"}));
    assert_eq!(copied(), ["\u{feff}a"]);
    set(&mut view, 0, text.len());
    assert_eq!(taken(&mut view), "\u{feff}a\nb\n");
}

/// A line of JSON Lines that is no value is copied as it is written, also
/// when the rows are copied as they are shown.
#[test]
fn rows_copied_as_they_are_shown_are_without_the_mark() {
    let (mut view, _tmp) = opened("a.jsonl", false, "\u{feff}not json\n{\"a\":1}\n");
    let shown = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(shown["formatted"], true, "{shown}");
    let option = json!({"name": "format.copy", "value": "shown"});
    ok(&mut view, "config.set", option);
    ok(&mut view, "sel.yank", json!({"target": "line"}));
    select_to_the_end(&mut view, "line");
    ok(&mut view, "sel.yank", json!({"target": "selection"}));
    assert_eq!(copied(), ["not json", "not json\n{\n  \"a\": 1\n}"]);
}

/// Neither `sel.get` nor `sel.yank` has a text to give, and the message
/// line says so.
#[track_caller]
fn assert_nothing_to_copy(view: &mut EventLoop, what: &str) {
    for (method, params) in [
        ("sel.get", json!({})),
        ("sel.yank", json!({"target": "selection"})),
    ] {
        let error = match dispatch(view, method, params) {
            Ok(got) => panic!("{what}: {method} gave {got}"),
            Err(error) => error,
        };
        assert_eq!(error["code"], 1002, "{what}: {method}: {error}");
        assert_eq!(error["data"]["kind"], "sel.none", "{what}: {method}");
    }
    let said = status(view);
    assert!(said.contains("nothing is selected"), "{what}: {said}");
    assert_eq!(copied(), [""; 0], "{what}");
}

#[test]
fn a_selection_of_nothing_but_the_mark_has_nothing_to_copy() {
    for (name, written) in [("a.txt", false), ("a.md", false), ("a.md", true)] {
        for mode in ["line", "char"] {
            let (mut view, _tmp) = opened(name, written, MARK);
            ok(&mut view, "sel.start", json!({"mode": mode}));
            let what = format!("{name}, as written: {written}, by {mode}");
            assert_nothing_to_copy(&mut view, &what);
        }
    }
    let (mut view, _tmp) = opened("a.md", false, CODE);
    ok(&mut view, "sel.start", json!({"mode": "char"}));
    assert_nothing_to_copy(&mut view, "the top border of code");
}

#[test]
fn the_line_of_a_file_of_nothing_but_the_mark_is_not_the_mark() {
    let (mut view, _tmp) = opened("a.txt", false, MARK);
    // An empty file's line is copied as an empty text; to refuse is fine too.
    let _ = dispatch(&mut view, "sel.yank", json!({"target": "line"}));
    assert_eq!(copied().concat(), "");
}

/// Runs the test `name` again in a process whose standard input is `input`,
/// ended; `body` runs there.
fn with_input(name: &str, input: &str, body: impl FnOnce()) {
    if std::env::var_os(CHILD).is_some() {
        return body();
    }
    let work = workdir();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .current_dir(work.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    let failed = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && said.contains("1 passed"),
        "in its own process:\n{said}\n{failed}"
    );
}

#[test]
fn piped_input_is_copied_without_the_mark() {
    let name = "piped_input_is_copied_without_the_mark";
    with_input(name, "\u{feff}one\ntwo\n", || {
        let mut view = selecting_path("-".as_ref(), 60, 12);
        let give_up = Instant::now() + LIMIT;
        while ok(&mut view, "doc.info", json!({"path": "-"}))["complete"] != true {
            assert!(Instant::now() < give_up, "the input never ended");
            std::thread::sleep(Duration::from_millis(10));
        }
        ok(&mut view, "doc.reload", json!({"path": "-"}));
        ok(&mut view, "sel.yank", json!({"target": "line"}));
        select_to_the_end(&mut view, "line");
        assert_eq!(taken(&mut view), "one\ntwo\n");
        assert_eq!(copied()[0], "one");
    });
}
