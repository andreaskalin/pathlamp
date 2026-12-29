//! Shared by the tests of the images of a document in the viewer (markdown 6,
//! images-in-the-terminal): image files made here, each of one colour, by which
//! it is known on the screen; a viewer on a terminal with pictures beside whose
//! document they are; and a door that the reader of images stands at.
//!
//! A test program that uses it has `draw_common` and `mouse_select_common` at
//! its root.
#![allow(dead_code)]

#[path = "../../../../test-support/png_pixels.rs"]
mod png_pixels;
#[path = "../../../../test-support/png_writer.rs"]
mod png_writer;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use pathlamp_core::{ImageStep, Session};
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Size, Viewing};
#[allow(unused_imports)]
pub use png_writer::{damaged, png};
use ratatui::buffer::Cell;
use ratatui::style::Modifier;
use serde_json::json;

use crate::draw_common::*;
use crate::mouse_select_common::stand_in_clip_copy;

/// The pixels of a cell of the terminal.
pub const CELL: (u32, u32) = (10, 20);

/// What does not come within this never does.
pub const TIMEOUT: Duration = Duration::from_secs(20);

/// The files there may be, each with the colour of all its pixels.
const COLOURS: [(&str, [u8; 3]); 8] = [
    ("red.png", [200, 40, 40]),
    ("green.png", [40, 200, 40]),
    ("blue.png", [40, 40, 200]),
    ("gold.png", [200, 200, 40]),
    ("pink.png", [200, 40, 200]),
    ("teal.png", [40, 200, 200]),
    ("grey.png", [120, 120, 120]),
    ("dark.png", [40, 40, 40]),
];

/// What [`images_on`] calls a picture that is of none of these files.
pub const FORMULA: &str = "a formula";

/// The bytes of the image file `name`, `width` by `height` pixels.
pub fn image(name: &str, (width, height): (u32, u32)) -> Vec<u8> {
    let of = COLOURS.iter().find(|(file, _)| *file == name);
    let (_, colour) = of.unwrap_or_else(|| panic!("no colour for {name}"));
    png(width, height, |_, _| *colour)
}

/// What the readers of images do, and at which files they wait.
#[derive(Default)]
struct Watched {
    /// Each step that began, in order.
    begun: Vec<(String, ImageStep)>,
    held: Vec<(String, ImageStep)>,
}

/// Sees every step of the readers of images before a file is looked at, and
/// holds those it is told to until they are let go, at the latest when it is
/// dropped.
pub struct Door {
    at: Arc<(Mutex<Watched>, Condvar)>,
    /// The thread of the test, which is the loop's.
    main: ThreadId,
}

impl Default for Door {
    fn default() -> Door {
        Door {
            at: Arc::default(),
            main: thread::current().id(),
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.let_all_go();
    }
}

impl Door {
    /// Has the readers of a session come here.
    fn stand_in(&self) -> impl FnOnce(&mut Session) + 'static {
        let (at, main) = (Arc::clone(&self.at), self.main);
        move |session| {
            session.hold_images(move |file, step| {
                assert_ne!(
                    thread::current().id(),
                    main,
                    "{file} is read on the loop's thread"
                );
                let (watched, changed) = &*at;
                let mut watched = watched.lock().unwrap();
                watched.begun.push((file.to_owned(), step));
                changed.notify_all();
                let held = |w: &mut Watched| w.held.iter().any(|h| h.0 == file && h.1 == step);
                drop(changed.wait_while(watched, held).unwrap());
            });
        }
    }

    pub fn hold(&self, file: &str, step: ImageStep) {
        self.at.0.lock().unwrap().held.push((file.into(), step));
    }

    pub fn let_go(&self, file: &str, step: ImageStep) {
        let held = |held: &(String, ImageStep)| held.0 != file || held.1 != step;
        self.at.0.lock().unwrap().held.retain(held);
        self.at.1.notify_all();
    }

    pub fn let_all_go(&self) {
        self.at.0.lock().unwrap().held.clear();
        self.at.1.notify_all();
    }

    /// The files that a step of this kind began of, in order.
    pub fn of(&self, step: ImageStep) -> Vec<String> {
        let begun = self.at.0.lock().unwrap().begun.clone().into_iter();
        begun.filter(|b| b.1 == step).map(|b| b.0).collect()
    }

    /// Waits until a step of this kind has begun of `file`.
    #[track_caller]
    pub fn wait_for(&self, file: &str, step: ImageStep) {
        let watched = self.at.0.lock().unwrap();
        let is_not = |w: &mut Watched| !w.begun.iter().any(|b| b.0 == file && b.1 == step);
        let (watched, waited) = self
            .at
            .1
            .wait_timeout_while(watched, TIMEOUT, is_not)
            .unwrap();
        let begun = watched.begun.clone();
        drop(watched);
        assert!(!waited.timed_out(), "{file}: {step:?}, of {begun:?}");
    }
}

