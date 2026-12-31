//! A viewer on the virtual client whose terminal can be changed, with the
//! terminal that reads what it is sent, and a gate that the workers which draw
//! wait at.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use pathlamp_core::jobs::State;
use pathlamp_core::{CellPixels, Ink, PictureLook, Session};
use pathlamp_draw::{Bitmap, formula_bitmap, formula_line_bitmap, formula_svg};
use pathlamp_layout::Glyphs;
use pathlamp_term::query::Rgb;
use pathlamp_term::{Background, Caps, CellSize, Images};
use pathlamp_theme::Theme;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Screen, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{Reader, plain_caps, send_all};
use crate::terminal::{Shown, fingerprint};
use crate::{no_watch, png_pixels};

/// Far more than any drawing here takes on a loaded machine.
const GIVE_UP: Duration = Duration::from_secs(30);

pub const SIZE: Size = Size {
    width: 60,
    height: 24,
};

/// What the terminal says of its text.
pub const TOLD: Rgb = Rgb {
    r: 200,
    g: 180,
    b: 160,
};

/// The inks where it says nothing, on a dark background and on a light one.
pub const LIGHT_GREY: Rgb = Rgb {
    r: 0xd0,
    g: 0xd0,
    b: 0xd0,
};
pub const DARK_GREY: Rgb = Rgb {
    r: 0x30,
    g: 0x30,
    b: 0x30,
};

pub const SMALL: (u16, u16) = (9, 17);
pub const LARGE: (u16, u16) = (20, 40);

/// Of a terminal with pictures in cells of `cell` pixels.
pub fn caps((width, height): (u16, u16)) -> Caps {
    Caps {
        images: Images::Kitty,
        cell_size: Some(CellSize { width, height }),
        ..plain_caps()
    }
}

pub fn look((width, height): (u16, u16), ink: Rgb) -> PictureLook {
    PictureLook {
        cell: CellPixels { width, height },
        ink: Ink {
            red: ink.r,
            green: ink.g,
            blue: ink.b,
        },
    }
}

/// The formula `tex` as a picture in a room of `cols` columns, if it is one.
pub fn made(tex: &str, look: PictureLook, cols: usize) -> Option<Arc<Bitmap>> {
    type Key = (String, PictureLook, usize);
    static MADE: OnceLock<Mutex<HashMap<Key, Option<Arc<Bitmap>>>>> = OnceLock::new();
    let mut known = MADE.get_or_init(Mutex::default).lock().unwrap();
    let key = (tex.to_owned(), look, cols);
    let made = known.entry(key).or_insert_with(|| {
        let set = formula_svg(tex, true).ok()?;
        formula_bitmap(&set, look, cols).ok().map(Arc::new)
    });
    made.clone()
}

/// The formula `tex` in a room that it fits.
#[track_caller]
pub fn right(tex: &str, look: PictureLook) -> Arc<Bitmap> {
    made(tex, look, 500).unwrap_or_else(|| panic!("not drawn: {tex}"))
}

/// The formula `tex` within a line of text.
#[track_caller]
pub fn in_line(tex: &str, look: PictureLook) -> Bitmap {
    let made = formula_svg(tex, false).and_then(|set| formula_line_bitmap(&set, look));
    made.unwrap_or_else(|why| panic!("{why:?}: {tex}"))
}

/// All of `bitmap` on the screen, its first cell at (`x`, `y`).
pub fn whole(bitmap: &Bitmap, x: u32, y: u32) -> Shown {
    Shown {
        picture: fingerprint(&bitmap.png),
        x,
        y,
        part: [0, 0, bitmap.cols.into(), bitmap.rows.into()],
    }
}

/// Where the workers wait before they draw, while it is shut.
#[derive(Clone)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn set(&self, open: bool) {
        *self.0.0.lock().unwrap() = open;
        self.0.1.notify_all();
    }

    pub fn open(&self) {
        self.set(true);
    }

    pub fn shut(&self) {
        self.set(false);
    }
}

/// How a viewer is opened.
#[derive(Clone)]
pub struct Setup {
    pub size: Size,
    pub caps: Caps,
    pub foreground: Option<Rgb>,
    /// Whether the gate is open from the start.
    pub open: bool,
    /// The option `view.draw`.
    pub draw: bool,
}

impl Default for Setup {
    /// A terminal with pictures that has answered everything.
    fn default() -> Setup {
        Setup {
            size: SIZE,
            caps: caps(SMALL),
            foreground: Some(TOLD),
            open: true,
            draw: true,
        }
    }
}

