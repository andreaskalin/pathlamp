//! A viewer on the virtual client, of a document whose text fills the
//! document area with one character, [`FILL`], so that whatever else is on
//! a cell of it was drawn over the text.

use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Room, Screen, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{picture, picture_caps};
use crate::no_watch;

/// One column wide, and in nothing else the viewer shows.
pub const FILL: char = 'ᐁ';

/// Far more than any job here takes on a loaded machine.
const GIVE_UP: Duration = Duration::from_secs(60);

/// A project of three files; `doc.md` has more text than any screen here,
/// with two links in it, and headings after it.
pub fn project() -> TempDir {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-pictures-")
        .tempdir()
        .unwrap();
    std::fs::create_dir_all(dir.path().join(".git")).unwrap();
    let fill = |count| FILL.to_string().repeat(count);
    let text = format!(
        "{}[{}](a.md){}[{}](b.md){}\n\n# QU1\n\n# QU2\n",
        fill(3),
        fill(4),
        fill(43),
        fill(4),
        fill(4000),
    );
    for (name, text) in [("doc.md", &*text), ("a.md", "# A\n"), ("b.md", "# B\n")] {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

pub fn viewer(dir: &Path, size: Size) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    no_watch::unwatched(&mut session);
    let mut view = EventLoop::new(session, Client::new_virtual(picture_caps()), size);
    let path = dir.canonicalize().unwrap().join("doc.md");
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    settle(&mut view);
    view
}

pub fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    let command = Event::Command {
        method: method.into(),
        params,
        reply: Some(reply),
    };
    view.sender().send(command).unwrap();
    // A collected job is a turn of its own, ahead of the command.
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

/// Turns the loop until no job runs and none was started by what the last
/// one left; the last turn shows a frame.
pub fn settle(view: &mut EventLoop) {
    let started = Instant::now();
    let (mut quiet, mut before) = (0, Vec::new());
    while quiet < 2 {
        assert!(started.elapsed() < GIVE_UP, "a job never ended");
        let jobs = dispatch(view, "job.list", json!({})).unwrap()["jobs"].clone();
        let running = |job: &Value| job["state"] == "running";
        // A job may begin and end within the turns of one look, and what it
        // leaves is taken later: a look that has a new job is not quiet.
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

/// The screen as the client is given it.
pub fn rendered(view: &mut EventLoop) -> Screen {
    let view = view.view_mut();
    let size = view.size().unwrap();
    render_screen(view, size)
}

/// The symbols of the row `y` of `screen`, run together.
pub fn row(screen: &Screen, y: u16) -> String {
    let cells = (0..screen.buffer.area.width).map(|x| screen.buffer[(x, y)].symbol());
    cells.collect()
}

/// The room of a picture of that many cells.
pub fn room((x, y): (i32, i32), (cols, rows): (u16, u16)) -> Room {
    Room {
        // Pictures of one size differ by their length.
        picture: picture(
            cols,
            rows,
            200 + usize::from(cols) * 100 + usize::from(rows),
        ),
        x,
        y,
        cols,
        rows,
    }
}