/// A viewer of `text` on a terminal with pictures and a mouse, `width` by
/// `height` cells, with these files beside the document. What is drawn may be
/// under way. Its copies are recorded.
pub fn viewer_of(
    text: &str,
    files: &[(&str, Vec<u8>)],
    (width, height): (u16, u16),
    door: &Door,
) -> Viewer {
    let setup = Setup {
        caps: of_pictures(caps(true)),
        ..beside(files, (width, height), door)
    };
    viewer_with(text, setup, &[pathlamp_tui::register, stand_in_clip_copy])
}

/// A setup with these files beside the document.
pub fn beside(files: &[(&str, Vec<u8>)], (width, height): (u16, u16), door: &Door) -> Setup {
    let owned = |(name, bytes): &(&str, Vec<u8>)| ((*name).to_owned(), bytes.clone());
    let files: Vec<_> = files.iter().map(owned).collect();
    let stand_in = door.stand_in();
    Setup {
        size: Size { width, height },
        prepare: Some(Box::new(move |dir, session| {
            for (name, bytes) in &files {
                write(&dir.join(name), bytes);
            }
            stand_in(session);
        })),
        ..Setup::default()
    }
}

/// [`viewer_of`], everything drawn.
pub fn showing(text: &str, files: &[(&str, Vec<u8>)], size: (u16, u16)) -> Viewer {
    let mut v = viewer_of(text, files, size, &Door::default());
    settle(&mut v.view);
    v
}

/// What the document shows where there are no pictures, on a screen as large.
pub fn as_text(text: &str, files: &[(&str, Vec<u8>)], size: (u16, u16)) -> Viewer {
    let setup = Setup {
        caps: caps(true),
        ..beside(files, size, &Door::default())
    };
    let mut v = viewer_with(text, setup, &[pathlamp_tui::register, stand_in_clip_copy]);
    settle(&mut v.view);
    v
}

pub fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// Turns the loop until `done` says so of it; for what waits at a door, of
/// which [`settle`] sees no end.
#[track_caller]
pub fn turn_until(view: &mut EventLoop, what: &str, mut done: impl FnMut(&mut EventLoop) -> bool) {
    let begun = Instant::now();
    while !done(view) {
        assert!(
            begun.elapsed() < TIMEOUT,
            "never: {what}: {:#?}",
            body(view)
        );
        thread::sleep(Duration::from_millis(1));
        run(view, "job.list");
    }
}

fn run(view: &mut EventLoop, method: &str) {
    ok(view, method, serde_json::json!({}));
}

/// Turns the loop as often as a drawing that is wrongly shown needs to come.
pub fn some_turns(view: &mut EventLoop) {
    for _ in 0..20 {
        thread::sleep(Duration::from_millis(1));
        run(view, "job.list");
    }
}

/// A part of the picture of an image on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub file: String,
    /// The column and the row of its first cell, from 0, the breadcrumbs being
    /// row 0.
    pub at: (u16, u16),
    /// The columns and rows of the picture that are left and above of the part,
    /// and those that it has.
    pub part: [u16; 4],
}

/// What a PNG is of, the cells it has and, of an image, its own pixels in it.
type Seen = (String, (u32, u32), Option<(u32, u32)>);

thread_local! {
    static READ: RefCell<HashMap<Vec<u8>, Seen>> = RefCell::default();
}

/// Reads the PNG of a picture on the screen. That of an image is whole cells:
/// the image from the top left corner on, and clear right of it and below.
fn seen(png: &[u8]) -> Seen {
    if let Some(seen) = READ.with(|read| read.borrow().get(png).cloned()) {
        return seen;
    }
    let read = png_pixels::read(png).unwrap();
    let size = [read.width, read.height].map(|pixels| u32::try_from(pixels).unwrap());
    assert_eq!(size[0] % CELL.0, 0, "whole cells: {size:?}");
    assert_eq!(size[1] % CELL.1, 0, "whole cells: {size:?}");
    let cells = (size[0] / CELL.0, size[1] / CELL.1);
    let first = read.at(0, 0);
    let near = |colour: &[u8; 3]| (0..3).all(|n| colour[n].abs_diff(first[n]) <= 4);
    let of = COLOURS.iter().find(|(_, colour)| near(colour));
    let seen = match of.filter(|_| first[3] == 255) {
        None => (FORMULA.to_owned(), cells, None),
        Some((file, _)) => {
            let own = read.extent(|pixel| pixel[3] != 0).unwrap();
            assert_eq!((own.left, own.top), (0, 0), "{file}");
            for y in 0..read.height {
                for x in 0..read.width {
                    let right = if x <= own.right && y <= own.bottom {
                        first
                    } else {
                        [0; 4]
                    };
                    let pixel = read.at(x, y);
                    let is = pixel[3] == right[3]
                        && (right[3] == 0 || (0..3).all(|n| pixel[n].abs_diff(right[n]) <= 4));
                    assert!(is, "{file}: {pixel:?} at ({x}, {y}), not {right:?}");
                }
            }
            let own = [own.width(), own.height()].map(|pixels| u32::try_from(pixels).unwrap());
            ((*file).to_owned(), cells, Some((own[0], own[1])))
        }
    };
    READ.with(|read| read.borrow_mut().insert(png.to_vec(), seen.clone()));
    seen
}