pub struct Viewer {
    pub view: EventLoop,
    pub reader: Reader,
    pub gate: Gate,
    pub path: PathBuf,
    pub dir: TempDir,
}

impl Drop for Viewer {
    /// Lets the workers that a failed test leaves behind end.
    fn drop(&mut self) {
        self.gate.open();
    }
}

impl Viewer {
    /// A viewer of `text`, its first frame drawn and read.
    pub fn new(text: &str, setup: Setup) -> Viewer {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-tui-mathematics-")
            .tempdir()
            .unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        let path = dir.path().canonicalize().unwrap().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        session.set_cache_dir(None);
        no_watch::unwatched(&mut session);
        let gate = Gate(Arc::new((Mutex::new(setup.open), Condvar::new())));
        let held = gate.clone();
        session.hold_drawing(move || {
            let (open, changed) = &*held.0;
            let mut open = open.lock().unwrap();
            while !*open {
                open = changed.wait(open).unwrap();
            }
        });
        let draw = json!({"name": "view.draw", "value": setup.draw});
        session.dispatch("config.set", draw).unwrap();
        let mut client = Client::new_virtual(setup.caps.clone());
        client.set_virtual_terminal(setup.caps.clone(), setup.foreground);
        let mut view = EventLoop::new(session, client, setup.size);
        view.view_mut().set_background(setup.caps.background);
        let mut reader = Reader::new();
        set_cell(&mut reader, &setup.caps);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        let mut viewer = Viewer {
            view,
            reader,
            gate,
            path,
            dir,
        };
        viewer.read();
        viewer
    }

    /// A viewer of `text` that has drawn all it draws.
    pub fn drawn(text: &str, setup: Setup) -> Viewer {
        let mut viewer = Viewer::new(text, setup);
        viewer.settle();
        viewer
    }

    /// Sends all there is to send and has the terminal read it.
    #[track_caller]
    pub fn read(&mut self) {
        send_all(self.view.front_end_mut());
        self.reader.read(self.view.front_end());
    }

    /// One turn, which has an event to wait for, and what it shows.
    #[track_caller]
    pub fn turn(&mut self) {
        self.view.turn().unwrap();
        self.read();
    }

