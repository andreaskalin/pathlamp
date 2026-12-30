//! The viewer on a large file that a job parses: the text is there at once
//! and is read like any other, `reading…` stands on the status line, and the
//! parsed document takes its place by itself (release 5,
//! large-file-parsed-beside-the-loop, P128). The job is held.

mod large_file_common;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::json;

#[track_caller]
fn says(view: &mut EventLoop, word: &str) {
    let row = status(view);
    assert!(row.contains(word), "no {word:?}: {row:?}");
}

#[track_caller]
fn says_nothing(view: &mut EventLoop) {
    let row = status(view);
    for word in ["reading", "reloaded"] {
        assert!(!row.contains(word), "{word}: {row:?}");
    }
}

/// The first screen has the lines of the file as they are written.
#[track_caller]
fn first_screen_shows_the_text(name: &str, text: &str, drawn: &str) {
    let (_tmp, path) = project(name, text);
    for (glyphs, word) in [(Glyphs::Unicode, WORD), (Glyphs::Ascii, "reading...")] {
        let (mut view, _held) = held(&path, WIDE, glyphs);
        let screen = rows(&mut view);
        assert!(screen.iter().any(|row| row.contains(drawn)), "{screen:#?}");
        let row = screen.last().unwrap();
        assert!(row.contains(&format!("{word}  ")), "{row:?}");
    }
}

#[test]
fn the_first_screen_shows_the_text_of_a_table() {
    first_screen_shows_the_text("big.csv", &csv(), "3,name3,some words of 3,21.50,");
}

#[test]
fn the_first_screen_shows_the_text_of_markdown() {
    first_screen_shows_the_text("big.md", &markdown(), "## Part 1");
}

#[test]
fn the_first_screen_shows_the_text_of_source() {
    first_screen_shows_the_text("big.rs", &source(), "fn item_1() {");
}

#[test]
fn the_first_screen_shows_the_text_of_json() {
    first_screen_shows_the_text("big.json", &json_text(), "[{\"id\":0,\"label\":\"item 0\"}");
}

#[test]
fn the_first_screen_shows_the_text_of_coloured_output() {
    first_screen_shows_the_text("big.log", &coloured(), "step 3");
}

/// Keys, commands and the way to another document and back, all while the
/// job is held.
#[test]
fn keys_are_answered_while_the_file_is_read() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, _held) = held(&path, WIDE, Glyphs::Unicode);
    let first = rows(&mut view);
    keys(&mut view, &["j", "j", "j"]);
    assert_ne!(rows(&mut view), first);
    keys(&mut view, &["4", "0", "G"]);
    says(&mut view, "  40/");
    says(&mut view, WORD);
    key(&mut view, "G");
    says(&mut view, "100%");
    says(&mut view, WORD);
    let other = path.with_file_name("other.md");
    ok(&mut view, "doc.open", json!({"path": other}));
    let screen = rows(&mut view);
    assert!(screen.iter().any(|row| row.contains("body")), "{screen:#?}");
    says_nothing(&mut view);
    ok(&mut view, "nav.back", json!({}));
    says(&mut view, WORD);
    ok(&mut view, "doc.close", json!({}));
    says_nothing(&mut view);
}

/// The parsed document is on the screen after the job, without a key, as a
/// viewer shows it that parsed at once and was sent the same `steps`.
#[track_caller]
fn comes_by_itself(name: &str, text: &str, steps: &[&str]) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    keys(&mut view, steps);
    if let [line @ .., "G"] = steps {
        says(&mut view, &format!("  {}/", line.concat()));
    }
    release(&mut view, &held);
    assert_eq!(current(&mut view).1, json!(2), "not exchanged");
    quiet(&mut view);
    says_nothing(&mut view);
    let mut expected = at_once(&path, WIDE, Glyphs::Unicode);
    keys(&mut expected, steps);
    quiet(&mut expected);
    assert_eq!(rows(&mut view), rows(&mut expected));
    let place = |view: &mut EventLoop| ok(view, "view.cursor", json!({}));
    assert_eq!(place(&mut view), place(&mut expected));
}

#[test]
fn a_parsed_table_comes_by_itself() {
    comes_by_itself("big.csv", &csv(), &[]);
}

#[test]
fn parsed_markdown_comes_by_itself() {
    comes_by_itself("big.md", &markdown(), &[]);
}

#[test]
fn parsed_source_comes_by_itself() {
    comes_by_itself("big.rs", &source(), &[]);
}

#[test]
fn parsed_json_comes_by_itself_as_rows() {
    comes_by_itself("big.json", &json_text(), &[]);
}

#[test]
fn parsed_coloured_output_comes_by_itself() {
    comes_by_itself("big.log", &coloured(), &[]);
}

/// The reader has gone to a line and is still at it. (`G` with a count is a
/// jump to that line whatever the rows are.)
#[test]
fn the_parsed_table_is_shown_at_the_line_gone_to() {
    comes_by_itself("big.csv", &csv(), &["7", "0", "0", "G"]);
}

