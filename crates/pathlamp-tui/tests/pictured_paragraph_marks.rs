//! The change marks beside the picture of a formula that has a link definition
//! or a task's box written right before it (markdown 6,
//! text-beside-a-formula-has-its-row): the first row of the picture has the
//! mark of a line that is shown with it, and no other row has it. The same
//! while the room is empty, its size known and its picture not there yet.

#![cfg(unix)]

mod draw_common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::time::{Duration, Instant};

use draw_common::*;
use git_support::Repo;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;

const SIZE: Size = Size {
    width: 70,
    height: 20,
};

/// The rows of the picture of a formula.
const HIGH: usize = 3;

/// Turns the loop until no job of `command` runs.
fn ended(view: &mut EventLoop, command: &str) {
    let started = Instant::now();
    loop {
        let jobs = ok(view, "job.list", json!({}))["jobs"].clone();
        let mut jobs = jobs.as_array().unwrap().iter();
        if !jobs.any(|job| job["command"] == command && job["state"] == "running") {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{command}");
        std::thread::yield_now();
    }
}

/// The rows of the document as they are marked, a blank for one that is not,
/// once the file `committed` holds `changed` instead. Formulas have pictures
/// or, if not `there`, the sizes of them alone.
fn marks(committed: &str, changed: &str, there: bool) -> String {
    let mut repo = Repo::new("tui-marks-pictured");
    repo.write("f.md", committed.as_bytes());
    repo.commit("Add the file");
    repo.write("f.md", changed.as_bytes());
    let file = repo.path("f.md");
    let pictures = Pictures::default();
    for tex in ["x", "z"] {
        let size = (6, u16::try_from(HIGH).unwrap());
        if there {
            pictures.put(tex, size);
        } else {
            pictures.put_size(tex, size);
        }
    }
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    no_watch::unwatched(&mut session);
    pictures.size(&mut session);
    let client = Client::new_virtual(of_pictures(caps(false)));
    let mut view = EventLoop::new(session, client, SIZE);
    pictures.show(&mut view);
    view.open(&file, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    // Marks are for a repository that the reader has asked git about.
    ok(&mut view, "git.status", json!({}));
    ended(&mut view, "git.status");
    ok(&mut view, "doc.open", json!({ "path": file }));
    ended(&mut view, "git.marks");
    settle(&mut view);
    let shown = pictures_on(&mut view).len();
    let formulas = if there {
        changed.matches("$$").count() / 2
    } else {
        0
    };
    assert_eq!(shown, formulas, "the premise: {changed:?}");
    let rows = body(&mut view).into_iter();
    let marks: String = rows.map(|row| row.chars().next().unwrap_or(' ')).collect();
    marks.trim_end().to_owned()
}

#[track_caller]
fn assert_marks(committed: &str, changed: &str, expected: &str) {
    for there in [true, false] {
        for end in ["\n", "\r\n"] {
            let [before, after] = [committed, changed].map(|text| text.replace('\n', end));
            let got = marks(&before, &after, there);
            assert_eq!(got, expected, "{there}: {before:?} to {after:?}");
        }
    }
}

#[test]
fn a_changed_definition_has_its_mark_on_the_first_row_of_the_picture() {
    for (committed, changed, expected) in [
        ("[a]: b\n$$x$$\nc\n", "[a]: B\n$$x$$\nc\n", "~"),
        ("s\n\n[a]: b\n$$x$$\n", "s\n\n[a]: B\n$$x$$\n", "  ~"),
        ("[a]: b\n[c]: d\n$$x$$\n", "[a]: b\n[c]: D\n$$x$$\n", "~"),
        (
            "[a]:\n  b\n$$x$$\n$$z$$\n",
            "[a]:\n  B\n$$x$$\n$$z$$\n",
            "~",
        ),
        ("> [a]: b\n> $$x$$\n> c\n", "> [a]: B\n> $$x$$\n> c\n", "~"),
        ("- [a]: b\n  $$x$$\n  c\n", "- [a]: B\n  $$x$$\n  c\n", "~"),
        (
            "- s\n  - [a]: b\n    $$x$$\n",
            "- s\n  - [a]: B\n    $$x$$\n",
            " ~",
        ),
        // One more, and one less.
        ("[a]: b\n$$x$$\nc\n", "[a]: b\n[c]: d\n$$x$$\nc\n", "+"),
        ("[c]: d\n[a]: b\n$$x$$\n", "[a]: b\n$$x$$\n", "-"),
    ] {
        assert_marks(committed, changed, expected);
    }
}

/// The text under the picture has its own, on its own row.
#[test]
fn a_box_that_was_ticked_has_its_mark_on_the_first_row_of_the_picture() {
    for (committed, changed, expected) in [
        ("- [ ]\n  $$x$$\n  c\n", "- [x]\n  $$x$$\n  C\n", "~  ~"),
        (
            "- s\n  - [ ]\n    $$x$$\n    c\n",
            "- s\n  - [x]\n    $$x$$\n    C\n",
            " ~  ~",
        ),
        (
            "- [a]: b\n  [ ]\n  $$x$$\n  c\n",
            "- [a]: B\n  [ ]\n  $$x$$\n  C\n",
            "~  ~",
        ),
    ] {
        assert_marks(committed, changed, expected);
    }
}

#[test]
fn a_change_of_the_formula_or_of_the_text_under_it_has_its_mark_alone() {
    for (committed, changed, expected) in [
        ("[a]: b\n$$z$$\nc\n", "[a]: b\n$$x$$\nc\n", "~"),
        ("[a]: b\n$$x$$\nc\n", "[a]: b\n$$x$$\nC\n", "   ~"),
        ("[a]: b\n$$x$$\n$$z$$\n", "[a]: b\n$$x$$\n$$x$$\n", "   ~"),
    ] {
        assert_marks(committed, changed, expected);
    }
}
