//! Search, copying, the next heading, the contents pane and marks work in
//! markdown shown as it is written (markdown 6, markdown-as-written), on
//! the lines and the text of the file.

mod written_common;

use serde_json::{Value, json};
use written_common::*;

/// `target` is in the address of a link only, and `bold` between marks.
const LINK: &str = "See [the page](docs/target.md) for **bold** words.";

fn text() -> String {
    let filler = |from: usize| -> String {
        (from..from + 15)
            .map(|n| format!("filler {n}\n\n"))
            .collect()
    };
    format!(
        "---\ntitle: T\n---\n\n# First\n\n{}{LINK}\n\n## Second *part*\n\n{}\
         Third\n-----\n\n| a | b |\n|---|---|\n| c | d |\n\n{}# Last\n\nend\n",
        filler(0),
        filler(20),
        filler(40)
    )
}

#[track_caller]
fn line_of(needle: &str) -> u64 {
    let text = text();
    let at = text.lines().position(|line| line.contains(needle));
    at.unwrap_or_else(|| panic!("{needle:?} is not in the text")) as u64 + 1
}

fn all(marks: &[bool]) -> bool {
    !marks.is_empty() && marks.iter().all(|mark| *mark)
}

#[test]
fn a_match_that_only_the_source_draws_is_marked() {
    let mut v = written(&text());
    v.ok("search.start", json!({"pattern": "target"}));
    v.ok("search.accept", json!({}));
    assert_eq!(v.format(), as_written());
    assert_eq!(v.line(), line_of("target"));
    assert!(all(&v.marked("target")), "{:#?}", v.body());
    assert!(!v.marked("docs/").contains(&true), "only the match");
}

/// The marks are of the search, not of the view they were made in.
#[test]
fn the_marks_are_there_after_the_switch_either_way() {
    let mut v = viewer(&text());
    v.ok("search.start", json!({"pattern": "bold"}));
    v.ok("search.accept", json!({}));
    assert!(all(&v.marked("bold")), "the premise");
    v.write_out();
    v.assert_shows(LINK);
    assert!(all(&v.marked("bold")));
    assert!(!v.marked("**").contains(&true));
    v.render();
    assert!(all(&v.marked("bold")));
}

#[test]
fn next_and_previous_match_go_through_the_source() {
    let mut v = written(&text());
    v.ok(
        "search.start",
        json!({"pattern": "filler [24]4", "mode": "regex"}),
    );
    v.ok("search.accept", json!({}));
    assert_eq!(v.cursor_row(), "filler 24");
    v.press(&["n"]);
    assert_eq!(v.cursor_row(), "filler 44");
    v.press(&["N"]);
    assert_eq!(v.cursor_row(), "filler 24");
    assert_eq!(v.format(), as_written());
}

/// With the prompt, as a reader types it, and given up.
#[test]
fn a_search_typed_and_given_up_leaves_the_source_view() {
    let mut v = written(&text());
    v.go_to(7);
    let before = v.place();
    v.press(&["/", "b", "o", "l", "d"]);
    v.assert_written(LINK);
    v.press(&["esc"]);
    assert_eq!(v.place(), before);
    assert_eq!(v.format(), as_written());
}

#[test]
fn yank_copies_the_source_line() {
    let mut v = written(&text());
    v.go_to(line_of("target"));
    v.ok("sel.yank", json!({"target": "line"}));
    assert_eq!(copied().unwrap().trim_end_matches('\n'), LINK);
    // Wrapped over rows, it is the whole line still.
    let long = format!("a **b** {}", "word ".repeat(40));
    let mut v = written(&format!("{long}\n\nend\n"));
    v.ok("sel.yank", json!({"target": "line"}));
    assert_eq!(copied().unwrap().trim_end_matches('\n'), long);
}

#[test]
fn a_selection_is_the_text_of_the_file() {
    let text = text();
    let mut v = written(&text);
    let line = line_of("target");
    let start = text.find("[the page]").unwrap();
    let col = |offset: usize| offset - text.find(LINK).unwrap() + 1;
    v.ok("view.cursor", json!({"line": line, "col": col(start)}));
    v.ok("sel.start", json!({"mode": "char"}));
    let end = text.find(" for").unwrap();
    v.ok("view.cursor", json!({"line": line, "col": col(end) - 1}));
    let selected = v.ok("sel.get", json!({}));
    assert_eq!(selected["text"], "[the page](docs/target.md)");
    v.ok("sel.yank", json!({"target": "selection"}));
    assert_eq!(copied().unwrap(), "[the page](docs/target.md)");
}

