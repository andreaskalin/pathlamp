//! The change marks of a large file are those of its text, which the parsed
//! document has too: they stay in their column over the exchange, until the
//! parsed document's own have come (release 5,
//! large-file-parsed-beside-the-loop, R5).

#![cfg(unix)]

#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
mod large_file_common;

use std::path::Path;

use git_support::Repo;
use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::json;

const MARKS: &str = "git.marks";

fn paragraphs() -> String {
    repeated(|n| format!("# Part {n}\nWords of *part* {n}.\n\nMore of {n}.\n\n"))
}

fn marked_row(row: &str) -> bool {
    // A blank row may have one: it is cut after the mark.
    row.starts_with('~') || row.contains("│~")
}

/// A viewer on a file whose line 2 was changed since the commit, which is
/// being read, its mark shown.
struct Marked {
    view: EventLoop,
    held: Held,
    /// The `git.marks` jobs; open until a test closes it.
    marking: Gate,
    path: String,
    repo: Repo,
}

fn marked(name: &str, text: &str) -> Marked {
    let mut repo = Repo::new("tui-large-file-marks");
    repo.write(name, text.replacen('\n', "\nbefore: ", 1).as_bytes());
    repo.commit("Add the file");
    repo.write(name, text.as_bytes());
    let path = repo.path(name);
    let (mut view, held) = held(Path::new(&path), WIDE, Glyphs::Unicode);
    let marking = Gate::default();
    view.session_mut().hold_git_marks(marking.hook());
    ok(&mut view, "git.status", json!({}));
    settle(&mut view, "git.status");
    ok(&mut view, "doc.open", json!({ "path": path }));
    settle(&mut view, MARKS);
    let mut marked = Marked {
        view,
        held,
        marking,
        path,
        repo,
    };
    assert_eq!(current(&mut marked.view).1, json!(1), "the premise");
    assert_eq!(marked.marks(), 1, "the premise: {:#?}", marked.text());
    marked
}

impl Marked {
    /// The rows of the document.
    fn text(&mut self) -> Vec<String> {
        let mut rows = rows(&mut self.view);
        rows.pop();
        rows
    }

    /// How many rows have a mark.
    fn marks(&mut self) -> usize {
        self.text().iter().filter(|row| marked_row(row)).count()
    }

    fn marks_come(&mut self) {
        self.marking.open();
        settle(&mut self.view, MARKS);
    }
}

#[test]
fn no_column_of_the_source_moves_at_the_exchange() {
    let mut file = marked("big.rs", &source());
    let before = file.text();
    file.marking.close();
    release(&mut file.view, &file.held);
    assert_eq!(current(&mut file.view).1, json!(2), "not exchanged");
    assert_eq!(file.text(), before, "until its own marks come");
    file.marks_come();
    assert_eq!(file.text(), before, "with its own marks");
}

#[test]
fn the_marks_stay_on_markdown_until_its_own_come() {
    let mut file = marked("big.md", &paragraphs());
    file.marking.close();
    release(&mut file.view, &file.held);
    assert_eq!(current(&mut file.view), (json!("markdown"), json!(2)));
    let exchanged = file.text();
    assert_eq!(file.marks(), 1, "{exchanged:#?}");
    file.marks_come();
    assert_eq!(file.text(), exchanged);
}

/// The marks of the parsed document are those shown once they are there:
/// here none is left.
#[test]
fn the_marks_of_the_parsed_document_take_their_place() {
    let mut file = marked("big.md", &paragraphs());
    file.repo.commit("Take the change");
    file.marking.close();
    release(&mut file.view, &file.held);
    assert_eq!(file.marks(), 1);
    file.marks_come();
    assert_eq!(file.marks(), 0);
}

/// A table has marks too, on the rows of the records that changed: here
/// the first under the header, which is line 2 of the text.
#[test]
fn the_marks_stay_on_a_table_until_its_own_come() {
    let mut file = marked("big.csv", &csv());
    file.marking.close();
    release(&mut file.view, &file.held);
    assert_eq!(current(&mut file.view), (json!("table"), json!(2)));
    let exchanged = file.text();
    let changed: Vec<&String> = exchanged.iter().filter(|row| marked_row(row)).collect();
    assert_eq!(changed.len(), 1, "{exchanged:#?}");
    assert!(changed[0].contains("name1 "), "{exchanged:#?}");
    file.marks_come();
    assert_eq!(file.text(), exchanged);
}

/// The marks of a text that was read again are not known until its job ends.
#[test]
fn a_reload_after_the_exchange_has_no_marks_until_its_own_come() {
    let mut file = marked("big.md", &paragraphs());
    release(&mut file.view, &file.held);
    settle(&mut file.view, MARKS);
    file.marking.close();
    let path = file.path.clone();
    ok(&mut file.view, "doc.reload", json!({ "path": path }));
    settle(&mut file.view, READ);
    assert_eq!(current(&mut file.view).1, json!(3));
    assert_eq!(file.marks(), 0);
    file.marks_come();
    assert_eq!(file.marks(), 1);
}

/// The file is exchanged behind the directory pane, and has its own marks
/// there: the text that is still shown keeps its column.
#[test]
fn the_marks_stay_beside_the_directory_pane() {
    let mut file = marked("big.rs", &source());
    ok(&mut file.view, "pane.open", json!({"name": "dir"}));
    ok(&mut file.view, "pane.focus", json!({"name": "dir"}));
    let before = file.text();
    release(&mut file.view, &file.held);
    settle(&mut file.view, MARKS);
    assert_eq!(file.text(), before);
}
