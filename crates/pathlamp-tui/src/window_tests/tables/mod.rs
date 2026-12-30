//! Tables that are longer than a window (release 5, large-tables-open): a
//! CSV file or a markdown table of some hundred rows and more.
//!
//! [`Pair`] is two viewers on one file that are given the same steps: one as
//! the reader's, and one whose area lays the whole document out
//! (`DocView::whole`), also after a resize and a reload. What they show and
//! say is compared after each step.
//!
//! * `property`: random tables ([`TableFile`]) under random steps.
//! * `counted`: how many rows are laid out, for a table and one of 8 times
//!   the rows.
//! * `far_down`: what a window far below the header shows and says of it.
//! * `far_right`: the far columns of a table of 250.
//! * `kept`: blocks of every kind, small tables among them, whose lines a
//!   window keeps when it slides.
//! * `many_columns`: how many bytes are laid out and held where rows are long.
//! * `placed_once`: that a motion of the cursor places the window once.
//! * `rows_without_text`: the line a motion goes on from in such a run.
//! * `runs`: the column cursor over runs of records without text.
//! * `runs_counted`: how many pieces are laid out to cross one.
//! * `search_sideways`: that a search from a view scrolled sideways does not lay
//!   out the place it leaves.

mod counted;
mod far_down;
mod far_right;
mod files;
mod kept;
mod many_columns;
mod placed_once;
mod property;
mod rows_without_text;
mod runs;
mod runs_counted;
mod search_sideways;

use std::path::Path;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_layout::Glyphs;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{Size, copied, dispatch, mouse_caps, ok, read_whole};
use crate::front_end::Viewing;
use crate::view::{DocView, render_screen};
use crate::{Client, Event, EventLoop, Screen};

/// The most cells of a piece of a table (`crates/pathlamp-layout`).
const PIECE_CELLS: usize = 512;

/// A watcher that reports nothing: a test reloads the file itself.
struct NoWatch;

impl pathlamp_core::FileWatcher for NoWatch {
    fn watch(&mut self, _: &Path) -> std::io::Result<()> {
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A viewer of `size` on the file at `path`, whose area lays the whole
/// document out if `whole`, with the mouse on, no watcher, and implicit links
/// off until [`Viewer::weave`]. Its first frame is drawn.
struct Viewer {
    view: EventLoop,
    size: Size,
    /// Whether [`Viewer::weave`] was called: a reload looks for the links
    /// anew.
    weaves: bool,
}

impl Viewer {
    fn new(path: &Path, size: Size, whole: bool) -> Viewer {
        Viewer::with(path, size, |area| area.whole = whole)
    }

    /// One whose area is made ready by `prepare` before it is given the
    /// document.
    fn with(path: &Path, size: Size, prepare: impl FnOnce(&mut DocView)) -> Viewer {
        let mut session = Session::with_extensions(&[crate::register, super::clip_copy]);
        session.set_watcher_factory(Box::new(|_| Ok(Box::new(NoWatch))));
        session.set_cache_dir(None);
        let off = json!({"name": "nav.implicit_links", "value": false});
        session.dispatch("config.set", off).unwrap();
        let mut view = EventLoop::new(session, Client::new_virtual(mouse_caps()), size);
        prepare(view.view_mut().area_mut());
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        read_whole(&mut view);
        Viewer {
            view,
            size,
            weaves: false,
        }
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        ok(&mut self.view, method, params)
    }

    fn mouse(&mut self, gesture: Mouse) {
        self.view.sender().send(Event::Mouse(gesture)).unwrap();
        self.view.turn().unwrap();
    }

    /// Turns the implicit links on and waits until they are woven in.
    fn weave(&mut self) {
        let on = json!({"name": "nav.implicit_links", "value": true});
        self.ok("config.set", on);
        self.weaves = true;
        self.until_woven();
    }

    /// Waits until the links of the document shown are found and woven in.
    fn until_woven(&mut self) {
        if dispatch(&mut self.view, "doc.links", json!({})).is_err() {
            return;
        }
        let started = Instant::now();
        while self.ok("doc.links", json!({}))["complete"] != json!(true) {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "no links were found"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        // The turn after the job's end shows them.
        self.ok("job.list", json!({}));
    }

    /// Does `step`; what it answered, an error as its code.
    fn act(&mut self, step: &Action) -> Value {
        match step {
            Action::Run(method, params) => {
                let done = dispatch(&mut self.view, method, params.clone());
                if *method == "view.resize" {
                    let side = |name: &str| u16::try_from(params[name].as_u64().unwrap()).unwrap();
                    (self.size.width, self.size.height) = (side("width"), side("height"));
                }
                if self.weaves && *method == "doc.reload" {
                    self.until_woven();
                }
                done.unwrap_or_else(|error| json!({"error": error["code"]}))
            }
            Action::Click(col, row) => {
                let button = MouseButton::Left;
                let (col, row) = (*col, *row);
                self.mouse(Mouse::Click { button, col, row });
                Value::Null
            }
            Action::Drag(from, to) => {
                let button = MouseButton::Left;
                let (from, to) = (*from, *to);
                self.mouse(Mouse::Motion { button, from, to });
                self.mouse(Mouse::Drag { button, from, to });
                Value::Null
            }
            Action::Weave => {
                self.weave();
                Value::Null
            }
        }
    }

    fn shown(&mut self) -> Shown {
        let said = ["view.info", "view.cursor", "sel.get", "session.info"].map(|asked| {
            let answer = dispatch(&mut self.view, asked, json!({}));
            let answer = answer.unwrap_or_else(|error| json!({"error": error["code"]}));
            if asked == "session.info" {
                return answer["location"].clone();
            }
            answer
        });
        let screen = render_screen(self.view.view_mut(), self.size);
        Shown { screen, said }
    }

    /// The rows of the screen.
    fn rows(&mut self) -> Vec<String> {
        super::rows(&mut self.view)
    }

    /// The table rows that the area's layout holds a line of.
    fn rows_held(&mut self) -> usize {
        let lines = &self.view.view_mut().area().layout.lines;
        let mut rows: Vec<_> = lines
            .iter()
            .filter_map(|line| Some((&line.block, line.row?)))
            .collect();
        rows.dedup();
        rows.len()
    }
}

/// What a viewer shows and says: its screen, `view.info` (the top line, the
/// percent and the sideways scroll), `view.cursor`, `sel.get` and the
/// session's place.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    screen: Screen,
    said: [Value; 4],
}

/// Something done to a viewer.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    Run(&'static str, Value),
    /// At a cell, from 1.
    Click(u16, u16),
    Drag((u16, u16), (u16, u16)),
    /// The implicit links come.
    Weave,
}

/// Two viewers on one file, one with a window and one of the whole document.
struct Pair {
    windowed: Viewer,
    whole: Viewer,
    dir: TempDir,
    name: &'static str,
}

impl Pair {
    /// On `text` saved as `name`, beside an `other.md`.
    fn new(name: &'static str, text: &str, size: Size) -> Pair {
        let (dir, path) = super::temp_file(name, text);
        std::fs::write(dir.path().join("other.md"), "# Other\n\nmore\n").unwrap();
        copied();
        Pair {
            windowed: Viewer::new(&path, size, false),
            whole: Viewer::new(&path, size, true),
            dir,
            name,
        }
    }

