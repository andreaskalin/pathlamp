//! Shared by the tests of markdown shown as it is written (markdown 6,
//! markdown-as-written): a viewer on the virtual client over files in a
//! directory of its own, the switch, and readers for what it shows.
//!
//! What a source view must look like is not worked out here: it is asked
//! of a viewer on the same text saved as a `.txt` file.
//!
//! Nothing is waited for by time: [`Viewer::settle`] turns the loop until
//! no job runs.
#![allow(dead_code)]

#[path = "../no_watch/mod.rs"]
pub mod no_watch;

#[path = "../../../../test-support/whole_file.rs"]
mod whole_file;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;
pub use whole_file::read_whole;

pub const SIZE: Size = Size {
    width: 60,
    height: 20,
};

/// Far more than any job here takes on a loaded machine.
const GIVE_UP: Duration = Duration::from_secs(60);

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
    truncated: bool,
}

/// A stand-in for the `clip.copy` of the `pathlamp` crate, which records
/// the text it is given.
fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            let bytes = params.text.len();
            COPIED.with(|copied| copied.borrow_mut().push(params.text));
            Ok::<_, Error>(Sent {
                bytes,
                truncated: false,
            })
        },
    )
}

/// What was last copied.
pub fn copied() -> Option<String> {
    COPIED.with(|copied| copied.borrow().last().cloned())
}

pub fn caps(color: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(color),
            osc8: Some(true),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// Where the reader is, and what is shown of the document.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub cursor: Value,
    /// The cursor's row on the screen, from 0 under the breadcrumbs.
    pub row: u64,
    pub hscroll: Value,
    pub body: Vec<String>,
}

pub struct Viewer {
    pub view: EventLoop,
    pub dir: PathBuf,
    size: Size,
    _tmp: TempDir,
}

/// The files `files` in a new directory.
pub fn directory(files: &[(&str, &str)]) -> TempDir {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-written-")
        .tempdir()
        .unwrap();
    for (name, text) in files {
        let path = tmp.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    tmp
}

/// A viewer of `size` over `files`, showing the first; its first frame
/// is drawn. `options` are set before the document is opened.
pub fn viewer_with(files: &[(&str, &str)], size: Size, options: &[(&str, Value)]) -> Viewer {
    viewer_in(ColorDepth::Rgb, files, size, options)
}

/// [`viewer_with`] on a terminal with the colours `color`; with none, code
/// is not coloured and no job is started for that.
pub fn viewer_in(
    color: ColorDepth,
    files: &[(&str, &str)],
    size: Size,
    options: &[(&str, Value)],
) -> Viewer {
    let tmp = directory(files);
    let dir = tmp.path().canonicalize().unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register, stand_in_clip_copy]);
    session.set_cache_dir(None);
    no_watch::unwatched(&mut session);
    for (name, value) in options {
        session
            .dispatch("config.set", json!({"name": name, "value": value}))
            .unwrap();
    }
    let mut view = EventLoop::new(session, Client::new_virtual(caps(color)), size);
    view.open(dir.join(files[0].0).to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    read_whole(&mut view);
    Viewer {
        view,
        dir,
        size,
        _tmp: tmp,
    }
}

/// A viewer on `text` saved as `doc.md`, beside `other.md` and `a.md`.
pub fn viewer(text: &str) -> Viewer {
    viewer_with(
        &[
            ("doc.md", text),
            ("other.md", "# Other\n\nbody of **other**\n"),
            ("a.md", "# A\n\nbody of a\n"),
        ],
        SIZE,
        &[],
    )
}

/// [`viewer`], switched to the text as it is written.
pub fn written(text: &str) -> Viewer {
    let mut v = viewer(text);
    v.write_out();
    v
}

/// What the switch answers when the text is shown as it is written.
pub fn as_written() -> Value {
    json!({"kind": "markdown", "enabled": false, "formatted": false})
}

/// What the switch answers when the document is rendered.
pub fn as_rendered() -> Value {
    json!({"kind": "markdown", "enabled": true, "formatted": true})
}

/// The rows a viewer of `size` gives `text` as a plain text file, from
/// the top.
pub fn text_rows(text: &str, size: Size, options: &[(&str, Value)]) -> Vec<String> {
    text_viewer(text, size, options).body()
}

/// A viewer on `text` saved as `doc.txt`, never formatted as data.
pub fn text_viewer(text: &str, size: Size, options: &[(&str, Value)]) -> Viewer {
    let mut all = vec![("format.auto", json!("never"))];
    all.extend(options.iter().cloned());
    viewer_with(
        &[
            ("doc.txt", text),
            ("other.md", "# Other\n\nbody of **other**\n"),
        ],
        size,
        &all,
    )
}

