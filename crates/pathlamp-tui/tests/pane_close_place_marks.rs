//! Change marks that arrive while the directory pane or the help is
//! shown (pane-close-place, release 2): the mark column takes two cells
//! from the text, so the file is laid out again with other wrapping, in
//! the area beside the pane or unseen behind the help. Coming back then
//! shows what a viewer shows that had the marks and looked at neither:
//! the text left, on its row of the screen. The other new layouts are in
//! `pane_close_place.rs` and `pane_close_place_cases.rs`.
//!
//! The option `git.marks` is turned on once the pane or the help is
//! shown, so that the marks cannot arrive before it, and the test goes on
//! when they have: each wait is for an event of the loop, not for a time,
//! and gives up after a generous one.

#![cfg(unix)]

#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use git_support::Repo;
use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 30,
    height: 12,
};

/// How long a git command may take before [`Viewer::wait_git`] gives up,
/// as in the other git tests of the crate.
const TIMEOUT: Duration = Duration::from_secs(20);

/// The cursor's character: the last of a 57-character line, on its
/// second row at 30 columns and on its third at 28 (the mark column
/// takes two).
const COL: usize = 57;
const START: (usize, usize) = (3, COL);

/// Three long lines (the cursor is on the third), `plain 4` to `plain
/// 40`, `zebra target` and four more plain lines.
fn text() -> String {
    let mut text = String::new();
    for n in 1..=3 {
        text.push_str(&format!(
            "L{n} aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk\n"
        ));
    }
    for n in 4..=40 {
        text.push_str(&format!("plain {n}\n"));
    }
    text.push_str("zebra target\n");
    for n in 42..=45 {
        text.push_str(&format!("plain {n}\n"));
    }
    text
}

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// What the reader sees: the row and the line the cursor is on, the line
/// the session has it on, the top and the rows of the screen (not the
/// breadcrumbs, nor the status row, which names the temporary directory).
#[derive(Debug, PartialEq)]
struct Seen {
    index: usize,
    line: usize,
    session_line: usize,
    top: usize,
    rows: Vec<String>,
}

impl Seen {
    fn screen_row(&self) -> usize {
        self.index - self.top
    }
}

struct Viewer {
    view: EventLoop,
    finished: Receiver<Published>,
    _repo: Repo,
}

