//! Whatever is drawn over the rooms of a document, the pictures cover
//! exactly the cells of the rooms that nothing was drawn over, each with
//! the part that belongs there.
//!
//! What was drawn over says a second viewer without pictures, of the same
//! document and given the same commands: a cell of the document area that
//! does not show the text there ([`FILL`]) was drawn over. The rest is
//! arithmetic on the rooms.

use std::collections::BTreeMap;
use std::path::Path;

use pathlamp_term::pictures::Placement;
use pathlamp_tui::{EventLoop, Room, Screen, Size, Viewing};
use proptest::prelude::*;
use ratatui::buffer::Cell;
use serde_json::{Value, json};

use crate::common::{Reader, expected, send_all};
use crate::terminal::{Shown, fingerprint};
use crate::viewer::{FILL, dispatch, project, rendered, room, settle, viewer};

/// Of a room: where it begins, and its columns and rows.
type Place = ((i32, i32), (u16, u16));

#[derive(Debug, Clone)]
enum Step {
    Command(&'static str, Value),
    Message(String),
    Resize(u16, u16),
    /// The rooms, as after a scroll.
    Rooms(Vec<Place>),
}

/// A cell of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    picture: u64,
    x: u32,
    y: u32,
}

type Pieces = BTreeMap<(u32, u32), Piece>;

fn is_text(cell: &Cell) -> bool {
    cell.symbol() == FILL.to_string()
}

/// The cells of the document's text on `twin`, the screen without pictures.
fn text(twin: &Screen) -> Vec<(u16, u16)> {
    let area = twin.buffer.area;
    (0..area.height)
        .flat_map(|y| (0..area.width).map(move |x| (x, y)))
        .filter(|at| is_text(&twin.buffer[*at]))
        .collect()
}

/// The column the text begins at, which is the same in each row; `None`
/// when no text is seen.
fn left(text: &[(u16, u16)]) -> Option<i32> {
    text.iter().map(|(x, _)| i32::from(*x)).min()
}

/// Whether the cell (`x`, `y`) of the screen is one of `room`, for a text
/// that begins at column `left`.
fn has(room: &Room, left: i32, (x, y): (u16, u16)) -> bool {
    // The breadcrumbs have the first row.
    let (within, down) = (i32::from(x) - left - room.x, i32::from(y) - 1 - room.y);
    (0..room.cols.into()).contains(&within) && (0..room.rows.into()).contains(&down)
}

/// The cell of a picture that belongs in each cell of the screen, when
/// `twin` is the screen without pictures.
fn belonging(rooms: &[Room], twin: &Screen) -> Pieces {
    let text = text(twin);
    let mut pieces = Pieces::new();
    let Some(left) = left(&text) else {
        return pieces;
    };
    for (x, y) in text {
        for room in rooms.iter().filter(|room| has(room, left, (x, y))) {
            let piece = Piece {
                picture: fingerprint(room.picture.png()),
                x: (i32::from(x) - left - room.x) as u32,
                y: (i32::from(y) - 1 - room.y) as u32,
            };
            let other = pieces.insert((x.into(), y.into()), piece);
            assert!(other.is_none(), "two rooms at ({x}, {y})");
        }
    }
    pieces
}

/// The cell of a picture that each cell shows, one at most.
fn pieces(shown: &[Shown]) -> Result<Pieces, TestCaseError> {
    let mut pieces = Pieces::new();
    for one in shown {
        let [left, top, cols, rows] = one.part;
        prop_assert!(cols > 0 && rows > 0, "an empty part: {one:?}");
        for (x, y) in (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y))) {
            let piece = Piece {
                picture: one.picture,
                x: left + x,
                y: top + y,
            };
            let other = pieces.insert((one.x + x, one.y + y), piece);
            prop_assert!(other.is_none(), "one over another: {shown:?}");
        }
    }
    Ok(pieces)
}

/// The viewer under test, with its terminal, and the one without pictures.
struct Pair {
    view: EventLoop,
    reader: Reader,
    twin: EventLoop,
    rooms: Vec<Room>,
}

