//! A place on a blank line, also the last one of the file: the session
//! and the view name one line, and the cursor's row is on the screen
//! (blank-last-line-after-reload, release 5).
//!
//! A blank line with a row has the cursor on that row. One without, as
//! in rendered markdown or a CSV table, gives the first row after it,
//! or the last row when there is none after.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::{column_on, report};
use mouse_select_common::{dispatch, info, ok, selecting};
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

/// An ordinary screen and a small one.
const SCREENS: [(u16, u16); 2] = [(40, 12), (20, 4)];

/// The files whose blank lines have rows, also the last ones.
const WITH_ROWS: [&str; 2] = ["doc.txt", "doc.rs"];

/// `count` lines of one word each.
fn lines(count: usize) -> String {
    (1..=count).map(|n| format!("word{n}\n")).collect()
}

/// `count` paragraphs: paragraph `n` is line `2n - 1`, a blank line after.
fn paragraphs(count: usize) -> String {
    (1..=count).map(|n| format!("word{n}\n\n")).collect()
}

fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

/// Texts of ten lines that end in blank lines. The one without a final
/// newline ends in a line of one space.
fn blank_at_the_end() -> [(&'static str, String); 4] {
    [
        ("one blank line", format!("{}\n", lines(9))),
        ("three blank lines", format!("{}\n\n\n", lines(7))),
        ("no final newline", format!("{}\n ", lines(8))),
        ("CRLF", crlf(&format!("{}\n", lines(9)))),
    ]
}

/// Markdown that ends in blank lines, with its number of lines and the
/// line of its last text.
fn markdown_blank_at_the_end() -> [(&'static str, String, usize, usize); 5] {
    let one = paragraphs(5);
    [
        ("one blank line", one.clone(), 10, 9),
        ("three blank lines", format!("{one}\n\n"), 12, 9),
        ("no final newline", format!("{one} "), 11, 9),
        ("CRLF", crlf(&one), 10, 9),
        ("lines joined", format!("{}\n", lines(9)), 10, 9),
    ]
}

fn path_of(view: &mut EventLoop) -> String {
    ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn goto(view: &mut EventLoop, line: usize) {
    let path = path_of(view);
    ok(view, "nav.goto", json!({ "path": path, "line": line }));
}

/// The file written with `text` and read again.
fn reload(view: &mut EventLoop, text: &str) {
    let path = path_of(view);
    std::fs::write(&path, text).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

fn number(value: &Value) -> usize {
    usize::try_from(value.as_u64().unwrap_or_else(|| panic!("{value}"))).unwrap()
}

/// That the session and the view name one line and that the cursor's row
/// is on the screen: the line and the row.
fn one_line_shown(view: &mut EventLoop, what: &str) -> (usize, usize) {
    let session = ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone();
    let info = info(view);
    let at = report(view);
    assert_eq!(
        (number(&session), number(&at["line"])),
        (number(&info["cursor"]), number(&info["cursor"])),
        "{what}: session.info and view.cursor beside view.info"
    );
    let (top, rows) = (number(&info["top"]), number(&info["document"]["rows"]));
    let index = number(&at["index"]);
    assert!(
        (top..top + rows).contains(&index),
        "{what}: row {index} is not among the {rows} from {top}"
    );
    (number(&info["cursor"]), index)
}

fn viewer(
    text: &str,
    name: &str,
    (width, height): (u16, u16),
    cursor_mode: bool,
) -> (EventLoop, TempDir) {
    let (mut view, tmp) = selecting(text, name, width, height);
    if name.ends_with(".json") || name.ends_with(".jsonl") {
        let format = ok(&mut view, "view.format", json!({ "enabled": true }));
        assert_eq!(format["formatted"], true, "{format}");
    }
    if cursor_mode {
        column_on(&mut view);
    }
    (view, tmp)
}

/// The row of the first character of source line `line` of `text`.
fn row_of(text: &str, name: &str, screen: (u16, u16), line: usize) -> usize {
    let (mut view, _tmp) = viewer(text, name, screen, false);
    number(&ok(&mut view, "view.cursor", json!({ "line": line, "col": 1 }))["index"])
}

#[derive(Clone, Copy, Debug)]
enum Way {
    Goto,
    Back,
    Reload,
}

/// A viewer brought to line `line` of `text` by `way`.
fn brought_to(
    text: &str,
    name: &str,
    screen: (u16, u16),
    cursor_mode: bool,
    way: Way,
    line: usize,
) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewer(text, name, screen, cursor_mode);
    goto(&mut view, line);
    match way {
        Way::Goto => {}
        Way::Back => {
            goto(&mut view, 1);
            ok(&mut view, "nav.back", json!({}));
        }
        Way::Reload => reload(&mut view, text),
    }
    (view, tmp)
}

/// Line `line`, a blank one, is where the cursor is after `way`, in every
/// view that has a row for it.
fn on_its_own_row(names: &[&str], text: &str, line: usize, way: Way, case: &str) {
    for &name in names {
        for screen in SCREENS {
            for mode in [false, true] {
                let what = format!("{name} {case} {screen:?} mode {mode} {way:?}");
                let (mut view, _tmp) = brought_to(text, name, screen, mode, way, line);
                assert_eq!(one_line_shown(&mut view, &what).0, line, "{what}");
            }
        }
    }
}

/// Line `line` of `text`, a blank one without a row, leaves the cursor
/// on the row of line `text_line`.
fn on_the_row_of(name: &str, text: &str, line: usize, text_line: usize, way: Way, case: &str) {
    for screen in SCREENS {
        let last = row_of(text, name, screen, text_line);
        for mode in [false, true] {
            let what = format!("{name} {case} {screen:?} mode {mode} {way:?}");
            let (mut view, _tmp) = brought_to(text, name, screen, mode, way, line);
            assert_eq!(one_line_shown(&mut view, &what).1, last, "{what}");
        }
    }
}

#[test]
fn goto_a_blank_last_line_is_on_its_row() {
    for (case, text) in blank_at_the_end() {
        on_its_own_row(&WITH_ROWS, &text, 10, Way::Goto, case);
    }
}

#[test]
fn back_to_a_blank_last_line_is_on_its_row() {
    for (case, text) in blank_at_the_end() {
        on_its_own_row(&WITH_ROWS, &text, 10, Way::Back, case);
    }
}

#[test]
fn a_reload_on_a_blank_last_line_stays_on_its_row() {
    for (case, text) in blank_at_the_end() {
        on_its_own_row(&WITH_ROWS, &text, 10, Way::Reload, case);
    }
}

#[test]
fn a_blank_line_in_the_middle_is_on_its_row() {
    let text = "word1\n\nword3\n\nword5\n";
    for way in [Way::Goto, Way::Back, Way::Reload] {
        on_its_own_row(&WITH_ROWS, text, 4, way, "middle");
        on_the_row_of("doc.csv", text, 4, 5, way, "middle");
        on_its_own_row(&["doc.md"], text, 4, way, "middle");
    }
}

#[test]
fn goto_a_blank_last_line_of_markdown_is_on_the_last_row() {
    for (case, text, line, text_line) in markdown_blank_at_the_end() {
        on_the_row_of("doc.md", &text, line, text_line, Way::Goto, case);
    }
}

#[test]
fn back_to_a_blank_last_line_of_markdown_is_on_the_last_row() {
    for (case, text, line, text_line) in markdown_blank_at_the_end() {
        on_the_row_of("doc.md", &text, line, text_line, Way::Back, case);
    }
}

#[test]
fn a_reload_on_a_blank_last_line_of_markdown_is_on_the_last_row() {
    for (case, text, line, text_line) in markdown_blank_at_the_end() {
        on_the_row_of("doc.md", &text, line, text_line, Way::Reload, case);
    }
}

/// The line of the last row of each of [`blank_at_the_end`] as a CSV
/// table, where the line of one space has a row.
const LAST_ROW: [usize; 4] = [9, 7, 10, 9];

#[test]
fn a_blank_last_line_of_csv_is_on_the_last_row() {
    for ((case, text), last) in blank_at_the_end().into_iter().zip(LAST_ROW) {
        for way in [Way::Goto, Way::Back, Way::Reload] {
            on_the_row_of("doc.csv", &text, 10, last, way, case);
        }
    }
}

#[test]
fn a_shorter_csv_file_leaves_the_cursor_on_its_last_row() {
    for ((case, new), last_line) in blank_at_the_end().into_iter().zip(LAST_ROW) {
        for screen in SCREENS {
            let last = row_of(&new, "doc.csv", screen, last_line);
            for mode in [false, true] {
                let what = format!("{case} {screen:?} mode {mode}");
                let (mut view, _tmp) = saved_as(&lines(30), &new, "doc.csv", screen, mode, 21);
                assert_eq!(one_line_shown(&mut view, &what).1, last, "{what}");
            }
        }
    }
}

/// The lines 3 to 6 are blank; the text after them is on line 7.
#[test]
fn a_run_of_blank_lines_in_markdown_gives_the_row_after_it() {
    let text = "alpha\n\nbravo\n\n\n\ncharlie\n";
    // One of the blank lines has a row, the rest do not.
    for way in [Way::Goto, Way::Back, Way::Reload] {
        for line in 5..=6 {
            on_the_row_of("doc.md", text, line, 7, way, "run");
        }
    }
}

#[test]
fn blank_lines_before_the_first_text_of_markdown_give_its_row() {
    for way in [Way::Goto, Way::Back, Way::Reload] {
        on_the_row_of("doc.md", "\n\n\nalpha\n", 3, 4, way, "leading");
    }
}

/// The table has the lines 3 to 5 blank, and line 6 below them.
#[test]
fn a_run_of_blank_lines_in_csv_gives_the_row_after_it() {
    let text = "a,b\n1,2\n\n\n\n3,4\n";
    for way in [Way::Goto, Way::Back, Way::Reload] {
        for line in 3..=5 {
            on_the_row_of("doc.csv", text, line, 6, way, "run");
        }
    }
}

#[test]
fn a_blank_last_line_of_formatted_data_is_on_its_row() {
    for way in [Way::Goto, Way::Back, Way::Reload] {
        let json = "{\"a\": 1,\n\"b\": 2}\n\n\n";
        on_its_own_row(&["doc.json"], json, 4, way, "object");
        let records = "{\"a\":1}\n{\"a\":2}\n\n\n";
        on_its_own_row(&["doc.jsonl"], records, 4, way, "records");
    }
}

/// A viewer with the cursor on line `from` of `old`, whose file is then
/// saved as `new`.
fn saved_as(
    old: &str,
    new: &str,
    name: &str,
    screen: (u16, u16),
    cursor_mode: bool,
    from: usize,
) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewer(old, name, screen, cursor_mode);
    ok(&mut view, "view.cursor", json!({ "line": from }));
    reload(&mut view, new);
    (view, tmp)
}

/// Line 21 of thirty, and the file saved with ten lines, the last blank.
#[test]
fn a_shorter_file_leaves_the_cursor_at_its_blank_end() {
    for name in WITH_ROWS {
        for (case, new) in blank_at_the_end() {
            for screen in SCREENS {
                for mode in [false, true] {
                    let what = format!("{name} {case} {screen:?} mode {mode}");
                    let (mut view, _tmp) = saved_as(&lines(30), &new, name, screen, mode, 21);
                    assert_eq!(one_line_shown(&mut view, &what).0, 10, "{what}");
                }
            }
        }
    }
}

#[test]
fn a_shorter_markdown_file_leaves_the_cursor_on_its_last_row() {
    for (case, new, _, text_line) in markdown_blank_at_the_end() {
        for screen in SCREENS {
            let last = row_of(&new, "doc.md", screen, text_line);
            for mode in [false, true] {
                let what = format!("{case} {screen:?} mode {mode}");
                let (mut view, _tmp) = saved_as(&paragraphs(15), &new, "doc.md", screen, mode, 21);
                assert_eq!(one_line_shown(&mut view, &what).1, last, "{what}");
            }
        }
    }
}

#[test]
fn a_line_that_became_blank_keeps_the_cursor_on_its_row() {
    let old = paragraphs(15);
    let new = old.replace("word5\n", "\n");
    for name in ["doc.txt", "doc.rs"] {
        for screen in SCREENS {
            for mode in [false, true] {
                let what = format!("{name} {screen:?} mode {mode}");
                let (mut view, _tmp) = saved_as(&old, &new, name, screen, mode, 9);
                assert_eq!(one_line_shown(&mut view, &what).0, 9, "{what}");
            }
        }
    }
}

#[test]
fn a_line_that_became_blank_without_a_row_gives_the_row_after_it() {
    let old = paragraphs(15);
    let new = old.replace("word5\n", "\n");
    for name in ["doc.md", "doc.csv"] {
        for screen in SCREENS {
            let after = row_of(&new, name, screen, 11);
            for mode in [false, true] {
                let what = format!("{name} {screen:?} mode {mode}");
                let (mut view, _tmp) = saved_as(&old, &new, name, screen, mode, 9);
                assert_eq!(one_line_shown(&mut view, &what).1, after, "{what}");
            }
        }
    }
}

/// A viewer back on line `from` of `old`, which was saved as `new`
/// while another file was shown.
fn back_after_a_save(
    old: &str,
    new: &str,
    name: &str,
    screen: (u16, u16),
    cursor_mode: bool,
    from: usize,
) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewer(old, name, screen, cursor_mode);
    ok(&mut view, "view.cursor", json!({ "line": from }));
    let path = path_of(&mut view);
    let other = tmp.path().join("other.md");
    ok(&mut view, "nav.goto", json!({ "path": other, "line": 1 }));
    std::fs::write(&path, new).unwrap();
    ok(&mut view, "doc.reload", json!({ "path": path }));
    ok(&mut view, "nav.back", json!({}));
    (view, tmp)
}

/// The lines of the ninth paragraph and of the last, each made blank.
const MADE_BLANK: [(&str, usize); 2] = [("word5\n", 9), ("word9\n", 17)];

#[test]
fn back_to_a_line_that_became_blank_is_on_its_row() {
    let old = paragraphs(9);
    for (word, line) in MADE_BLANK {
        let new = old.replace(word, "\n");
        for name in ["doc.txt", "doc.rs"] {
            for screen in SCREENS {
                for mode in [false, true] {
                    let what = format!("{name} line {line} {screen:?} mode {mode}");
                    let (mut view, _tmp) = back_after_a_save(&old, &new, name, screen, mode, line);
                    assert_eq!(one_line_shown(&mut view, &what).0, line, "{what}");
                }
            }
        }
    }
}

#[test]
fn back_to_a_line_that_became_blank_without_a_row_is_on_a_row_beside_it() {
    let old = paragraphs(9);
    // The text after the line, or else the last there is.
    for ((word, line), shown) in MADE_BLANK.into_iter().zip([11, 15]) {
        let new = old.replace(word, "\n");
        for name in ["doc.md", "doc.csv"] {
            for screen in SCREENS {
                let row = row_of(&new, name, screen, shown);
                for mode in [false, true] {
                    let what = format!("{name} line {line} {screen:?} mode {mode}");
                    let (mut view, _tmp) = back_after_a_save(&old, &new, name, screen, mode, line);
                    assert_eq!(one_line_shown(&mut view, &what).1, row, "{what}");
                }
            }
        }
    }
}

#[test]
fn a_file_that_became_empty_has_the_cursor_on_line_1() {
    for name in ["doc.txt", "doc.rs", "doc.csv", "doc.md"] {
        for screen in SCREENS {
            for mode in [false, true] {
                let what = format!("{name} {screen:?} mode {mode}");
                let (mut view, _tmp) = saved_as(&lines(30), "", name, screen, mode, 21);
                let session = ok(&mut view, "session.info", json!({}));
                assert_eq!(session["location"]["pos"]["line"], 1, "{what}");
                assert_eq!(info(&mut view)["cursor"], 1, "{what}");
                assert_eq!(info(&mut view)["top"], 0, "{what}");
            }
        }
    }
}

/// Up to twenty lines, each blank or a word of its own.
fn text() -> impl Strategy<Value = String> {
    (prop::collection::vec(any::<bool>(), 0..20), any::<bool>()).prop_map(|(blank, last)| {
        let line = |(n, blank): (usize, &bool)| match blank {
            true => String::new(),
            false => format!("word{n}"),
        };
        let lines: Vec<String> = blank.iter().enumerate().map(line).collect();
        lines.join("\n") + if last { "\n" } else { "" }
    })
}

/// A jump to a line of `old` and a reload as `new`, with one line named
/// after each.
fn jumped_and_reloaded(
    name: &str,
    old: &str,
    new: &str,
    at: prop::sample::Index,
    small: bool,
    mode: bool,
) {
    let line = at.index(old.split_inclusive('\n').count().max(1)) + 1;
    let (mut view, _tmp) = viewer(old, name, SCREENS[usize::from(small)], mode);
    let path = path_of(&mut view);
    let to = json!({ "path": path, "line": line });
    // An empty file has no line to go to.
    if dispatch(&mut view, "nav.goto", to).is_ok() {
        one_line_shown(&mut view, "goto");
    }
    reload(&mut view, new);
    one_line_shown(&mut view, "reload");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn any_text_file_has_one_line_after_a_jump_and_a_reload(
        old in text(), new in text(), at: prop::sample::Index, small: bool, mode: bool,
    ) {
        jumped_and_reloaded("doc.txt", &old, &new, at, small, mode);
    }

    #[test]
    fn any_markdown_file_has_one_line_after_a_jump_and_a_reload(
        old in text(), new in text(), at: prop::sample::Index, small: bool, mode: bool,
    ) {
        jumped_and_reloaded("doc.md", &old, &new, at, small, mode);
    }
}
