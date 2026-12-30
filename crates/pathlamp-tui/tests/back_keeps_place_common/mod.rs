//! Shared by the tests of the place Back returns to: a viewer on the
//! virtual client, what it shows of where the reader is, and the ways to
//! leave a place and come back to it.
#![allow(dead_code)]

#[path = "../mouse_common/mod.rs"]
mod mouse_common;

use std::path::PathBuf;

use mouse_common::{caps, no_watch, read_whole, screen};
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Lines of one to six rows at width 20.
pub const MIXED: [usize; 14] = [2, 9, 4, 12, 6, 3, 12, 5, 9, 1, 7, 2, 8, 4];

pub const WIDTH: u16 = 20;
/// Seven document rows.
pub const HEIGHT: u16 = 9;

pub fn words(line: usize, count: usize) -> String {
    (0..count)
        .map(|k| format!("{line:02}w{k:03}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    Markdown,
    Code,
    Results,
    Directory,
}

/// What the reader sees of where they are.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub rows: Vec<String>,
    pub cursor_row: i64,
    pub line: u64,
    pub hscroll: u64,
    /// The column cursor's source offset, in the cursor mode.
    pub offset: Option<u64>,
}

pub struct Viewer {
    pub view: EventLoop,
    /// Holds the files.
    _dir: TempDir,
    /// What was opened first.
    pub doc: PathBuf,
    pub other: PathBuf,
}

impl Viewer {
    /// A viewer on `files[0]`; every file of `files` is written first.
    pub fn files(files: &[(&str, String)], width: u16, height: u16) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-tui-back-place-")
            .tempdir()
            .unwrap();
        let root = dir.path().canonicalize().unwrap();
        for (name, text) in files {
            std::fs::write(root.join(name), text).unwrap();
        }
        let other = root.join("other.txt");
        let long: Vec<String> = (50..70).map(|n| words(n, 5)).collect();
        std::fs::write(&other, long.join("\n") + "\n").unwrap();
        let doc = root.join(files[0].0);
        Self::open(dir, doc, other, width, height)
    }

    pub fn open(dir: TempDir, doc: PathBuf, other: PathBuf, width: u16, height: u16) -> Self {
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        no_watch::unwatched(&mut session);
        let size = Size { width, height };
        let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
        view.open(doc.to_str().unwrap(), Glyphs::Unicode).unwrap();
        read_whole(&mut view);
        view.draw().unwrap();
        Self {
            view,
            _dir: dir,
            doc,
            other,
        }
    }

    pub fn of(kind: Kind, counts: &[usize], width: u16, height: u16) -> Self {
        let texts: Vec<String> = counts
            .iter()
            .enumerate()
            .map(|(i, &n)| words(i + 1, n))
            .collect();
        match kind {
            Kind::Text => Self::files(&[("doc.txt", texts.join("\n") + "\n")], width, height),
            Kind::Markdown => Self::files(&[("doc.md", texts.join("\n\n") + "\n")], width, height),
            Kind::Code => {
                let code: Vec<String> = texts.iter().map(|text| format!("// {text}")).collect();
                Self::files(&[("doc.rs", code.join("\n") + "\n")], width, height)
            }
            Kind::Results => {
                let mut viewer =
                    Self::files(&[("doc.txt", texts.join("\n") + "\n")], width, height);
                viewer.ok("search.filter_lines", json!({"pattern": "w"}));
                viewer
            }
            Kind::Directory => {
                let dir = tempfile::Builder::new()
                    .prefix("pathlamp-tui-back-list-")
                    .tempdir()
                    .unwrap();
                let root = dir.path().canonicalize().unwrap();
                let listed = root.join("listed");
                std::fs::create_dir(&listed).unwrap();
                for text in &texts {
                    std::fs::write(listed.join(text), "text\n").unwrap();
                }
                let other = root.join("other.txt");
                std::fs::write(&other, "other\n").unwrap();
                // A directory starts cut, one row to an entry, each time
                // it is shown.
                Self::open(dir, listed, other, width, height)
            }
        }
    }

    pub fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = std::sync::mpsc::channel();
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

    #[track_caller]
    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params)
            .unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    /// The keys, as the terminal delivers them, each handled.
    pub fn keys(&mut self, keys: &str) {
        for key in keys.split(' ') {
            self.view
                .sender()
                .send(Event::Key(pathlamp_keymap::parse(key).unwrap()))
                .unwrap();
            self.ok("job.list", json!({}));
        }
    }

    pub fn step(&mut self, count: i64) {
        self.ok("view.scroll", json!({"unit": "line", "count": count}));
    }

    /// Goes `down` rows (entries of a list) and then `up`: with `up` 0
    /// the cursor is low on the screen, else higher, over the same top.
    pub fn walk(&mut self, down: usize, up: usize) {
        self.step(i64::try_from(down).unwrap());
        if up > 0 {
            self.step(-i64::try_from(up).unwrap());
        }
    }

    /// Goes to a walk of [`WALKS`].
    pub fn go(&mut self, (down, line): Walk) {
        self.step(i64::try_from(down).unwrap());
        if let Some(line) = line {
            self.ok("view.cursor", json!({ "line": line }));
        }
    }

    pub fn kind(&mut self) -> String {
        let info = self.ok("doc.info", json!({}));
        info["kind"].as_str().unwrap().to_owned()
    }

    pub fn column(&mut self, col: usize) {
        self.ok("view.column", json!({"enabled": true}));
        if col > 0 {
            self.keys(&vec!["l"; col].join(" "));
        }
    }

    pub fn shot(&mut self) -> Shot {
        let mut rows = screen(&mut self.view);
        rows.pop();
        rows.remove(0);
        let info = self.ok("view.info", json!({}));
        let cursor = self.ok("view.cursor", json!({}));
        // `view.cursor` has an offset in the cursor mode alone.
        let offset = cursor["offset"].as_u64();
        Shot {
            rows,
            cursor_row: cursor["index"].as_i64().unwrap() - info["top"].as_i64().unwrap(),
            line: info["cursor"].as_u64().unwrap(),
            hscroll: info["hscroll"].as_u64().unwrap(),
            offset,
        }
    }

    /// The history entry the session is at, and its source line.
    pub fn session_place(&mut self) -> (u64, u64) {
        let list = self.ok("nav.history", json!({}));
        let index = list["index"].as_u64().unwrap();
        let at = usize::try_from(index).unwrap();
        let line = list["entries"][at]["location"]["pos"]["line"]
            .as_u64()
            .unwrap();
        (index, line)
    }

    pub fn goto_other(&mut self) {
        let other = self.other.to_str().unwrap().to_owned();
        self.ok("nav.goto", json!({"path": other}));
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.ok("view.resize", json!({"width": width, "height": height}));
    }

    pub fn rows(&mut self) -> usize {
        screen(&mut self.view).len() - 2
    }
}