impl Pair {
    fn new(dir: &Path, size: Size) -> Pair {
        Pair {
            view: viewer(dir, size),
            reader: Reader::new(),
            twin: viewer(dir, size),
            rooms: Vec::new(),
        }
    }

    fn play(&mut self, step: &Step) -> Result<(), TestCaseError> {
        match step {
            Step::Command(method, params) => {
                let of = |view: &mut EventLoop| dispatch(view, method, params.clone()).is_ok();
                prop_assert_eq!(of(&mut self.view), of(&mut self.twin));
            }
            Step::Message(text) => {
                for view in [&mut self.view, &mut self.twin] {
                    view.view_mut().set_message(Some(text.clone()));
                }
            }
            Step::Resize(width, height) => {
                let size = json!({"width": width, "height": height});
                for view in [&mut self.view, &mut self.twin] {
                    dispatch(view, "view.resize", size.clone()).unwrap();
                }
            }
            Step::Rooms(rooms) => {
                // The document shown may be another one, the help.
                let screen = rendered(&mut self.twin);
                if screen.buffer.content.iter().any(is_text) {
                    self.rooms = apart(rooms);
                    self.view.view_mut().set_rooms(self.rooms.clone());
                }
            }
        }
        settle(&mut self.view);
        settle(&mut self.twin);
        Ok(())
    }

    fn check(&mut self) -> Result<(), TestCaseError> {
        let (screen, twin) = (rendered(&mut self.view), rendered(&mut self.twin));
        let belonging = belonging(&self.rooms, &twin);
        let placements: &[Placement] = screen.pictures();
        prop_assert_eq!(&pieces(&expected(placements))?, &belonging);
        // The cells seen are blank, and the others what they are without; but
        // what is drawn over a room may show other attributes, as a label
        // that is underlined as the link under it.
        let area = screen.buffer.area;
        // With no text in sight a room may be anywhere, or nowhere.
        let left = left(&text(&twin));
        for (x, y) in (0..area.height).flat_map(|y| (0..area.width).map(move |x| (x, y))) {
            let cell = &screen.buffer[(x, y)];
            if belonging.contains_key(&(x.into(), y.into())) {
                prop_assert_eq!(cell.symbol(), " ", "({}, {})", x, y);
            } else {
                let other = &twin.buffer[(x, y)];
                prop_assert_eq!(cell.symbol(), other.symbol(), "({}, {})", x, y);
                if !self
                    .rooms
                    .iter()
                    .any(|room| left.is_none_or(|left| has(room, left, (x, y))))
                {
                    prop_assert_eq!(cell, other, "({}, {})", x, y);
                }
            }
        }
        // And so it is on the terminal.
        send_all(self.view.front_end_mut());
        self.reader.read(self.view.front_end());
        prop_assert_eq!(&pieces(&self.reader.terminal.shown())?, &belonging);
        Ok(())
    }
}

/// `rooms`, without those that overlap one before them.
fn apart(rooms: &[Place]) -> Vec<Room> {
    let mut apart: Vec<Room> = Vec::new();
    for (at, size) in rooms {
        let new = room(*at, *size);
        let is_beside = |other: &Room| {
            new.x + i32::from(new.cols) <= other.x
                || other.x + i32::from(other.cols) <= new.x
                || new.y + i32::from(new.rows) <= other.y
                || other.y + i32::from(other.rows) <= new.y
        };
        if apart.iter().all(is_beside) {
            apart.push(new);
        }
    }
    apart
}

fn any_rooms() -> impl Strategy<Value = Step> {
    let at = (-12..70i32, -8..22i32);
    let near = (-4..6i32, -3..4i32);
    let size = (1..40u16, 1..12u16);
    prop::collection::vec((prop_oneof![at, near], size), 1..4).prop_map(Step::Rooms)
}

fn any_size() -> impl Strategy<Value = (u16, u16)> {
    let width = prop_oneof![3 => 20..=80u16, 1 => 1..20u16];
    let height = prop_oneof![3 => 8..=24u16, 1 => 1..8u16];
    (width, height)
}