    /// Runs a command and shows its frame.
    #[track_caller]
    pub fn try_run(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = channel();
        let command = Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        };
        self.view.sender().send(command).unwrap();
        loop {
            self.turn();
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
        }
    }

    #[track_caller]
    pub fn run(&mut self, method: &str, params: Value) -> Value {
        let result = self.try_run(method, params);
        result.unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    /// The terminal has answered, or its font has changed: what the input
    /// thread sends the loop then, and the turn of it.
    #[track_caller]
    pub fn answer(&mut self, caps: &Caps, foreground: Option<Rgb>) {
        let client = self.view.front_end_mut();
        client.set_virtual_terminal(caps.clone(), foreground);
        set_cell(&mut self.reader, caps);
        let changed = pathlamp_term::input::Input::CapsChanged;
        let event = pathlamp_tui::input::loop_event(changed).unwrap();
        self.view.sender().send(event).unwrap();
        self.turn();
    }

    /// Has the next frame drawn in `theme`.
    pub fn set_theme(&mut self, theme: Theme) {
        self.view.view_mut().set_theme(theme);
    }

    /// The terminal has another background, and the view that theme.
    #[track_caller]
    pub fn on(&mut self, caps: &Caps, background: Background, foreground: Option<Rgb>) {
        let caps = Caps {
            background,
            ..caps.clone()
        };
        self.view.view_mut().set_background(background);
        self.answer(&caps, foreground);
    }

    /// The drawing jobs there have been.
    pub fn drawings(&mut self) -> Vec<State> {
        let jobs = self.view.session_mut().jobs_as_known().into_iter();
        let drawings = jobs.filter(|(_, command, _)| command == "doc.draw");
        drawings.map(|(.., state)| state).collect()
    }

    pub fn is_drawing(&mut self) -> bool {
        self.drawings().contains(&State::Running)
    }

    /// Whether any job runs.
    pub fn is_busy(&mut self) -> bool {
        let jobs = self.view.session_mut().jobs_as_known();
        jobs.iter().any(|(.., state)| *state == State::Running)
    }

    /// Turns the loop until no job runs and none was started by what the last
    /// one left; `seen` is called after each turn.
    #[track_caller]
    pub fn settle_with(&mut self, mut seen: impl FnMut(&mut Viewer)) {
        let (mut quiet, mut before) = (0, Vec::new());
        while quiet < 2 {
            let was_busy = self.is_busy();
            if was_busy {
                // The end of a job is the event it waits for.
                self.turn();
            } else {
                self.run("view.info", json!({}));
            }
            // A job may begin and end within one turn, and what it leaves is
            // taken later: a turn that brings a new job is not quiet.
            let jobs = self.view.session_mut().jobs_as_known().into_iter();
            let ids: Vec<String> = jobs.map(|(id, ..)| id).collect();
            let is_new = std::mem::replace(&mut before, ids) != before;
            quiet = if was_busy || is_new { 0 } else { quiet + 1 };
            seen(self);
        }
    }

    #[track_caller]
    pub fn settle(&mut self) {
        self.settle_with(|_| {});
    }

    /// Turns the loop, with nothing sent to it, until `there` holds: what a
    /// reader sees who presses no key.
    #[track_caller]
    pub fn turn_until(&mut self, there: impl Fn(&Viewer) -> bool) {
        let (done, wait) = channel::<()>();
        let sender = self.view.sender();
        // A loop that nothing wakes is woken in the end, to fail.
        let woken = std::thread::spawn(move || {
            let late = wait.recv_timeout(GIVE_UP) == Err(RecvTimeoutError::Timeout);
            if late {
                let _ = sender.send(Event::Resumed);
            }
            late
        });
        while !there(self) && !woken.is_finished() {
            self.turn();
        }
        drop(done);
        assert!(!woken.join().unwrap(), "it did not come by itself");
    }

    /// The parts of pictures on the terminal's screen.
    pub fn shown(&self) -> Vec<Shown> {
        self.reader.terminal.shown()
    }

    /// The screen as the client is given it.
    pub fn screen(&mut self) -> Screen {
        let view = self.view.view_mut();
        render_screen(view, view.size().unwrap())
    }

    /// The rows of the screen, without the blanks at their ends.
    pub fn rows(&mut self) -> Vec<String> {
        let buffer = self.screen().buffer;
        let row = |y| -> String {
            let cells = (0..buffer.area.width).map(|x| buffer[(x, y)].symbol());
            cells.collect::<String>().trim_end().to_owned()
        };
        (0..buffer.area.height).map(row).collect()
    }

    /// The rows of the document.
    pub fn body(&mut self) -> Vec<String> {
        let rows = self.rows();
        rows[1..rows.len() - 1].to_vec()
    }

    /// Whether the document shows `source`, which is of one formula only.
    pub fn has_source(&mut self, source: &str) -> bool {
        self.body().iter().any(|row| row.contains(source))
    }

    /// The ink of every picture on the terminal's screen, as its pixels are.
    #[track_caller]
    pub fn inks(&self) -> Vec<Rgb> {
        let shown = self.shown();
        shown.iter().map(|one| self.ink_of(one.picture)).collect()
    }

    /// The one colour of the opaque pixels of a picture that was sent.
    #[track_caller]
    fn ink_of(&self, picture: u64) -> Rgb {
        let png = self.reader.terminal.png(picture).expect("it was sent");
        ink_of(png)
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path.with_file_name(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    /// The document has become `text`, and is read again.
    #[track_caller]
    pub fn reload(&mut self, text: &str) {
        self.write("doc.md", text);
        self.run("doc.reload", json!({}));
    }
}

/// The one colour of the opaque pixels of `png`.
#[track_caller]
pub fn ink_of(png: &[u8]) -> Rgb {
    let pixels = png_pixels::read(png).unwrap().pixels;
    let mut opaque = pixels.iter().filter(|[.., opaque]| *opaque == 255);
    let first = *opaque.next().expect("it has ink");
    assert!(opaque.all(|pixel| *pixel == first), "of one colour");
    let [r, g, b, _] = first;
    Rgb { r, g, b }
}

/// The terminal reads what comes next in the cells of `caps`.
fn set_cell(reader: &mut Reader, caps: &Caps) {
    if let Some(CellSize { width, height }) = caps.cell_size {
        reader.terminal.set_cell((width.into(), height.into()));
    }
}

/// `count` different formulas, each after a paragraph with its number:
/// `Above1.` and on.
pub fn many(count: usize) -> String {
    let one = |n: usize| format!("Above{n}.\n\n$$\n{}\n$$\n\n", numbered(n));
    (1..=count).map(one).collect()
}

/// The formula `n` of [`many`].
pub fn numbered(n: usize) -> String {
    format!("\\frac{{a_{{{n}}} + b}}{{c}}")
}