    /// Writes `text` to the file, which a reload then shows.
    fn write(&self, text: &str) {
        std::fs::write(self.dir.path().join(self.name), text).unwrap();
    }

    /// Does `step` in both; how they differ after it.
    fn act(&mut self, step: &Action) -> Result<(), String> {
        let got = (self.windowed.act(step), copied());
        let want = (self.whole.act(step), copied());
        if got != want {
            return Err(format!("the answer, window: {got:?}\nwhole: {want:?}"));
        }
        self.alike()
    }

    /// How what the two show differs.
    fn alike(&mut self) -> Result<(), String> {
        let (got, want) = (self.windowed.shown(), self.whole.shown());
        if got.said != want.said {
            return Err(format!(
                "window: {:#?}\nwhole: {:#?}\nwindow: {:#?}\nwhole: {:#?}",
                got.said,
                want.said,
                self.windowed.rows(),
                self.whole.rows()
            ));
        }
        if got.screen != want.screen {
            let cells = |shown: &Shown| shown.screen.buffer.content.clone();
            let (own, other) = (cells(&got), cells(&want));
            let at = own.iter().zip(&other).position(|(a, b)| a != b);
            let cell = at.map(|at| {
                let columns = usize::from(self.windowed.size.width);
                (at / columns, at % columns, &own[at], &other[at])
            });
            return Err(format!(
                "the screens, or their styles or links, first at (row, column, window's, \
                 whole's) {cell:?}: window: {:#?}\nwhole: {:#?}",
                self.windowed.rows(),
                self.whole.rows()
            ));
        }
        self.held_alike()
    }

    /// How the lines the window holds, and what each shows of the source,
    /// differ from those of the whole document.
    fn held_alike(&mut self) -> Result<(), String> {
        let window = self.windowed.view.view_mut().area();
        let whole = self.whole.view.view_mut().area();
        for (at, line) in window.layout.lines.iter().enumerate() {
            let global = window.base + at;
            if whole.layout.lines.get(global) != Some(line) {
                return Err(format!("line {global}: {line:?}"));
            }
            let (got, want) = (window.line_source(at), whole.line_source(global));
            if got != want {
                let held = window.base..window.base + window.layout.lines.len();
                return Err(format!(
                    "line {global} of {held:?} shows {got:?}, in the whole {want:?}"
                ));
            }
        }
        Ok(())
    }

    #[track_caller]
    fn both(&mut self, method: &'static str, params: Value) {
        let step = Action::Run(method, params);
        if let Err(differ) = self.act(&step) {
            panic!("{step:?}: {differ}");
        }
    }
}
