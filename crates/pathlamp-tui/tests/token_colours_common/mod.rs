//! Shared by the token colour tests: a viewer on the virtual client
//! over files in a directory of its own, the bus's `doc.*` events as a
//! test sees them, and readers for cells.
//!
//! Colour arrives from a worker thread. Two things keep the tests off
//! thread timing: [`Viewer::settle`] turns the loop until no job runs
//! (a job that finished was collected in a turn, whose dispatch took
//! every chunk it published), and [`Viewer::feed`] publishes a
//! `doc.progressed` chunk on the session's bus itself, which the next
//! turn takes like the job's.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::command::{Bus, Event as Published};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, degrade, detect};
use pathlamp_theme::{Style, Theme};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

pub const SIZE: Size = Size {
    width: 60,
    height: 14,
};

pub fn caps(depth: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(depth),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

pub struct Viewer {
    pub view: EventLoop,
    pub dir: PathBuf,
    bus: Bus,
    events: Receiver<Published>,
    caps: Caps,
    pub _tmp: tempfile::TempDir,
}

/// A viewer with `caps` over `files` written to a new directory,
/// showing the first of them; its first frame is drawn.
pub fn viewing_with(files: &[(&str, &str)], caps: Caps) -> Viewer {
    viewing_prepared(files, caps, |_| {})
}

/// [`viewing_with`], with `prepare` run on the session before anything
/// is opened in it.
pub fn viewing_prepared(
    files: &[(&str, &str)],
    caps: Caps,
    prepare: impl FnOnce(&mut Session),
) -> Viewer {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-token-colours-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let dir = dir.canonicalize().unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    prepare(&mut session);
    let bus = session.registry().bus().clone();
    let events = bus.subscribe_in_process("doc.*");
    let mut view = EventLoop::new(session, Client::new_virtual(caps.clone()), SIZE);
    view.open(dir.join(files[0].0).to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Viewer {
        view,
        dir,
        bus,
        events,
        caps,
        _tmp: tmp,
    }
}

/// [`viewing_with`] in 24-bit colour.
pub fn viewing(files: &[(&str, &str)]) -> Viewer {
    viewing_with(files, caps(ColorDepth::Rgb))
}

impl Viewer {
    pub fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    pub fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Value> {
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

    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params).unwrap()
    }

    pub fn key(&mut self, keys: &str) {
        self.ok("keys.feed", json!({"keys": keys}));
    }

    /// The highlighting jobs the session knows, as `job.list` has them.
    pub fn jobs(&mut self) -> Vec<Value> {
        self.ok("job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == "doc.highlight")
            .cloned()
            .collect()
    }

    /// Turns the loop until no highlighting job runs: every chunk is
    /// then on the screen. At least one job must have been started.
    pub fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let jobs = self.jobs();
            assert!(!jobs.is_empty(), "no highlighting job was started");
            if jobs.iter().all(|job| job["state"] != "running") {
                return;
            }
            assert!(Instant::now() < deadline, "the job never finished");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Publishes a chunk as the highlighting job does, and turns the
    /// loop once. `tokens` are `(start, end, class)`.
    pub fn feed(
        &mut self,
        name: &str,
        revision: u64,
        lines: (usize, usize),
        tokens: &[(usize, usize, &str)],
    ) {
        let path = self.path(name);
        self.feed_path(&path, revision, lines, tokens);
    }

    pub fn feed_path(
        &mut self,
        path: &str,
        revision: u64,
        lines: (usize, usize),
        tokens: &[(usize, usize, &str)],
    ) {
        self.publish(path, revision, lines, tokens);
        self.ok("view.info", json!({}));
    }

    /// Publishes a chunk as the highlighting job does, and no more:
    /// the loop is sent nothing.
    pub fn publish(
        &mut self,
        path: &str,
        revision: u64,
        lines: (usize, usize),
        tokens: &[(usize, usize, &str)],
    ) {
        let tokens: Vec<Value> = tokens
            .iter()
            .map(|(start, end, class)| json!({"start": start, "end": end, "class": class}))
            .collect();
        self.bus.publish(
            "doc.progressed",
            json!({"job": "fed", "progress": {
                "path": path, "revision": revision,
                "first_line": lines.0, "last_line": lines.1, "tokens": tokens,
            }}),
        );
    }

    /// The `doc.*` events published since this was last called.
    pub fn published(&mut self) -> Vec<Published> {
        self.events.try_iter().collect()
    }

    /// The screen's rows as text.
    pub fn lines(&mut self) -> Vec<String> {
        self.ok("view.render", json!({}))["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| line.as_str().unwrap().to_owned())
            .collect()
    }

    /// The cell where `needle` starts in the document's rows: its first
    /// row from the top. Not the breadcrumbs and the status line: they
    /// show the temporary directory, whose random name may hold a short
    /// needle such as `fn`. The rows asked about hold narrow characters
    /// only.
    pub fn find(&mut self, needle: &str) -> (u16, u16) {
        let lines = self.lines();
        let (y, line) = lines
            .iter()
            .enumerate()
            .take(lines.len() - 1)
            .skip(1)
            .find(|(_, line)| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is not on the screen: {lines:#?}"));
        let x = line[..line.find(needle).unwrap()].chars().count();
        (u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
    }

    pub fn style(&self, x: u16, y: u16) -> Style {
        self.view.front_end().style_at(x, y).unwrap()
    }

    /// The style of each cell of the `width` cells from where `needle`
    /// starts.
    pub fn styles_of(&mut self, needle: &str) -> Vec<Style> {
        let (x, y) = self.find(needle);
        let width = u16::try_from(needle.chars().count()).unwrap();
        (x..x + width).map(|x| self.style(x, y)).collect()
    }

    /// Every cell's style, row by row.
    pub fn grid(&self) -> Vec<Vec<Style>> {
        (0..SIZE.height)
            .map(|y| (0..SIZE.width).map(|x| self.style(x, y)).collect())
            .collect()
    }

    /// The style the client draws `class` in: the dark theme's, at the
    /// client's colour depth.
    pub fn class(&self, class: &str) -> Style {
        let theme = Theme::builtin("dark").unwrap();
        degrade(&theme.resolve(class), &self.caps).style
    }
}