/// The parts of pictures on the screen, from the top and the left. Every cell
/// under them is a blank in no style, whatever is selected, wherever the cursor
/// is and whichever link has the focus; those of a formula, which may be within
/// a line, can be underlined.
#[track_caller]
pub fn images_on(view: &mut EventLoop) -> Vec<Shown> {
    let view = view.view_mut();
    let screen = render_screen(view, view.size().unwrap());
    let mut found: Vec<Shown> = Vec::new();
    for placement in screen.pictures() {
        let part = placement.part;
        let (file, cells, _) = seen(placement.picture.png());
        let told = (placement.picture.width(), placement.picture.height());
        assert_eq!(told, (cells.0 * CELL.0, cells.1 * CELL.1), "{file}");
        assert!(u32::from(part.x + part.cols) <= cells.0, "{file}: {part:?}");
        assert!(u32::from(part.y + part.rows) <= cells.1, "{file}: {part:?}");
        for y in placement.y..placement.y + part.rows {
            for x in placement.x..placement.x + part.cols {
                let mut cell = screen.buffer[(x, y)].clone();
                if file == FORMULA {
                    cell.modifier.remove(Modifier::UNDERLINED);
                }
                assert_eq!(cell, Cell::default(), "({x}, {y}) under {file}");
            }
        }
        found.push(Shown {
            file,
            at: (placement.x, placement.y),
            part: [part.x, part.y, part.cols, part.rows],
        });
    }
    found.sort_by_key(|picture| (picture.at.1, picture.at.0));
    found
}

/// The files of [`images_on`].
#[track_caller]
pub fn files_on(view: &mut EventLoop) -> Vec<String> {
    images_on(view)
        .into_iter()
        .map(|shown| shown.file)
        .collect()
}

/// The pixels of the images on the screen, by file: how large each is shown.
pub fn pixels_on(view: &mut EventLoop) -> Vec<(String, (u32, u32))> {
    let view = view.view_mut();
    let screen = render_screen(view, view.size().unwrap());
    let pictures = screen.pictures().iter();
    let seen = pictures.map(|placement| seen(placement.picture.png()));
    seen.filter_map(|(file, _, own)| Some((file, own?)))
        .collect()
}

/// All of the picture of `file`, `cols` by `rows` cells, at the cell `at`.
pub fn all_of(file: &str, at: (u16, u16), (cols, rows): (u16, u16)) -> Shown {
    Shown {
        file: file.to_owned(),
        at,
        part: [0, 0, cols, rows],
    }
}

/// The rows of the document on the screen, without the blanks at their ends.
pub fn rows(view: &mut EventLoop) -> Vec<String> {
    let rows = body(view).into_iter();
    rows.map(|row| row.trim_end().to_owned()).collect()
}

/// Those of them that are of the document, with no blank one at the end.
pub fn rows_with_text(view: &mut EventLoop) -> Vec<String> {
    let mut rows = rows(view);
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

pub fn set_images(view: &mut EventLoop, on: bool) {
    let value = serde_json::json!({"name": "view.images", "value": on});
    ok(view, "config.set", value);
}

/// Scrolls so that row `row` of the document is at the top, or the last that
/// can be there. A scroll takes the cursor to the edge first.
pub fn scroll_to(view: &mut EventLoop, row: u64) {
    loop {
        let before = ok(view, "view.cursor", json!({}));
        let away = i64::try_from(row).unwrap() - i64::try_from(top(view)).unwrap();
        ok(view, "view.scroll", json!({"unit": "line", "count": away}));
        if ok(view, "view.cursor", json!({})) == before {
            return;
        }
    }
}

/// The cursor's row and that at the top, asked between two turns:
/// a turn may lay the document out anew.
pub fn rows_now(view: &mut EventLoop) -> (u64, u64) {
    let session = view.session_mut();
    let mut ask = |method: &str| session.dispatch(method, json!({})).unwrap();
    let index = ask("view.cursor")["index"].as_u64().unwrap();
    (index, ask("view.info")["top"].as_u64().unwrap())
}