impl Viewer {
    pub fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    pub fn write_file(&self, name: &str, text: &str) {
        std::fs::write(self.dir.join(name), text).unwrap();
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
        // A collected job is a turn of its own, ahead of the command.
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
        }
    }

    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params.clone())
            .unwrap_or_else(|error| panic!("{method} {params}: {error}"))
    }

    /// Several commands in one request, a batch: the view catches up with
    /// them once, after the last.
    pub fn batch(&mut self, commands: &[(&str, Value)]) -> Vec<Value> {
        let request: Vec<Value> = commands
            .iter()
            .enumerate()
            .map(|(id, (method, params))| {
                json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
            })
            .collect();
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Line {
                line: json!(request).to_string(),
                reply,
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(line) = answer.try_recv() {
                return serde_json::from_str(&line).unwrap();
            }
        }
    }

    /// Keys as the terminal delivers them, with the turns they take.
    pub fn press(&mut self, notations: &[&str]) {
        for notation in notations {
            self.view
                .sender()
                .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
                .unwrap();
        }
        self.ok("job.list", json!({}));
    }

    pub fn set(&mut self, name: &str, value: impl Into<Value>) {
        self.ok("config.set", json!({"name": name, "value": value.into()}));
    }

    /// Turns the loop until no job runs and none was started by what the
    /// last one left.
    pub fn settle(&mut self) {
        let started = Instant::now();
        let (mut quiet, mut before) = (0, Vec::new());
        while quiet < 2 {
            assert!(started.elapsed() < GIVE_UP, "a job never ended");
            let jobs = self.ok("job.list", json!({}))["jobs"].clone();
            let running = |job: &Value| job["state"] == "running";
            // A job may begin and end within the turns of one look, and what
            // it leaves is taken later: a look that has a new job is not quiet.
            let jobs = jobs.as_array().unwrap();
            let ids: Vec<Value> = jobs.iter().map(|job| job["job"].clone()).collect();
            let is_new = std::mem::replace(&mut before, ids) != before;
            if is_new || jobs.iter().any(running) {
                quiet = 0;
                std::thread::yield_now();
            } else {
                quiet += 1;
            }
        }
    }

    /// Shows the text as it is written.
    pub fn write_out(&mut self) {
        let answer = self.ok("view.format", json!({"enabled": false}));
        assert_eq!(answer, as_written());
    }

    /// Shows the document rendered.
    pub fn render(&mut self) {
        let answer = self.ok("view.format", json!({"enabled": true}));
        assert_eq!(answer, as_rendered());
    }

    pub fn info(&mut self) -> Value {
        self.ok("view.info", json!({}))
    }

    /// `format` of `view.info`.
    pub fn format(&mut self) -> Value {
        self.info()["format"].clone()
    }

    pub fn screen(&mut self) -> Vec<String> {
        serde_json::from_value(self.ok("view.render", json!({}))["lines"].clone()).unwrap()
    }

    /// The rows between the breadcrumbs and the status line.
    pub fn body(&mut self) -> Vec<String> {
        let rows = self.screen();
        rows[1..rows.len() - 1].to_vec()
    }

    /// [`body`](Self::body) as the last turn left it: asked of the
    /// session between two turns, so that nothing the view would catch up
    /// with in another turn is on it.
    pub fn frame(&mut self) -> Vec<String> {
        let shown = self
            .view
            .session_mut()
            .dispatch("view.render", json!({}))
            .unwrap();
        let rows: Vec<String> = serde_json::from_value(shown["lines"].clone()).unwrap();
        rows[1..rows.len() - 1].to_vec()
    }

    pub fn status(&mut self) -> String {
        self.screen().pop().unwrap()
    }

    pub fn shows(&mut self, text: &str) -> bool {
        self.body().iter().any(|row| row.contains(text))
    }

    #[track_caller]
    pub fn assert_shows(&mut self, text: &str) {
        let body = self.body();
        assert!(
            body.iter().any(|row| row.contains(text)),
            "{text:?} is not shown: {body:#?}"
        );
    }

    /// The document is shown as it is written: `view.info` says so and
    /// `text`, which only the source has, is on the screen.
    #[track_caller]
    pub fn assert_written(&mut self, text: &str) {
        assert_eq!(self.format(), as_written());
        self.assert_shows(text);
    }

    /// The source line of the cursor.
    pub fn line(&mut self) -> u64 {
        self.ok("view.cursor", json!({}))["line"].as_u64().unwrap()
    }

    pub fn go_to(&mut self, line: u64) {
        self.ok("view.cursor", json!({"line": line}));
    }

    pub fn place(&mut self) -> Place {
        let cursor = self.ok("view.cursor", json!({}));
        let info = self.info();
        Place {
            row: cursor["index"].as_u64().unwrap() - info["top"].as_u64().unwrap(),
            cursor,
            hscroll: info["hscroll"].clone(),
            body: self.body(),
        }
    }

    /// The text of the cursor's row.
    pub fn cursor_row(&mut self) -> String {
        let place = self.place();
        let row = usize::try_from(place.row).unwrap();
        assert!(row < place.body.len(), "the cursor is off the screen");
        place.body[row].clone()
    }

    /// The name of the session's current document.
    pub fn current(&mut self) -> String {
        let path = self.ok("doc.info", json!({}))["path"].clone();
        let path = path.as_str().unwrap();
        path.rsplit('/').next().unwrap().to_owned()
    }

    /// Of each cell from where `needle` starts on the first row of the
    /// document that holds it, whether it is drawn reversed.
    pub fn marked(&mut self, needle: &str) -> Vec<bool> {
        let (x, y) = self.cell(needle);
        let width = u16::try_from(needle.chars().count()).unwrap();
        (x..x + width)
            .map(|x| self.view.front_end().style_at(x, y).unwrap().reverse)
            .collect()
    }

    /// The cell `needle` starts at, from 0, on the first row of the
    /// document that holds it. For rows of narrow characters.
    #[track_caller]
    pub fn cell(&mut self, needle: &str) -> (u16, u16) {
        let body = self.body();
        for (y, row) in body.iter().enumerate() {
            if let Some(at) = row.find(needle) {
                let x = row[..at].chars().count();
                return (u16::try_from(x).unwrap(), u16::try_from(y + 1).unwrap());
            }
        }
        panic!("{needle:?} is not shown: {body:#?}");
    }

    /// The hyperlink of each cell of `needle`.
    #[track_caller]
    pub fn hyperlinks(&mut self, needle: &str) -> Vec<Option<String>> {
        let (x, y) = self.cell(needle);
        let width = u16::try_from(needle.chars().count()).unwrap();
        let screen = render_screen(self.view.view_mut(), self.size);
        (x..x + width)
            .map(|x| screen.link_at(x, y).map(str::to_owned))
            .collect()
    }
}
