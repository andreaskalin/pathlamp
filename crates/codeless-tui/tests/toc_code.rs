//! The contents pane for a source file: its definitions as
//! `doc.outline` gives them once the highlighting job has finished,
//! `view.goto target=heading` stepping through them, and `pane.filter`
//! and `pane.find` on their names.
//!
//! The viewer is 60 columns by 14 rows; the pane is what stands left of
//! the divider, below its title row.

mod token_colours_common;

use std::time::{Duration, Instant};

use codeless_tui::Event;
use serde_json::{Value, json};
use token_colours_common::{Viewer, viewing};

const FIXTURE: &str = include_str!("../../../fixtures/code/symbols.rs");

/// Two classes with methods, and a function.
const NESTED: &str = include_str!("../../../fixtures/code/nested.py");

const SHAPES: &str = "\
fn display() {}

fn other() {}

fn distance() {}

fn last() {}
";

fn fixture() -> Viewer {
    viewing(&[("symbols.rs", FIXTURE)])
}

/// The definitions `doc.outline` gives, as `(name, line)`, once the
/// job has finished and the session has the symbols.
fn definitions(viewer: &mut Viewer) -> Vec<(String, u64)> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let outline = viewer.ok("doc.outline", json!({}));
        if outline["complete"] == true {
            return outline["headings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|h| {
                    (
                        h["text"].as_str().unwrap().to_owned(),
                        h["location"]["pos"]["line"].as_u64().unwrap(),
                    )
                })
                .collect();
        }
        assert!(Instant::now() < deadline, "the outline never completed");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The pane's rows, marker column included, trailing blanks trimmed,
/// without the empty ones.
fn rows(viewer: &mut Viewer) -> Vec<String> {
    viewer
        .lines()
        .iter()
        .skip(2)
        .take(11)
        .map(|row| row.split('│').next().unwrap_or("").trim_end().to_owned())
        .filter(|row| !row.is_empty())
        .collect()
}

/// The names of `rows`, without the marker column, the indent and the
/// fold glyph of an entry with entries below it.
fn names(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let name: String = row.chars().skip(1).collect();
            let name = name.trim();
            ["▾ ", "▸ "]
                .iter()
                .find_map(|glyph| name.strip_prefix(glyph))
                .unwrap_or(name)
                .to_owned()
        })
        .collect()
}

fn selected(viewer: &mut Viewer) -> Vec<String> {
    names(
        &rows(viewer)
            .into_iter()
            .filter(|row| row.starts_with('>'))
            .collect::<Vec<_>>(),
    )
}

