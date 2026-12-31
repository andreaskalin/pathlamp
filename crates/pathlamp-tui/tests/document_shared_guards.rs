//! What the reader sees does not depend on who holds the document (release
//! 5, document-shared-with-the-view, criterion 3): after a reload with and
//! without a change, after going away and back, and after the document was
//! replaced while the jobs ran on the old one, a viewer shows to the cell
//! what one shows that opens the file as it is now: the rows, their styles
//! (token colours among them), the links, the drawn diagram and the outline.
//!
//! Nothing is waited for by time: the jobs wait at a gate where a test says
//! so, and the loop is turned until none runs.

mod job_gate_common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use job_gate_common::*;
use pathlamp_term::ColorDepth;
use pathlamp_theme::Style;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::{Value, json};

const FILES: [&str; 5] = ["notes.md", "code.rs", "table.csv", "plain.txt", "data.txt"];

/// The text of the file `name`; with `changed` other links, tokens, cells,
/// words and headings, at other places.
fn text(name: &str, changed: bool) -> String {
    let changed_or = |new: &str, old: &str| if changed { new } else { old }.to_owned();
    match name {
        "notes.md" => changed_or(
            "# New\n\nNow docs/second.md, then docs/first.md.\n\n```mermaid\nflowchart LR\n  \
             a[Gamma] --> b[Delta]\n```\n\n```rust\n// new\nfn new() {}\n```\n\n## Last\n",
            "# Old\n\nSee docs/first.md here.\n\n```rust\nfn old() { let a = \"one\"; }\n```\n\n\
             ```mermaid\nflowchart LR\n  a[Alpha] --> b[Beta]\n```\n",
        ),
        "code.rs" => changed_or(
            "// A comment.\nstruct Other;\n\nfn second() -> u8 { 2 }\n",
            "fn first() { let a = \"one\"; }\n\nfn second() {}\n",
        ),
        "table.csv" => changed_or(
            "name,longer column,more\na,1,x\nbbbbbbbb,2,y\nc,3,z\n",
            "name,n\na,1\nb,2\n",
        ),
        "plain.txt" => changed_or("other\nlines of words\n\nlast\n", "some\nwords\n"),
        // Of kind `text`, but data by what it holds: it has an outline.
        "data.txt" => changed_or(
            "{\n  \"new\": 1,\n  \"two\": {\"deep\": 2}\n}\n",
            "{\n  \"old\": 1\n}\n",
        ),
        _ => unreachable!("{name}"),
    }
}

/// A project with a file, and what is linked in it.
struct Project {
    dir: PathBuf,
    path: PathBuf,
    name: &'static str,
    _tmp: tempfile::TempDir,
}

fn project(name: &'static str) -> Project {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-shared-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    std::fs::create_dir(dir.join(".git")).unwrap();
    std::fs::create_dir(dir.join("docs")).unwrap();
    for linked in ["first.md", "second.md"] {
        std::fs::write(dir.join("docs").join(linked), "# Linked\n").unwrap();
    }
    std::fs::write(dir.join("away.txt"), "elsewhere\n").unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text(name, false)).unwrap();
    Project {
        dir,
        path,
        name,
        _tmp: tmp,
    }
}

impl Project {
    fn change(&self) {
        std::fs::write(&self.path, text(self.name, true)).unwrap();
    }

    /// A viewer on the file whose jobs wait at `gate`, the outline beside it.
    fn viewer(&self, gate: &Gate) -> EventLoop {
        let mut session = session();
        session.hold_highlighting(gate.hook());
        session.hold_implicit_links(gate.hook());
        session.hold_drawing(gate.hook());
        let mut view = viewing(session, self.path.to_str().unwrap(), ColorDepth::Rgb);
        ok(&mut view, "pane.open", json!({"name": "toc"}));
        ok(&mut view, "pane.focus", json!({"name": "document"}));
        view
    }

    /// What a viewer shows that opens the file as it is now.
    fn fresh(&self) -> Shown {
        shown(&mut self.viewer(&Gate::default()))
    }

    fn assert_as_opened_now(&self, view: &mut EventLoop, when: &str) {
        let (shown, fresh) = (shown(view), self.fresh());
        assert_eq!(shown.rows, fresh.rows, "{}: {when}", self.name);
        assert_eq!(shown.links, fresh.links, "{}: {when}", self.name);
        assert!(shown == fresh, "{}: {when}: other styles", self.name);
    }
}

/// The screen but for its status line, and the links as the session has them.
#[derive(PartialEq)]
struct Shown {
    rows: Vec<String>,
    styles: Vec<Style>,
    targets: Vec<Option<String>>,
    links: Value,
}