#[test]
fn the_parsed_source_is_shown_at_the_line_gone_to() {
    comes_by_itself("big.rs", &source(), &["2", "0", "2", "G"]);
}

/// The heading of a part of the markdown, far down.
#[test]
fn the_parsed_markdown_is_shown_at_the_line_gone_to() {
    let line = markdown().lines().position(|l| l == "## Part 300");
    let line = line.unwrap() + 1;
    let digits: Vec<String> = line.to_string().chars().map(String::from).collect();
    let mut steps: Vec<&str> = digits.iter().map(String::as_str).collect();
    steps.push("G");
    comes_by_itself("big.md", &markdown(), &steps);
}

/// What is selected in the text is selected in the parsed document: the text
/// is the same. (A reload of a changed file ends a selection.)
#[track_caller]
fn a_selection_stays(name: &str, text: &str, steps: &[&str], selected: &str) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    assert_eq!(current(&mut view), (json!("text"), json!(1)));
    keys(&mut view, steps);
    let before = ok(&mut view, "sel.get", json!({}));
    assert_eq!(before["text"], json!(selected));
    release(&mut view, &held);
    assert_eq!(current(&mut view).1, json!(2), "not exchanged");
    assert_eq!(ok(&mut view, "sel.get", json!({})), before);
}

/// `v` turns the cursor mode on, and a second one begins a selection.
#[test]
fn a_selection_by_characters_stays_in_source() {
    let steps = [
        "2", "G", "v", "v", "l", "l", "l", "l", "l", "l", "l", "l", "l",
    ];
    a_selection_stays("big.rs", &source(), &steps, "fn item_0(");
}

#[test]
fn a_selection_by_lines_stays_in_source() {
    let steps = ["2", "G", "V", "j"];
    let selected = "fn item_0() {\n    call(0);\n";
    a_selection_stays("big.rs", &source(), &steps, selected);
}

#[test]
fn a_selection_stays_in_markdown() {
    let steps = ["1", "3", "G", "v", "v", "l", "l", "l", "l"];
    a_selection_stays("big.md", &markdown(), &steps, "Words");
}

#[test]
fn a_selection_stays_in_a_table() {
    let steps = ["2", "G", "v", "v", "w", "w", "l", "l"];
    a_selection_stays("big.csv", &csv(), &steps, "1,nam");
}

/// First the text is read, then its rows are made: one word at a time.
#[test]
fn a_json_file_says_reading_and_then_formatting() {
    let (_tmp, path) = project("big.json", &json_text());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    held.formatting.close();
    let row = status(&mut view);
    assert!(row.contains(WORD), "{row:?}");
    assert!(!row.contains("formatt"), "{row:?}");
    release(&mut view, &held);
    let row = status(&mut view);
    assert!(row.contains("formatting…"), "{row:?}");
    assert!(!row.contains("reading"), "{row:?}");
    held.formatting.open();
    settle(&mut view, "doc.format");
    let row = status(&mut view);
    assert!(row.contains("formatted"), "{row:?}");
    says_nothing(&mut view);
}

/// The file is exchanged behind the document shown, which says nothing of
/// it; and is there on the way back.
#[test]
fn a_file_left_for_another_is_parsed_on_the_way_back() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    let other = path.with_file_name("other.md");
    ok(&mut view, "doc.open", json!({"path": other}));
    let before = rows(&mut view);
    release(&mut view, &held);
    assert_eq!(rows(&mut view), before);
    ok(&mut view, "nav.back", json!({}));
    let (kind, revision) = current(&mut view);
    assert_eq!((kind, revision), (json!("table"), json!(2)));
    says_nothing(&mut view);
    let mut expected = at_once(&path, WIDE, Glyphs::Unicode);
    assert_eq!(rows(&mut view), rows(&mut expected));
}

/// A reload that the reader asks for is one, and says so when the text read
/// again is there: after that of the opening.
#[test]
fn a_reload_while_the_file_is_read_says_reloaded() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    says(&mut view, WORD);
    ok(&mut view, "doc.reload", json!({}));
    let row = status(&mut view);
    assert!(!row.contains("reloaded"), "{row:?}");
    assert!(row.contains(WORD), "{row:?}");
    release(&mut view, &held);
    let row = status(&mut view);
    assert!(row.contains("reloaded"), "{row:?}");
    assert!(!row.contains("reading"), "{row:?}");
    assert_eq!(current(&mut view), (json!("table"), json!(3)));
}

/// The table of contents has nothing of a text, and the headings of the
/// parsed document without a key.
#[test]
fn the_table_of_contents_comes_with_the_parsed_document() {
    let (_tmp, path) = project("big.md", &markdown());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    let screen = rows(&mut view);
    let heading = |row: &&String| row.matches("Part 7").count() == 1;
    assert_eq!(screen.iter().filter(heading).count(), 0, "{screen:#?}");
    release(&mut view, &held);
    let screen = rows(&mut view);
    assert_eq!(screen.iter().filter(heading).count(), 1, "{screen:#?}");
}
