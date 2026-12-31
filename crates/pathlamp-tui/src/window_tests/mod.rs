//! The window (markdown/m5, viewport-layout): the view lays out only the
//! top-level blocks near what it shows, not the whole document.
//!
//! The view is driven as the TUI tests drive it, on the virtual client,
//! by commands and, where the story names keys, by keys. What it lays
//! out is measured on the layout function's seam: a
//! [`Probe`](crate::view::Probe) set on the area's view before the
//! document is opened is told of every run of blocks laid out, from the
//! first layout on, and [`DocView::window`](crate::view::DocView) says
//! which blocks the view's layout holds.
//!
//! * `first_frame`, `jumps`, `scrolling`: a 100 000-line `text`
//!   document ([`large`]): the first frame lays out a window of blocks,
//!   the jumps land on their line with a window around it, and
//!   scrolling from the top to the bottom and back lays out each block
//!   once while it stays in the window.
//! * `property`: any document of `line` blocks and any motions and
//!   jumps land where the view of today lands, kept whole in `oracle`;
//!   so do the column cursor, its motions by key and the selection
//!   (viewport-layout-cursor), with the window bounded in every state.
//! * `bottom` (goto-bottom-long-last-line): the last row of a document,
//!   whatever it shows, is where `view.goto target=bottom` goes, and what
//!   that lays out.
//! * `column`, `selection`, `mouse` (viewport-layout-cursor): the column
//!   cursor and its motions, a selection from the top of the large
//!   document to its bottom and its yank, and clicks and drags far down
//!   it, each on a window.
//! * `links`, `record` (viewport-layout-cursor): hints, the link focus,
//!   the TOC pane and the record view in a long markdown document, on a
//!   window.
//! * `long_blocks` (plain-cell-costs-little): blocks longer than what the
//!   window holds beside the screen are laid out once while the reader is
//!   near.
//! * `long_lines` (long-line-layout-cost): a selection by rows from a
//!   row at the edge of a piece of a long line, which the window does
//!   not hold.
//! * `long_paragraph` (long-paragraph-few-layouts): how often a paragraph
//!   with thousands of formulas is laid out while their pictures come, and
//!   which of them wait for that.
//! * `relayout` (relayout-keeps-place): the place kept over changes of
//!   the layout one after the other, in both views, and what marks that
//!   arrive measure and lay out.
//! * `reload` (reload-place-regressions, reload-place-markdown): what a
//!   reload measures and lays out of a long last line, and the row it
//!   puts the cursor on when the text around it changed.
//! * `reweave` (implicit-links-relayout-cost): when the implicit links
//!   of a markdown document come, wherever the reader is, the height
//!   pass the view keeps is what a fresh one measures, and the top and
//!   the cursor are where a fresh layout puts them.
//! * `tables` (large-tables-open): tables of many times the rows of a
//!   screen, in a view with a window and in one of the whole document.
//! * `wheel`: the wheel over a selection, against a twin whose wheel was
//!   never turned.
//!
//! **The bound** on the window is [`WINDOW_PER_ROW`] blocks per row of
//! the screen. The window covers at least two screens above the top line
//! and three below, and a block more than two screens away is dropped:
//! with a screen of document rows that is at most two screens above,
//! the screen and three below, six screens of lines, so six screens of
//! blocks at most (a block has at least one line), and as much again
//! for a slide made a screen or two at a time. Ten rows' worth per row
//! is that with room to spare, and still a few hundred blocks against
//! the 100 000 of the large document.

mod bottom;
mod column;
mod drawings;
mod first_frame;
mod jumps;
mod link_choice;
mod links;
mod long_blocks;
mod long_lines;
mod long_paragraph;
mod mouse;
mod mutants;
#[allow(dead_code, unused_imports, clippy::all)]
mod oracle;
mod property;
mod record;
mod relayout;
mod reload;
mod reweave;
mod scrolling;
mod selection;
mod tables;
mod wheel;
#[path = "../../../../test-support/whole_file.rs"]
mod whole_file;
mod wrap_cost;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::front_end::Viewing;
use crate::{Client, Event, EventLoop, Size};
pub(crate) use whole_file::read_whole;

/// The lines of the large document.
const LINES: usize = 100_000;

/// The client of the large document: 80 columns, 24 rows, 22 of them
/// the document's.
const SIZE: Size = Size {
    width: 80,
    height: 24,
};

/// The text of source line `line` (from 1) of the large document: it
/// names its line once, as `L<line>x`, which no other line holds, and
/// fits in the text column beside the gutter of 100 000 lines.
fn text_of(line: usize) -> String {
    format!("L{line}x line {line} of the large text fixture")
}

/// The large document's text, without a final line break: exactly
/// [`LINES`] lines.
fn large_source() -> String {
    (1..=LINES).map(text_of).collect::<Vec<_>>().join("\n")
}

/// The large document as a text file, in a directory of its own.
fn large() -> (TempDir, PathBuf) {
    temp_file("large.txt", &large_source())
}

