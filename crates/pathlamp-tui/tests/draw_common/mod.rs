//! Shared by the tests of drawn diagrams (markdown 6, mermaid-diagrams):
//! a viewer on the virtual client whose drawing jobs wait at a gate
//! ([`Session::hold_drawing`]), and readers for what it shows.
//!
//! Nothing is waited for by time: [`settle`] turns the loop until no
//! drawing is under way.
#![allow(dead_code)]

#[path = "../mouse_common/mod.rs"]
pub mod mouse_common;

mod pictures;

use std::path::{Path, PathBuf};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

pub use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_core::command::{RegisterError, Registry};
use pathlamp_draw::mermaid_text;
use pathlamp_layout::Glyphs;
use pathlamp_term::Caps;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
pub use pictures::*;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Where the worker of a drawing job waits before it draws, while the
/// gate is shut.
#[derive(Clone)]
pub struct Gate {
    open: Arc<(Mutex<bool>, Condvar)>,
    /// The thread of the test, which is the loop's.
    main: ThreadId,
}

impl Gate {
    fn new(open: bool) -> Gate {
        Gate {
            open: Arc::new((Mutex::new(open), Condvar::new())),
            main: thread::current().id(),
        }
    }

    fn wait(&self) {
        assert_ne!(
            thread::current().id(),
            self.main,
            "a diagram is drawn on the loop's thread"
        );
        let (open, changed) = &*self.open;
        let mut open = open.lock().unwrap();
        while !*open {
            open = changed.wait(open).unwrap();
        }
    }

    pub fn open(&self) {
        let (open, changed) = &*self.open;
        *open.lock().unwrap() = true;
        changed.notify_all();
    }

    pub fn shut(&self) {
        *self.open.0.lock().unwrap() = false;
    }
}

/// What registers the commands of an extension.
pub type Register = fn(&mut Registry) -> Result<(), RegisterError>;

/// How a viewer is opened.
pub struct Setup {
    pub size: Size,
    /// Whether the gate is open from the start.
    pub open: bool,
    /// The option `view.draw`.
    pub draw: bool,
    pub glyphs: Glyphs,
    pub caps: Caps,
    /// The pictures of the formulas, for a terminal that shows them.
    pub pictures: Option<Pictures>,
    /// What is done with the directory and the session before the document is
    /// opened.
    pub prepare: Option<Prepare>,
}

pub type Prepare = Box<dyn FnOnce(&Path, &mut Session)>;

impl Default for Setup {
    /// 80 columns by 60 rows, the gate open, in colour.
    fn default() -> Setup {
        Setup {
            size: Size {
                width: 80,
                height: 60,
            },
            open: true,
            draw: true,
            glyphs: Glyphs::Unicode,
            caps: caps(false),
            pictures: None,
            prepare: None,
        }
    }
}

pub struct Viewer {
    pub view: EventLoop,
    pub gate: Gate,
    pub path: PathBuf,
    pub dir: TempDir,
}

impl Drop for Viewer {
    /// Lets the workers a failed test leaves behind end.
    fn drop(&mut self) {
        self.gate.open();
    }
}

/// A viewer on `text` saved as `doc.md`, its first frame drawn.
pub fn viewer(text: &str, setup: Setup) -> Viewer {
    viewer_with(text, setup, &[pathlamp_tui::register])
}

/// [`viewer`] on a session with the extensions `register`, the viewer's own
/// among them.
pub fn viewer_with(text: &str, setup: Setup, register: &[Register]) -> Viewer {
    let (dir, path) = file("doc.md", text);
    let mut session = Session::with_extensions(register);
    no_watch::unwatched(&mut session);
    let gate = Gate::new(setup.open);
    let at = gate.clone();
    session.hold_drawing(move || at.wait());
    session
        .dispatch(
            "config.set",
            json!({"name": "view.draw", "value": setup.draw}),
        )
        .unwrap();
    if let Some(prepare) = setup.prepare {
        prepare(dir.path(), &mut session);
    }
    let caps = match &setup.pictures {
        Some(pictures) => {
            pictures.size(&mut session);
            of_pictures(setup.caps)
        }
        None => setup.caps,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), setup.size);
    if let Some(pictures) = &setup.pictures {
        pictures.show(&mut view);
    }
    view.open(path.to_str().unwrap(), setup.glyphs).unwrap();
    view.draw().unwrap();
    Viewer {
        view,
        gate,
        path,
        dir,
    }
}

/// A viewer whose drawings wait at the shut gate.
pub fn held(text: &str) -> Viewer {
    viewer(
        text,
        Setup {
            open: false,
            ..Setup::default()
        },
    )
}

/// A viewer that has drawn what it draws.
pub fn drawn(text: &str) -> Viewer {
    let mut v = viewer(text, Setup::default());
    settle(&mut v.view);
    v
}

/// The whole screen, with the name of the viewer's directory, which no
/// other viewer has, as `DIR`.
pub fn whole_screen(v: &mut Viewer) -> Vec<String> {
    let name = v.dir.path().file_name().unwrap().to_str().unwrap();
    let rows = screen(&mut v.view);
    rows.iter().map(|row| row.replace(name, "DIR")).collect()
}

/// [`whole_screen`] of a viewer of the same text that never draws.
pub fn never_drawn(text: &str) -> Vec<String> {
    whole_screen(&mut viewer(
        text,
        Setup {
            draw: false,
            ..Setup::default()
        },
    ))
}

/// The drawing jobs there have been, oldest first, as `job.list` has them.
fn draw_jobs(view: &mut EventLoop) -> Vec<Value> {
    let jobs = ok(view, "job.list", json!({}))["jobs"].clone();
    let jobs = jobs.as_array().unwrap().iter();
    jobs.filter(|job| job["command"] == "doc.draw")
        .cloned()
        .collect()
}

