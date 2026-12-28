//! A line that shows nothing between two pictures of formulas has a row, so
//! its change mark is seen and the reader can go to it (markdown 6,
//! text-beside-a-formula-has-its-row).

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

#[test]
fn a_new_line_that_shows_nothing_has_its_mark_between_the_pictures() {
    for there in [true, false] {
        for line in ["\\", "&#32;"] {
            let changed = format!("$$x$$\n{line}\n$$z$$\n");
            let got = marks("$$x$$\n$$z$$\n", &changed, there);
            assert_eq!(got, "   +", "{there}: {changed:?}");
        }
    }
}

#[test]
fn the_reader_can_go_to_a_line_that_shows_nothing_between_the_pictures() {
    for line in ["\\", "&#32;"] {
        let pictures = Some(Pictures::of([("x", (6, 3)), ("z", (6, 3))]));
        let setup = Setup {
            pictures,
            ..Setup::default()
        };
        let mut v = viewer(&format!("$$x$$\n{line}\n$$z$$\n"), setup);
        settle(&mut v.view);
        assert_eq!(pictures_on(&mut v.view).len(), 2, "the premise");
        let to = json!({"target": "line", "value": 2});
        ok(&mut v.view, "view.goto", to);
        let at = ok(&mut v.view, "view.cursor", json!({}));
        assert_eq!(at["index"], 3, "{line:?}: {at}");
    }
}