/// The offset in bytes of the start of source line `line` (from 1) in
/// the large document's text; one past the last line, the text's end
/// and a line break.
fn line_start(line: usize) -> usize {
    static STARTS: OnceLock<Vec<usize>> = OnceLock::new();
    let starts = STARTS.get_or_init(|| {
        let mut starts = vec![0];
        for n in 1..=LINES {
            starts.push(starts[n - 1] + text_of(n).len() + 1);
        }
        starts
    });
    starts[line - 1]
}

/// The large document's text from offset `start` to `end`.
fn large_text(start: usize, end: usize) -> String {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(large_source)[start..end].to_owned()
}

/// The most blocks a window may hold per row of the screen; see the
/// module documentation.
const WINDOW_PER_ROW: usize = 10;

/// The most blocks a window may hold on a screen `height` rows high.
fn window_bound(height: u16) -> usize {
    WINDOW_PER_ROW * usize::from(height)
}

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A file named `name` holding `text`, in a directory of its own, which
/// goes with the returned handle.
fn temp_file(name: &str, text: &str) -> (TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-window-")
        .tempdir()
        .unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

/// The runs of blocks the area's view laid out, in the order it laid
/// them out.
#[derive(Clone, Default)]
struct Runs(Arc<Mutex<Vec<Range<usize>>>>);

impl Runs {
    /// The runs laid out since the last call.
    fn take(&self) -> Vec<Range<usize>> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

/// A virtual client of `size` showing the file at `path`, with line
/// numbers when `numbered`; its area's view tells the returned runs of
/// every block it lays out, from the first layout on. The first frame
/// is drawn.
fn viewing(path: &Path, size: Size, numbered: bool) -> (EventLoop, Runs) {
    viewing_with(path, size, numbered, caps())
}

/// [`caps`] of a terminal that reports the mouse.
fn mouse_caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps
}

/// [`viewing`] on a client of `caps`. The session's `clip.copy` is
/// [`clip_copy`], the stand-in that records what it is given.
fn viewing_with(path: &Path, size: Size, numbered: bool, caps: Caps) -> (EventLoop, Runs) {
    let mut session = Session::with_extensions(&[crate::register, clip_copy]);
    if numbered {
        session
            .dispatch("config.toggle", json!({"name": "view.line_numbers"}))
            .unwrap();
    }
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), size);
    let runs = Runs::default();
    let told = runs.clone();
    event_loop.view_mut().area_mut().probe = Some(Arc::new(move |run| {
        told.0.lock().unwrap().push(run);
    }));
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    read_whole(&mut event_loop);
    (event_loop, runs)
}

thread_local! {
    /// What [`clip_copy`] was given on this thread, in order.
    static COPIED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
struct Copied {
    bytes: usize,
    truncated: bool,
}

/// A stand-in for the `clip.copy` of the `pathlamp` crate, which this
/// crate's sessions do not have: it records the text it is given
/// ([`copied`]), whatever its size, and takes it all.
fn clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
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
            Ok::<_, pathlamp_core::command::Error>(Copied {
                bytes,
                truncated: false,
            })
        },
    )
}

/// The texts [`clip_copy`] was given on this thread since the last call.
fn copied() -> Vec<String> {
    COPIED.with(|copied| std::mem::take(&mut *copied.borrow_mut()))
}

/// Dispatches `method` through the loop, as a client's command, and
/// runs turns until it is answered.
fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap_or_else(|error| panic!("{method} {error}"))
}

/// Feeds `keys` as typed; the commands they dispatched.
fn feed(event_loop: &mut EventLoop, keys: &str) -> Vec<Value> {
    let result = ok(event_loop, "keys.feed", json!({ "keys": keys }));
    let dispatched = result["dispatched"].as_array().unwrap().clone();
    for command in &dispatched {
        assert!(command.get("error").is_none(), "{keys}: {dispatched:?}");
    }
    dispatched
}

/// The cursor's source line, as `view.info` tells it.
fn cursor_line(event_loop: &mut EventLoop) -> Option<u64> {
    ok(event_loop, "view.info", json!({}))["cursor"].as_u64()
}

/// Asserts that the area's window is within the bound of a screen
/// `height` rows high and, in a `text` document (whose blocks are its
/// source lines), holds the block of the cursor's source line.
fn assert_bounded(event_loop: &mut EventLoop, height: u16, what: &str) {
    let view = event_loop.view_mut().area();
    let window = view.window();
    assert!(
        window.len() <= window_bound(height),
        "{what}: the window {window:?} holds at most {} blocks",
        window_bound(height)
    );
    if let Some(line) = view.cursor_source_line().filter(|_| view.source) {
        assert!(
            window.contains(&(line - 1)),
            "{what}: the window {window:?} holds the cursor's line {line}"
        );
    }
}

/// The blocks laid out in the runs since the last [`Runs::take`].
fn laid_out(runs: &Runs) -> usize {
    runs.take().iter().map(ExactSizeIterator::len).sum()
}

/// The screen as text, one string per row.
fn rows(event_loop: &mut EventLoop) -> Vec<String> {
    ok(event_loop, "view.render", json!({}))["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_str().unwrap().to_owned())
        .collect()
}
