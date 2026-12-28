//! A viewer whose detection jobs wait at a gate, and what it shows: the
//! rows, their styles and the link targets of the screen. Looking at it
//! asks nothing about links: it turns the loop with `job.list` only.
#![allow(dead_code)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use pathlamp_term::ColorDepth;
use pathlamp_theme::Style;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::{Value, json};

use crate::job_gate_common::*;

const COMMAND: &str = "doc.implicit_links";

pub const OLD: &str = "# Old\n\nSee docs/first.md here.\n";
pub const NEW: &str = "# New\n\nSome words.\n\nNow docs/second.md, then docs/first.md.\n";
pub const LAST: &str = "# Last\n\n\nRead docs/third.md.\n";
pub const NOTHING: &str = "# New\n\nOnly words here.\n";

/// A project with a file, shown in a viewer.
pub struct Looking {
    pub view: EventLoop,
    pub gate: Gate,
    dir: PathBuf,
    path: PathBuf,
    name: &'static str,
    _tmp: tempfile::TempDir,
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.gate.open();
    }
}

/// What is on the screen but for its status line.
#[derive(Debug, PartialEq)]
pub struct Shown {
    pub rows: Vec<String>,
    /// The distinct link targets, in the order of the cells.
    pub targets: Vec<String>,
    styles: Vec<Style>,
    cells: Vec<Option<String>>,
}

fn viewer(path: &str, gate: &Gate) -> EventLoop {
    let mut session = session();
    session.hold_implicit_links(gate.hook());
    viewing(session, path, ColorDepth::Rgb)
}

impl Looking {
    /// A viewer on the file `name` with `text`; its job is held.
    pub fn held(name: &'static str, text: &str) -> Looking {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-tui-links-reload-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        std::fs::create_dir(dir.join(".git")).unwrap();
        std::fs::create_dir(dir.join("docs")).unwrap();
        for linked in ["first.md", "second.md", "third.md"] {
            std::fs::write(dir.join("docs").join(linked), "# Linked\n").unwrap();
        }
        std::fs::write(dir.join("away.md"), "Away: docs/third.md\n").unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        let gate = Gate::default();
        gate.close();
        let view = viewer(path.to_str().unwrap(), &gate);
        gate.wait_arrived(1);
        Looking {
            view,
            gate,
            dir,
            path,
            name,
            _tmp: tmp,
        }
    }

    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        ok(&mut self.view, method, params)
    }

    pub fn away(&self) -> PathBuf {
        self.dir.join("away.md")
    }

    /// Writes `text` to the file and reloads it.
    pub fn reload(&mut self, text: &str) {
        std::fs::write(&self.path, text).unwrap();
        self.ok("doc.reload", json!({}));
    }

    pub fn jobs(&mut self) -> Vec<Value> {
        self.ok("job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == COMMAND)
            .cloned()
            .collect()
    }

    /// Turns the loop until no job runs and none was started in the last
    /// turn.
    pub fn settle(&mut self) {
        settle(&mut self.view);
    }

    /// Lets the jobs go, and turns the loop until all have ended.
    pub fn open_and_settle(&mut self) {
        self.gate.open();
        self.settle();
    }

    pub fn shown(&mut self) -> Shown {
        shown(&mut self.view)
    }

    /// What a viewer shows that opens the file as it is now.
    pub fn fresh(&self) -> Shown {
        assert!(self.path.ends_with(self.name));
        let gate = Gate::default();
        let mut view = viewer(self.path.to_str().unwrap(), &gate);
        settle(&mut view);
        shown(&mut view)
    }

    /// The screen is that of a viewer that opens the file now, its links
    /// being those to the files of `docs` named.
    pub fn assert_shows(&mut self, linked: &[&str]) {
        let (shown, fresh) = (self.shown(), self.fresh());
        assert_eq!(fresh.targets.len(), linked.len(), "premise: {fresh:?}");
        for (target, name) in fresh.targets.iter().zip(linked) {
            assert!(target.contains(name), "premise: {target}: {name}");
        }
        assert_eq!(shown.targets, fresh.targets, "{:#?}", shown.rows);
        assert_eq!(shown.rows, fresh.rows);
        assert!(shown == fresh, "other styles or other linked cells");
    }
}

fn settle(view: &mut EventLoop) {
    let give_up = Instant::now() + Duration::from_secs(60);
    let mut quiet = 0;
    while quiet < 2 {
        let jobs = ok(view, "job.list", json!({}));
        let running = |job: &Value| job["state"] == "running";
        quiet = match jobs["jobs"].as_array().unwrap().iter().any(running) {
            true => 0,
            false => quiet + 1,
        };
        assert!(Instant::now() < give_up, "a job never ended: {jobs}");
        std::thread::yield_now();
    }
}

fn shown(view: &mut EventLoop) -> Shown {
    let mut rows = rows(view);
    rows.pop();
    let at = || (0..SIZE.height - 1).flat_map(|y| (0..SIZE.width).map(move |x| (x, y)));
    let styles = at()
        .map(|(x, y)| view.front_end().style_at(x, y).unwrap())
        .collect();
    let screen = render_screen(view.view_mut(), SIZE);
    let cells: Vec<Option<String>> = at()
        .map(|(x, y)| screen.link_at(x, y).map(str::to_owned))
        .collect();
    let mut targets: Vec<String> = cells.iter().flatten().cloned().collect();
    targets.dedup();
    Shown {
        rows,
        targets,
        styles,
        cells,
    }
}