/// How a place is left and gone back to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    /// `nav.goto` another file, then `nav.back`.
    GotoBack,
    /// `doc.open` another file, then `nav.back`.
    OpenBack,
    /// The same, back with the key `H`.
    GotoH,
    /// `nav.goto`, then `nav.jump` to the entry left.
    GotoJump,
    /// The place is left by `nav.back` and gone back to by `nav.forward`.
    BackForward,
    /// The same with the keys `H` and `L`.
    KeysBackForward,
}

pub const WAYS: [Way; 6] = [
    Way::GotoBack,
    Way::OpenBack,
    Way::GotoH,
    Way::GotoJump,
    Way::BackForward,
    Way::KeysBackForward,
];

/// Puts the viewer on a place with `place`, leaves it and comes back,
/// `between` done while away. Returns the screen left and the screen
/// come back to.
///
/// The two ways through Forward need an entry before the place: a viewer
/// that has none is given one first (a results list has its file).
pub fn there_and_back(
    viewer: &mut Viewer,
    way: Way,
    place: impl Fn(&mut Viewer),
    between: impl FnOnce(&mut Viewer),
) -> (Shot, Shot) {
    let first = viewer.session_place().0 == 0;
    if first && matches!(way, Way::BackForward | Way::KeysBackForward) {
        let start = viewer.doc.to_str().unwrap().to_owned();
        viewer.goto_other();
        viewer.ok("nav.goto", json!({ "path": start }));
    }
    place(viewer);
    let left = viewer.shot();
    let (entry, _) = viewer.session_place();
    match way {
        Way::GotoBack | Way::GotoH | Way::GotoJump => viewer.goto_other(),
        Way::OpenBack => {
            let other = viewer.other.to_str().unwrap().to_owned();
            viewer.ok("doc.open", json!({ "path": other }));
        }
        Way::BackForward => {
            viewer.ok("nav.back", json!({}));
        }
        Way::KeysBackForward => viewer.keys("H"),
    }
    between(viewer);
    match way {
        Way::GotoBack | Way::OpenBack => {
            viewer.ok("nav.back", json!({}));
        }
        Way::GotoH => viewer.keys("H"),
        Way::GotoJump => {
            viewer.ok("nav.jump", json!({ "index": entry }));
        }
        Way::BackForward => {
            viewer.ok("nav.forward", json!({}));
        }
        Way::KeysBackForward => viewer.keys("L"),
    }
    // A jump leaves the cursor mode: entered again, it is on the
    // character left.
    if left.offset.is_some() {
        viewer.ok("view.column", json!({"enabled": true}));
    }
    (left, viewer.shot())
}

/// Whether the top row is not the first of its line: a line starts
/// with its word `w000` (after `// ` in code).
pub fn top_is_cut(shot: &Shot) -> bool {
    let row = shot.rows[0].trim_start_matches("// ");
    !row.is_empty() && row.get(2..6) != Some("w000")
}

/// Rows scrolled down, and then the line the cursor is put on.
pub type Walk = (usize, Option<usize>);

/// Walks over [`MIXED`] that leave the top row cut, the cursor low, in
/// the middle and high on the screen (as near its edges as the scroll
/// margin lets it be), and on a later row of a wrapped line.
pub const WALKS: [Walk; 4] = [(12, Some(6)), (15, Some(7)), (12, Some(5)), (13, None)];

/// Walks over a list, stepped by entry: rows down, then up.
pub const LIST_WALKS: [(usize, usize); 7] =
    [(4, 0), (5, 0), (7, 0), (8, 0), (8, 1), (11, 2), (13, 3)];