/// The states of the drawing jobs there have been, oldest first.
pub fn drawings(view: &mut EventLoop) -> Vec<String> {
    draw_jobs(view)
        .iter()
        .map(|job| job["state"].as_str().unwrap().to_owned())
        .collect()
}

/// [`drawings`] and whether `text` is on the screen, asked between two
/// turns: nothing of it is a command that the client then catches up
/// with, as a script's or a key's would be.
pub fn peek(view: &mut EventLoop, text: &str) -> (usize, bool) {
    let session = view.session_mut();
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    let jobs = jobs["jobs"].as_array().unwrap().iter();
    let count = jobs.filter(|job| job["command"] == "doc.draw").count();
    let shown = session.dispatch("view.render", json!({})).unwrap();
    let lines = shown["lines"].as_array().unwrap();
    let shows = lines.iter().any(|l| l.as_str().unwrap().contains(text));
    (count, shows)
}

/// Turns the loop with nothing sent to it until `text` is on the screen:
/// what a reader sees who presses no key.
pub fn turn_until_shown(view: &mut EventLoop, text: &str) {
    let (done, wait) = std::sync::mpsc::channel::<()>();
    let sender = view.sender();
    // A loop that nothing wakes is woken in the end, to fail.
    let woken = thread::spawn(move || {
        let late = wait.recv_timeout(GIVE_UP) == Err(RecvTimeoutError::Timeout);
        if late {
            let _ = sender.send(Event::Command {
                method: "job.list".into(),
                params: json!({}),
                reply: None,
            });
        }
        late
    });
    while !peek(view, text).1 && !woken.is_finished() {
        view.turn().unwrap();
    }
    drop(done);
    assert!(!woken.join().unwrap(), "{text:?} did not come by itself");
}

pub fn running(view: &mut EventLoop) -> usize {
    drawings(view).iter().filter(|s| *s == "running").count()
}

/// How long [`settle`] turns the loop before it gives up: far more than
/// any drawing here takes on a loaded machine.
const GIVE_UP: Duration = Duration::from_secs(60);

/// Turns the loop, by `job.list`, until no drawing is under way and none
/// was started by what the last one left.
pub fn settle(view: &mut EventLoop) {
    let started = Instant::now();
    let (mut quiet, mut before) = (0, Vec::new());
    while quiet < 2 {
        assert!(started.elapsed() < GIVE_UP, "a drawing never ended");
        let jobs = draw_jobs(view);
        // A job may begin and end within the turns of one look, and what it
        // draws is taken later: a look that has a new job is not quiet.
        let ids: Vec<Value> = jobs.iter().map(|job| job["job"].clone()).collect();
        let is_new = std::mem::replace(&mut before, ids) != before;
        if is_new || jobs.iter().any(|job| job["state"] == "running") {
            quiet = 0;
            thread::yield_now();
        } else {
            quiet += 1;
        }
    }
}

/// The rows of the screen between the breadcrumbs and the status line.
pub fn body(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

/// The frames on the screen, each from its top border to its bottom one,
/// without what is left of them.
pub fn frames(view: &mut EventLoop) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut at = None;
    for row in body(view) {
        if let Some(col) = row.find("┌ ").filter(|_| at.is_none()) {
            at = Some(row[..col].chars().count());
            out.push(Vec::new());
        }
        if let Some(col) = at {
            let row: String = row.chars().skip(col).collect();
            let last = row.starts_with('└');
            out.last_mut().unwrap().push(row);
            if last {
                at = None;
            }
        }
    }
    out
}

/// The frame `width` cells wide with the drawing of `source` in it.
pub fn frame_of(source: &str, width: usize) -> Vec<String> {
    let drawing = mermaid_text(source, width - 4, pathlamp_draw::Glyphs::Unicode)
        .unwrap_or_else(|why| panic!("not drawn at {width}: {why:?}\n{source}"));
    let label = "┌ mermaid ";
    let mut out = vec![format!(
        "{label}{}┐",
        "─".repeat(width - 1 - label.chars().count())
    )];
    for row in &drawing.rows {
        let text: String = row.iter().map(|run| run.text.as_str()).collect();
        let pad = " ".repeat(width - 4 - pathlamp_text::width_of(&text, Default::default()));
        out.push(format!("│ {text}{pad} │"));
    }
    out.push(format!("└{}┘", "─".repeat(width - 2)));
    out
}

pub fn fenced(source: &str) -> String {
    format!("```mermaid\n{source}```\n")
}

pub fn set_draw(view: &mut EventLoop, on: bool) -> Value {
    ok(
        view,
        "config.set",
        json!({"name": "view.draw", "value": on}),
    )
}

pub fn resize(view: &mut EventLoop, width: u16, height: u16) {
    ok(
        view,
        "view.resize",
        json!({"width": width, "height": height}),
    );
}

pub const AB: &str = "flowchart TD\n    a[Alpha] --> b[Beta]\n";
pub const CD: &str = "flowchart TD\n    c[Gamma] --> d[Delta]\n";

/// As wide as it is given room for: another drawing at every width.
pub const GANTT: &str = "\
gantt
    title Garden
    dateFormat YYYY-MM-DD
    section Spring
    Dig   :d1, 2026-03-02, 4d
    Sow   :d2, after d1, 6d
";

/// Does not fit 20 cells.
pub const WIDE: &str = "\
sequenceDiagram
    participant a as Reader of documents
    participant b as Viewer of documents
    participant c as Keeper of documents
    a->>b: open
    b->>c: read
";