impl Viewer {
    fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
        }
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params.clone())
            .unwrap_or_else(|error| panic!("{method} {params}: {error}"))
    }

    /// Dispatches commands until the git command `wanted` picks by its
    /// `git.finished` has ended, `what` it is; gives up after [`TIMEOUT`],
    /// naming it and the `git.finished` events that came instead. Each
    /// command's turn collects the jobs that finished, and the view takes
    /// what came at a dispatch.
    fn wait_git(&mut self, what: &str, wanted: impl Fn(&Value) -> bool) {
        let give_up = Instant::now() + TIMEOUT;
        let mut seen = Vec::new();
        loop {
            self.ok("job.list", json!({}));
            for event in self.finished.try_iter() {
                assert_ne!(event.data["state"], "error", "{}", event.data);
                if wanted(&event.data) {
                    self.ok("job.list", json!({}));
                    return;
                }
                seen.push(event.data);
            }
            assert!(
                Instant::now() < give_up,
                "no git.finished for {what} in {TIMEOUT:?}; came instead: {seen:#?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Turns `git.marks` on and waits for the marks of `path` as it is.
    fn marks_on(&mut self, path: &str) {
        let on = json!({ "name": "git.marks", "value": true });
        self.ok("config.set", on);
        let revision = self.ok("doc.info", json!({ "path": path }))["revision"].clone();
        let what = format!("git.marks done for {path} at revision {revision}");
        self.wait_git(&what, |data| {
            data["command"] == "git.marks"
                && data["state"] == "done"
                && data["result"]["path"] == path
                && data["result"]["revision"] == revision
        });
    }

    fn seen(&mut self) -> Seen {
        let number = |value: &Value| usize::try_from(value.as_u64().unwrap()).unwrap();
        let at = self.ok("view.cursor", json!({}));
        let info = self.ok("session.info", json!({}));
        let rows = self.ok("view.render", json!({}))["lines"].clone();
        let mut rows: Vec<String> = serde_json::from_value(rows).unwrap();
        rows.pop();
        rows.remove(0);
        Seen {
            index: number(&at["index"]),
            line: number(&at["line"]),
            session_line: number(&info["location"]["pos"]["line"]),
            top: number(&self.ok("view.info", json!({}))["top"]),
            rows,
        }
    }
}

/// A viewer on a file of a repository whose work tree has a changed
/// line, git asked about, the option `git.marks` off (so no marks yet),
/// no reload but the test's own, and the cursor on [`START`].
fn fixture(name: &str) -> (Viewer, String) {
    let mut repo = Repo::new(name);
    repo.write(
        "f.txt",
        text().replace("plain 20\n", "plain twenty\n").as_bytes(),
    );
    repo.commit("Add the file");
    repo.write("f.txt", text().as_bytes());
    let file = repo.path("f.txt");
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let finished = session.registry().bus().subscribe("git.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    // The file watcher posts nothing: the test reloads the file itself,
    // and a second reload, one revision higher, would come at a time of
    // its own, take the marks away until their next job, and cancel the
    // job of the revision a wait is for.
    view.session_mut().set_change_poster(|_| {});
    view.open(&file, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    let mut viewer = Viewer {
        view,
        finished,
        _repo: repo,
    };
    viewer.ok("config.set", json!({ "name": "git.marks", "value": false }));
    viewer.ok("git.status", json!({}));
    viewer.wait_git("git.status done", |data| {
        data["command"] == "git.status" && data["state"] == "done"
    });
    viewer.ok("doc.open", json!({ "path": file }));
    let at = viewer.ok("view.cursor", json!({ "line": START.0, "col": START.1 }));
    assert_eq!(
        (at["line"].as_u64(), at["col"].as_u64()),
        (Some(3), Some(57))
    );
    (viewer, file)
}

/// What is shown after the marks arrived, with the cursor mode on or off
/// at the start. `aside` is the command that opens the pane or the help
/// before and the one that comes back after; `edit` has the file reloaded
/// meanwhile with a line added above.
fn shown(name: &str, mode: bool, aside: Option<[(&str, Value); 2]>, edit: bool) -> [Seen; 2] {
    let (mut viewer, file) = fixture(name);
    if !mode {
        // The second row of the line, at no offset.
        viewer.ok("view.column", json!({ "enabled": false }));
        viewer.ok("view.cursor", json!({ "line": START.0 }));
        viewer.ok("view.scroll", json!({ "unit": "line", "count": 1 }));
    }
    let before = viewer.seen();
    let (there, back) = aside.map_or((None, None), |[there, back]| (Some(there), Some(back)));
    let came = back.is_some();
    if let Some((method, params)) = there {
        viewer.ok(method, params);
    }
    if edit {
        std::fs::write(&file, format!("added above\n{}", text())).unwrap();
        viewer.ok("doc.reload", json!({ "path": file }));
    }
    viewer.marks_on(&file);
    if let Some((method, params)) = back {
        viewer.ok(method, params);
    }
    if mode && !came {
        // Looking aside ends the cursor mode.
        viewer.ok("view.column", json!({ "enabled": false }));
    }
    [before, viewer.seen()]
}

fn arrive_meanwhile(name: &str, there: (&str, Value), back: (&str, Value)) {
    for mode in [true, false] {
        for edit in [false, true] {
            let what = format!("{name}, mode {mode}, edit {edit}");
            let name = format!("pcp-marks-{name}-{mode}-{edit}");
            let [before, wanted] = shown(&format!("{name}-control"), mode, None, edit);
            let aside = Some([there.clone(), back.clone()]);
            let [_, after] = shown(&name, mode, aside, edit);
            assert!(
                after.rows.iter().any(|row| row.starts_with("  L3 ")),
                "the mark column is drawn: {what}: {after:?}"
            );
            assert_ne!(after.index, before.index, "other wrapping: {what}");
            assert_eq!(after, wanted, "{what}");
            assert_eq!(after.screen_row(), before.screen_row(), "{what}");
            assert_eq!(after.line, START.0 + usize::from(edit), "{what}");
            assert_eq!(after.session_line, after.line, "{what}");
        }
    }
}

#[test]
fn change_marks_that_arrive_beside_the_directory_pane_keep_the_text_on_its_row() {
    let pane = json!({ "name": "dir" });
    arrive_meanwhile("pane", ("pane.open", pane.clone()), ("pane.close", pane));
}

#[test]
fn change_marks_that_arrive_behind_the_help_keep_the_text_on_its_row() {
    let none = json!({});
    arrive_meanwhile("help", ("help.open", none.clone()), ("nav.back", none));
}