#[test]
fn a_selection_of_lines_is_the_lines_of_the_file() {
    let mut v = written(&text());
    v.go_to(line_of("| a | b |"));
    v.ok("sel.start", json!({"mode": "line"}));
    v.ok(
        "view.goto",
        json!({"target": "row", "direction": "next", "count": 2}),
    );
    v.ok("sel.yank", json!({"target": "selection"}));
    let copied = copied().unwrap();
    assert_eq!(
        copied.trim_end_matches('\n'),
        "| a | b |\n|---|---|\n| c | d |"
    );
}

/// The headings are the markdown document's, not a source file's symbols.
#[test]
fn the_next_and_the_previous_heading() {
    let mut v = written(&text());
    v.ok("view.goto", json!({"target": "top"}));
    let mut step = |direction: &str| {
        v.ok(
            "view.goto",
            json!({"target": "heading", "direction": direction}),
        );
        assert_eq!(v.format(), as_written());
        (v.line(), v.cursor_row())
    };
    let at = |needle: &str, row: &str| (line_of(needle), row.to_owned());
    assert_eq!(step("next"), at("# First", "# First"));
    assert_eq!(step("next"), at("## Second", "## Second *part*"));
    assert_eq!(step("next"), at("Third", "Third"));
    assert_eq!(step("next"), at("# Last", "# Last"));
    assert_eq!(step("prev"), at("Third", "Third"));
    assert_eq!(step("prev"), at("## Second", "## Second *part*"));
}

#[test]
fn the_contents_pane_has_the_headings_and_goes_to_them() {
    let mut v = viewer(&text());
    v.ok("pane.open", json!({"name": "toc", "focus": true}));
    let pane = |v: &mut Viewer| -> Vec<String> {
        let rows = v.body();
        let left = |row: &String| row.chars().take(25).collect::<String>();
        rows.iter().map(left).collect()
    };
    let headings = |rows: &[String]| -> Vec<String> {
        ["First", "Second part", "Third", "Last"]
            .into_iter()
            .filter(|name| rows.iter().any(|row| row.contains(name)))
            .map(str::to_owned)
            .collect()
    };
    let rendered = headings(&pane(&mut v));
    assert_eq!(rendered.len(), 4, "the premise: {rendered:?}");
    v.write_out();
    v.settle();
    assert_eq!(headings(&pane(&mut v)), rendered);
    v.ok(
        "pane.find",
        json!({"name": "toc", "text": "Third", "direction": "next"}),
    );
    assert_eq!(v.line(), line_of("Third"));
    assert_eq!(v.format(), as_written());
    v.assert_shows("-----");
}

#[test]
fn a_mark_is_set_and_found_on_its_line_in_either_view() {
    let mut v = viewer(&text());
    let line = line_of("target");
    v.go_to(line);
    v.ok("mark.set", json!({"name": "r"}));
    v.write_out();
    v.go_to(line_of("filler 24"));
    v.ok("mark.set", json!({"name": "w"}));
    v.ok("view.goto", json!({"target": "bottom"}));
    v.ok("mark.jump", json!({"name": "r"}));
    assert_eq!((v.line(), v.cursor_row()), (line, LINK.to_owned()));
    assert_eq!(v.format(), as_written());
    v.ok("mark.jump", json!({"name": "w"}));
    assert_eq!(v.cursor_row(), "filler 24");
    v.render();
    v.ok("mark.jump", json!({"name": "r"}));
    v.ok("mark.jump", json!({"name": "w"}));
    assert_eq!(v.cursor_row(), "filler 24");
}

/// Where the reader is goes to the session as lines of the file.
#[test]
fn the_session_is_told_the_line_of_the_file() {
    let mut v = written(&text());
    v.go_to(line_of("| c | d |"));
    let told = |v: &mut Viewer| -> Value {
        v.ok("session.info", json!({}))["location"]["pos"]["line"].clone()
    };
    assert_eq!(told(&mut v), json!(line_of("| c | d |")));
    v.ok("view.scroll", json!({"unit": "line", "count": -1}));
    assert_eq!(told(&mut v), json!(line_of("| c | d |") - 1));
}