fn line(viewer: &mut Viewer) -> u64 {
    viewer.ok("view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap()
}

/// Puts the cursor on the first definition, as a reader who has
/// stepped there.
fn on_first(viewer: &mut Viewer, defined: &[(String, u64)]) {
    viewer.ok(
        "view.goto",
        json!({"target": "line", "value": defined[0].1}),
    );
}

fn next(viewer: &mut Viewer, count: u64) -> Result<Value, Value> {
    viewer.dispatch(
        "view.goto",
        json!({"target": "heading", "direction": "next", "count": count}),
    )
}

#[test]
fn the_pane_lists_the_definitions_one_per_row_in_source_order_with_the_first_selected() {
    let mut viewer = fixture();
    viewer.ok("pane.open", json!({"name": "toc"}));
    let defined = definitions(&mut viewer);
    assert!(defined.len() >= 4, "{defined:?}");
    let listed = rows(&mut viewer);
    assert!(!listed.is_empty());
    let expected: Vec<String> = defined.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(
        names(&listed)[..expected.len().min(listed.len())],
        expected[..expected.len().min(listed.len())]
    );
    assert!(
        selected(&mut viewer).is_empty(),
        "above the first definition"
    );
    on_first(&mut viewer, &defined);
    assert_eq!(selected(&mut viewer), [expected[0].clone()]);
}

#[test]
fn before_the_job_has_finished_the_pane_is_empty() {
    let mut viewer = fixture();
    viewer.ok("pane.open", json!({"name": "toc"}));
    let before = viewer.ok("doc.outline", json!({}))["complete"] == true;
    let listed = rows(&mut viewer);
    let after = viewer.ok("doc.outline", json!({}))["complete"] == true;
    if !before && !after {
        assert!(listed.is_empty(), "{listed:?}");
    }
    let defined = definitions(&mut viewer);
    assert!(!defined.is_empty());
    assert!(!rows(&mut viewer).is_empty());
}

#[test]
fn heading_motion_steps_through_the_definitions_and_the_selection_follows() {
    let mut viewer = fixture();
    viewer.ok("pane.open", json!({"name": "toc"}));
    let defined = definitions(&mut viewer);
    assert!(defined.len() >= 4);
    next(&mut viewer, 1).unwrap();
    assert_eq!(line(&mut viewer), defined[0].1, "from the top of the file");
    on_first(&mut viewer, &defined);
    next(&mut viewer, 1).unwrap();
    assert_eq!(line(&mut viewer), defined[1].1);
    assert_eq!(selected(&mut viewer), [defined[1].0.clone()]);
    next(&mut viewer, 2).unwrap();
    assert_eq!(line(&mut viewer), defined[3].1);
    assert_eq!(selected(&mut viewer), [defined[3].0.clone()]);
    viewer
        .dispatch(
            "view.goto",
            json!({"target": "heading", "direction": "prev"}),
        )
        .unwrap();
    assert_eq!(line(&mut viewer), defined[2].1);
    assert_eq!(selected(&mut viewer), [defined[2].0.clone()]);
}

#[test]
fn vi_and_emacs_keys_step_through_the_definitions() {
    for (name, forward, back) in [("vi", "] ]", "[ ["), ("emacs", "]", "[")] {
        let mut viewer = fixture();
        viewer.ok("keys.profile", json!({"name": name}));
        let defined = definitions(&mut viewer);
        on_first(&mut viewer, &defined);
        viewer.key(forward);
        assert_eq!(line(&mut viewer), defined[1].1, "{name}");
        viewer.key(forward);
        assert_eq!(line(&mut viewer), defined[2].1, "{name}");
        viewer.key(back);
        assert_eq!(line(&mut viewer), defined[1].1, "{name}");
    }
}

#[test]
fn j_and_k_in_the_pane_step_through_the_definitions_in_vi_and_emacs() {
    for name in ["vi", "emacs"] {
        let mut viewer = fixture();
        viewer.ok("keys.profile", json!({"name": name}));
        let defined = definitions(&mut viewer);
        viewer.ok("pane.open", json!({"name": "toc"}));
        on_first(&mut viewer, &defined);
        viewer.key("j");
        viewer.key("j");
        viewer.key("j");
        assert_eq!(line(&mut viewer), defined[3].1, "{name}");
        viewer.key("k");
        assert_eq!(line(&mut viewer), defined[2].1, "{name}");
    }
}

#[test]
fn filtering_narrows_the_rows_to_the_names_containing_the_text() {
    let mut viewer = viewing(&[("shapes.rs", SHAPES)]);
    viewer.ok("pane.open", json!({"name": "toc"}));
    let defined = definitions(&mut viewer);
    assert_eq!(defined.len(), 4, "{defined:?}");
    viewer.ok("pane.filter", json!({"text": "dis"}));
    assert_eq!(names(&rows(&mut viewer)), ["display", "distance"]);
    viewer.ok("pane.filter", json!({"text": ""}));
    assert_eq!(names(&rows(&mut viewer)).len(), 4);
}

#[test]
fn finding_steps_between_the_names_containing_the_text() {
    let mut viewer = fixture();
    viewer.ok("pane.open", json!({"name": "toc"}));
    let defined = definitions(&mut viewer);
    let hits: Vec<u64> = defined
        .iter()
        .filter(|(name, _)| name.contains("al"))
        .map(|(_, line)| *line)
        .collect();
    assert!(hits.len() >= 2, "{defined:?}");
    for hit in hits.iter().chain(hits.iter().take(1)) {
        viewer.ok("pane.find", json!({"text": "al", "direction": "next"}));
        assert_eq!(line(&mut viewer), *hit);
    }
}

#[test]
fn heading_motion_at_the_last_definition_is_as_at_the_last_heading_of_markdown() {
    let mut viewer = fixture();
    let defined = definitions(&mut viewer);
    viewer.ok(
        "view.goto",
        json!({"target": "line", "value": defined.last().unwrap().1}),
    );
    let info = viewer.ok("view.info", json!({}));
    let source = next(&mut viewer, 1);

    let mut markdown = viewing(&[("doc.md", "text\n\n# Only\n")]);
    markdown.ok("view.goto", json!({"target": "line", "value": 3}));
    let reference = next(&mut markdown, 1);

    assert_eq!(
        source.is_ok(),
        reference.is_ok(),
        "{source:?} {reference:?}"
    );
    assert_eq!(viewer.ok("view.info", json!({})), info);
}

#[test]
fn heading_motion_in_a_source_file_with_no_definitions_is_as_in_markdown_with_no_headings() {
    let mut viewer = viewing(&[("empty.rs", "// nothing here\n")]);
    definitions(&mut viewer);
    let source = next(&mut viewer, 1);
    let mut markdown = viewing(&[("doc.md", "just text\n")]);
    let reference = next(&mut markdown, 1);
    assert_eq!(
        source.is_ok(),
        reference.is_ok(),
        "{source:?} {reference:?}"
    );
}

#[test]
fn a_text_document_has_an_empty_pane() {
    let mut viewer = viewing(&[("notes.txt", "one\n\ntwo\n")]);
    viewer.ok("pane.open", json!({"name": "toc"}));
    viewer.ok("view.info", json!({}));
    assert!(rows(&mut viewer).is_empty());
}

#[test]
fn a_markdown_document_after_a_source_one_lists_its_headings() {
    let mut viewer = fixture();
    viewer.ok("pane.open", json!({"name": "toc"}));
    definitions(&mut viewer);
    let other = viewer.dir.join("doc.md");
    std::fs::write(&other, "# One\n\ntext\n\n## Two\n").unwrap();
    viewer.ok("doc.open", json!({"path": other.to_str().unwrap()}));
    assert_eq!(names(&rows(&mut viewer)), ["One", "Two"]);
    assert!(rows(&mut viewer)[0].contains("▾ One"));
}

#[test]
fn block_motion_in_a_source_file_steps_blocks_not_definitions() {
    let mut viewer = viewing(&[("notes.rs", "fn one() {}\n\n// a remark\n\nfn two() {}\n")]);
    let defined = definitions(&mut viewer);
    assert_eq!(defined, [("one".to_owned(), 1), ("two".to_owned(), 5)]);
    viewer.ok("view.goto", json!({"target": "block", "direction": "next"}));
    assert_eq!(line(&mut viewer), 3, "the remark is the next block");
}

#[test]
fn the_pane_lists_the_definitions_of_a_job_collected_before_any_command_ran() {
    let mut viewer = fixture();
    let session = viewer.view.session_mut();
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    let job = jobs["jobs"][0]["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(Duration::from_secs(60)))
        .unwrap();
    viewer.ok("pane.open", json!({"name": "toc"}));
    assert!(!rows(&mut viewer).is_empty());
}

/// No command and no key goes through the loop: the job's worker wakes
/// it, and the frames it then draws are all there is to see.
#[test]
fn the_pane_fills_when_the_job_finishes_with_no_key_pressed() {
    let source = format!("// top\n{}fn far_below() {{}}\n", "\n".repeat(30));
    let mut viewer = viewing(&[("far.rs", &source)]);
    viewer
        .view
        .session_mut()
        .dispatch("pane.open", json!({"name": "toc"}))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        // A frame is asked for, so that a turn never waits for an event.
        viewer.view.sender().send(Event::Resumed).unwrap();
        viewer.view.turn().unwrap();
        let drawn: Vec<u8> = viewer
            .view
            .front_end()
            .redraws()
            .iter()
            .flat_map(|redraw| redraw.bytes.clone())
            .collect();
        if String::from_utf8_lossy(&drawn).contains("far_below") {
            return;
        }
        assert!(Instant::now() < deadline, "the pane never filled");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Where a row's text starts, after the marker column, the indent and
/// the fold glyph, and the text.
fn placed(row: &str) -> (usize, String) {
    let rest: String = row.chars().skip(1).collect();
    let text = rest.trim_start_matches(' ');
    let indent = rest.chars().count() - text.chars().count();
    match text.strip_prefix("▾ ").or_else(|| text.strip_prefix("▸ ")) {
        Some(name) => (indent + 2, name.to_owned()),
        None => (indent, text.to_owned()),
    }
}

fn placed_rows(viewer: &mut Viewer) -> Vec<(usize, String)> {
    rows(viewer).iter().map(|row| placed(row)).collect()
}

/// With tree-sitter the methods of the Python fixture are a level
/// inside their class, fold with it and are stepped through one by
/// one; without it, the list is flat, as in milestone 2. Which build
/// this is, the outline's `source` says.
#[test]
fn the_methods_of_a_python_class_are_indented_under_it_and_fold_with_it() {
    let mut viewer = viewing(&[("nested.py", NESTED)]);
    viewer.ok("pane.open", json!({"name": "toc"}));
    let defined = definitions(&mut viewer);
    let names: Vec<&str> = defined.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Reader", "__init__", "read", "Writer", "__init__", "write", "close", "main"
        ]
    );
    let placed = placed_rows(&mut viewer);
    let source = viewer.ok("sym.outline", json!({}))["source"].clone();
    if source == "scopes" {
        assert!(placed.iter().all(|(at, _)| *at == 2), "flat: {placed:?}");
        return;
    }
    assert_eq!(source, "tree-sitter");
    let at: Vec<usize> = placed.iter().map(|(at, _)| *at).collect();
    assert_eq!(at, [2, 4, 4, 2, 4, 4, 4, 2], "{placed:?}");

    let slug = viewer.ok("doc.outline", json!({}))["headings"][0]["slug"].clone();
    viewer.ok("toc.collapse", json!({"slug": slug}));
    let folded: Vec<String> = placed_rows(&mut viewer)
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    assert_eq!(
        folded,
        ["Reader", "Writer", "__init__", "write", "close", "main"]
    );
    assert!(
        rows(&mut viewer)[0].contains("▸ Reader"),
        "{:?}",
        rows(&mut viewer)
    );
    viewer.ok("toc.expand", json!({"slug": slug}));

    on_first(&mut viewer, &defined);
    next(&mut viewer, 1).unwrap();
    assert_eq!(line(&mut viewer), defined[1].1, "the class's first method");
    viewer.ok("keys.profile", json!({"name": "vi"}));
    for method in &defined[2..4] {
        viewer.key("] ]");
        assert_eq!(line(&mut viewer), method.1, "{}", method.0);
    }
}