fn any_step() -> impl Strategy<Value = Step> {
    let command = |method, params| Just(Step::Command(method, params));
    let kinds = vec!["command", "files", "headings", "search", "lines", "project"];
    let open = prop::sample::select(kinds)
        .prop_map(|kind| Step::Command("prompt.open", json!({"kind": kind})));
    let insert = prop::sample::select(vec!["v", "vi", ".", "view.s", "zz"])
        .prop_map(|text| Step::Command("prompt.edit", json!({"action": "insert", "text": text})));
    let edit = |action| command("prompt.edit", json!({"action": action}));
    let pane = prop::sample::select(vec!["dir", "toc", "history"])
        .prop_map(|name| Step::Command("pane.toggle", json!({"name": name})));
    let line_numbers = any::<bool>().prop_map(|on| {
        let params = json!({"name": "view.line_numbers", "value": on});
        Step::Command("config.set", params)
    });
    let messages = vec![
        "short",
        "漢字 wide",
        "a message longer than some of the screens are",
    ];
    let message = prop::sample::select(messages).prop_map(|text| Step::Message(text.to_owned()));
    prop_oneof![
        4 => open,
        4 => insert,
        2 => edit("complete"),
        1 => command("prompt.edit", json!({"action": "select", "direction": "next"})),
        2 => command("prompt.abort", json!({})),
        2 => command("hints.show", json!({})),
        1 => command("hints.cancel", json!({})),
        1 => command("help.open", json!({})),
        2 => command("nav.back", json!({})),
        2 => pane,
        1 => line_numbers,
        2 => message,
        2 => any_size().prop_map(|(width, height)| Step::Resize(width, height)),
        4 => any_rooms(),
    ]
}

/// 32 cases, some twenty seconds in a debug build, unless `PROPTEST_CASES`
/// says otherwise.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        max_shrink_iters: 300,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 32;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn the_pictures_cover_the_cells_of_their_rooms_that_nothing_is_drawn_over(
        (width, height) in any_size(),
        rooms in any_rooms(),
        steps in prop::collection::vec(any_step(), 1..10),
    ) {
        let dir = project();
        let mut pair = Pair::new(dir.path(), Size { width, height });
        pair.play(&rooms)?;
        pair.check()?;
        for step in &steps {
            pair.play(step)?;
            pair.check()?;
        }
    }
}

/// Every overlay there is a command for, over one room that has the whole
/// document area: each cuts something out of the picture, and leaves some.
#[test]
fn each_overlay_is_cut_out_of_the_picture() {
    let open = |kind| ("prompt.open", json!({"kind": kind}));
    let insert = |text| ("prompt.edit", json!({"action": "insert", "text": text}));
    let complete = ("prompt.edit", json!({"action": "complete"}));
    // The prompt itself has the row of the status line.
    let overlays: [(&str, Vec<(&str, Value)>); 6] = [
        (
            "candidates",
            vec![open("command"), insert("view.s"), complete],
        ),
        ("the finder of files", vec![open("files"), insert(".")]),
        (
            "the finder of headings",
            vec![open("headings"), insert("QU")],
        ),
        ("a message above a prompt", vec![open("command")]),
        ("hints", vec![("hints.show", json!({}))]),
        ("a pane", vec![("pane.open", json!({"name": "dir"}))]),
    ];
    let size = Size {
        width: 60,
        height: 20,
    };
    let dir = project();
    for (name, commands) in overlays {
        let mut pair = Pair::new(dir.path(), size);
        pair.play(&Step::Rooms(vec![((0, 0), (60, 18))])).unwrap();
        pair.check().unwrap();
        assert_eq!(rendered(&mut pair.view).pictures().len(), 1);
        for (method, params) in commands {
            pair.play(&Step::Command(method, params)).unwrap();
        }
        if name.starts_with("a message") {
            pair.play(&Step::Message("a message".to_owned())).unwrap();
        }
        pair.check()
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let cells: u32 = rendered(&mut pair.view)
            .pictures()
            .iter()
            .map(|placement| u32::from(placement.part.cols) * u32::from(placement.part.rows))
            .sum();
        assert!((1..60 * 18).contains(&cells), "{name}: {cells} cells left");
    }
}