/// Turns the loop until no job runs and none was started in the last turn.
fn settle_all(view: &mut EventLoop) {
    let give_up = Instant::now() + Duration::from_secs(60);
    let (mut quiet, mut before) = (0, Vec::new());
    while quiet < 2 {
        let jobs = ok(view, "job.list", json!({}));
        let running = |job: &Value| job["state"] == "running";
        let listed = jobs["jobs"].as_array().unwrap();
        // A job may begin and end within the turns of one look, and what it
        // draws is taken later: a look that has a new job is not quiet.
        let ids: Vec<Value> = listed.iter().map(|job| job["job"].clone()).collect();
        let is_new = std::mem::replace(&mut before, ids) != before;
        quiet = match is_new || listed.iter().any(running) {
            true => 0,
            false => quiet + 1,
        };
        assert!(Instant::now() < give_up, "a job never ended: {jobs}");
        std::thread::yield_now();
    }
}

fn shown(view: &mut EventLoop) -> Shown {
    settle_all(view);
    let mut rows = rows(view);
    rows.pop();
    let cells = || (0..SIZE.height - 1).flat_map(|y| (0..SIZE.width).map(move |x| (x, y)));
    let styles = cells()
        .map(|(x, y)| view.front_end().style_at(x, y).unwrap())
        .collect();
    let links = ok(view, "doc.links", json!({}));
    let screen = render_screen(view.view_mut(), SIZE);
    let target = |(x, y)| screen.link_at(x, y).map(str::to_owned);
    Shown {
        rows,
        styles,
        targets: cells().map(target).collect(),
        links,
    }
}

/// The premise of the other tests: the two texts of a file differ in all
/// that is compared.
#[test]
fn the_files_show_links_colours_a_drawing_and_an_outline() {
    let project = project("notes.md");
    for (changed, links, node) in [(false, 1, "│ Alpha ├"), (true, 2, "│ Gamma ├")] {
        if changed {
            project.change();
        }
        let shown = project.fresh();
        assert_eq!(shown.links["links"].as_array().unwrap().len(), links);
        assert!(shown.targets.iter().any(Option::is_some));
        let has = |needle: &str| shown.rows.iter().any(|row| row.contains(needle));
        assert!(has(node), "{:#?}", shown.rows);
    }
    let outlined = |name, heading: &str| {
        let shown = self::project(name).fresh();
        let pane = |row: &String| row.chars().take(31).collect::<String>();
        let rows: Vec<String> = shown.rows.iter().skip(2).map(pane).collect();
        rows.iter().any(|row| row.contains(heading))
    };
    assert!(outlined("notes.md", "Old"));
    assert!(outlined("code.rs", "second"));
    assert!(outlined("data.txt", "old"), "text that is data");
}

#[test]
fn a_reload_shows_what_opening_the_file_does() {
    for name in FILES {
        let project = project(name);
        let mut view = project.viewer(&Gate::default());
        settle_all(&mut view);
        ok(&mut view, "doc.reload", json!({}));
        project.assert_as_opened_now(&mut view, "a reload without a change");
        project.change();
        ok(&mut view, "doc.reload", json!({}));
        project.assert_as_opened_now(&mut view, "a reload with a change");
    }
}

#[test]
fn going_away_and_back_shows_the_document_as_it_was() {
    for name in FILES {
        let project = project(name);
        let mut view = project.viewer(&Gate::default());
        settle_all(&mut view);
        let away = project.dir.join("away.txt");
        ok(&mut view, "doc.open", json!({ "path": away }));
        assert!(rows(&mut view).iter().any(|row| row.contains("elsewhere")));
        ok(&mut view, "nav.back", json!({}));
        project.assert_as_opened_now(&mut view, "back");
        // Replaced while another is shown.
        ok(&mut view, "doc.open", json!({ "path": away }));
        project.change();
        ok(&mut view, "doc.reload", json!({"path": project.path}));
        ok(&mut view, "nav.back", json!({}));
        project.assert_as_opened_now(&mut view, "back to a document replaced meanwhile");
    }
}

/// The jobs have the old document in hand when it is replaced, and end after.
#[test]
fn a_document_replaced_while_jobs_run_on_the_old_one_shows_nothing_of_that() {
    for name in FILES {
        for reopened in [false, true] {
            let project = project(name);
            let gate = Gate::default();
            gate.close();
            let mut view = project.viewer(&gate);
            gate.wait_arrived(1);
            project.change();
            if reopened {
                ok(&mut view, "doc.close", json!({}));
                ok(&mut view, "doc.open", json!({"path": project.path}));
            } else {
                ok(&mut view, "doc.reload", json!({}));
            }
            gate.open();
            settle_all(&mut view);
            let when = format!("replaced under its jobs, reopened: {reopened}");
            project.assert_as_opened_now(&mut view, &when);
        }
    }
}
