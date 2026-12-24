//! Shared by the tests of change marks in a file closed and opened again
//! (release 2, marks-after-reopen): `f.txt` in a repository, its marks
//! shown, then closed, perhaps changed on disk, and come back to. The
//! `git.marks` job of the text come back to is held at a gate after it
//! has compared, so that the screen is looked at before it ends and
//! after.
#![allow(dead_code, unused_imports)]

#[path = "../../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
#[path = "../job_gate_common/mod.rs"]
mod job_gate_common;

pub use git_support::Repo;
pub use job_gate_common::{Gate, batch, ok, rows, settle};
use pathlamp_term::ColorDepth;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

const COMMAND: &str = "git.marks";

/// `f.txt` as committed.
const COMMITTED: &str = "alpha\nbravo\ncharlie\ndelta\necho\n";
/// What the file holds when it is first shown: line 2 changed.
pub const FIRST: &str = "alpha\nBRAVO\ncharlie\ndelta\necho\n";
/// What it holds when reloaded before it is closed: lines 2 and 3.
pub const RELOADED: &str = "alpha\nBRAVO\nCHARLIE\ndelta\necho\n";
/// What is written while it is closed: line 4 alone.
pub const AFTER: &str = "alpha\nbravo\ncharlie\nDELTA\necho\n";

/// How the reader comes back to the closed file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// `doc.open`.
    Open,
    /// Closed behind the directory pane, then `doc.open`.
    PaneOpen,
    /// Closed behind the directory pane, then `pane.close`.
    PaneClose,
    /// `nav.back` from another file.
    Back,
}

/// One request a command, or the close and the way back in one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Requests {
    Several,
    One,
}

pub struct Marked {
    pub view: EventLoop,
    pub repo: Repo,
    pub file: String,
    pub gate: Gate,
}

/// A viewer on `f.txt`, changed in line 2, its mark shown, with `g.txt`
/// gone to and back from, so that the history has both.
pub fn marked() -> Marked {
    let mut repo = Repo::new("tui-marks-reopen");
    repo.write("f.txt", COMMITTED.as_bytes());
    repo.write("g.txt", b"golf\n");
    repo.commit("Add the files");
    repo.write("f.txt", FIRST.as_bytes());
    let file = repo.path("f.txt");
    let gate = Gate::default();
    let mut session = job_gate_common::session();
    session.hold_git_marks(gate.hook());
    let view = job_gate_common::viewing(session, &file, ColorDepth::Rgb);
    let mut marked = Marked {
        view,
        repo,
        file,
        gate,
    };
    let job = ok(&mut marked.view, "git.status", json!({}))["job"].clone();
    settle(&mut marked.view, "git.status");
    let status = ok(&mut marked.view, "job.status", json!({ "job": job }));
    assert_eq!(status["state"], "done", "{status}");
    let file = marked.file.clone();
    ok(&mut marked.view, "doc.open", json!({ "path": file }));
    settle(&mut marked.view, COMMAND);
    assert_eq!(marked.marks(), ["~ BRAVO"], "the premise");
    marked
}

/// The lines of `f.txt` the rows show with a mark, each as `~ BRAVO`.
pub fn marks_in(rows: &[String]) -> Vec<String> {
    let words = [
        "alpha", "bravo", "BRAVO", "charlie", "CHARLIE", "delta", "DELTA", "echo",
    ];
    let mut found = Vec::new();
    for row in rows {
        for word in words {
            for mark in ["+", "~", "-"] {
                let marked = format!("{mark} {word}");
                if row.contains(&marked) {
                    found.push(marked);
                }
            }
        }
    }
    found
}

fn lines_of(text: &str) -> Vec<String> {
    rows_of(text)
        .iter()
        .zip(rows_of(COMMITTED))
        .filter(|(now, then)| **now != *then)
        .map(|(now, _)| format!("~ {now}"))
        .collect()
}

fn rows_of(text: &str) -> Vec<&str> {
    text.lines().collect()
}

impl Marked {
    pub fn marks(&mut self) -> Vec<String> {
        marks_in(&rows(&mut self.view))
    }

    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        ok(&mut self.view, method, params)
    }

    pub fn open_and_focus_pane(&mut self) {
        self.ok("pane.open", json!({"name": "dir"}));
        self.ok("pane.focus", json!({"name": "dir"}));
        let info = self.ok("session.info", json!({}));
        assert_ne!(info["current"], self.file.as_str(), "the premise: {info}");
    }
}

/// Shows the file, reloads it changed when `reload`, closes it, writes
/// another change when `change`, and comes back by `way`. Until the job
/// of the text come back to has ended, no mark is shown that is not one
/// of that text's; then exactly those are.
pub fn reopened(reload: bool, change: bool, way: Way, requests: Requests) {
    let mut f = marked();
    let mut text = FIRST;
    let file = f.file.clone();
    if reload {
        text = RELOADED;
        f.repo.write("f.txt", text.as_bytes());
        f.ok("doc.reload", json!({ "path": file }));
        settle(&mut f.view, COMMAND);
        assert_eq!(f.marks(), lines_of(text), "the premise");
    }
    if way == Way::Back {
        let other = f.repo.path("g.txt");
        f.ok("doc.open", json!({ "path": other }));
    }
    if matches!(way, Way::PaneOpen | Way::PaneClose) {
        f.open_and_focus_pane();
    }
    if change {
        text = AFTER;
    }
    let close = ("doc.close", json!({ "path": file }));
    let back = match way {
        Way::Open | Way::PaneOpen => ("doc.open", json!({ "path": file })),
        Way::PaneClose => ("pane.close", json!({"name": "dir"})),
        Way::Back => ("nav.back", json!({})),
    };
    let wanted = lines_of(text);
    let only_wanted = |shown: &[String], rows: &[String]| {
        assert!(
            shown.iter().all(|mark| wanted.contains(mark)),
            "marks of another text while the job runs: {rows:#?}"
        );
    };
    let shows_text = |rows: &[String]| {
        assert!(
            text.lines()
                .all(|line| rows.iter().any(|row| row.contains(line))),
            "the premise, the file as it is now is shown: {rows:#?}"
        );
    };
    f.gate.close();
    let seen: Vec<String> = match requests {
        Requests::Several => {
            f.ok(close.0, close.1);
            if change {
                f.repo.write("f.txt", text.as_bytes());
            }
            f.ok(back.0, back.1);
            rows(&mut f.view)
        }
        Requests::One => {
            if change {
                f.repo.write("f.txt", text.as_bytes());
            }
            let mut answers = batch(&mut f.view, &[close, back, ("view.render", json!({}))]);
            serde_json::from_value(answers[2]["lines"].take()).unwrap()
        }
    };
    shows_text(&seen);
    only_wanted(&marks_in(&seen), &seen);
    f.gate.open();
    settle(&mut f.view, COMMAND);
    let seen = rows(&mut f.view);
    shows_text(&seen);
    assert_eq!(marks_in(&seen), wanted, "once the job has ended: {seen:#?}");
}
