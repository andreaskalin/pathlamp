//! What the tests of the formulas' bitmaps in the core share: a client as the
//! viewer is one, which asks for its drawings once a turn, the turns being
//! those that the end of a job makes.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use pathlamp_core::jobs::State;
use pathlamp_core::{Bitmap, CellPixels, Document, Ink, PictureLook, Session};
use pathlamp_draw::{NotDrawn, formula_bitmap, formula_svg};
use pathlamp_layout::{
    BlockId, Drawing, Drawings, DrawnId, Glyphs, LayoutOptions, PictureSize, code_rooms,
};
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::WidthOptions;
use serde_json::json;

/// A worker that does not end within this hangs.
const TIMEOUT: Duration = Duration::from_secs(60);

/// Nor does one whose job was cancelled, which has little left to do.
const SHORT: Duration = Duration::from_secs(10);

pub const SMALL: PictureLook = look((9, 17), (220, 220, 220));
pub const LARGE: PictureLook = look((20, 40), (220, 220, 220));

pub const DIAGRAM: &str = "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n";

pub const fn look((width, height): (u16, u16), (red, green, blue): (u8, u8, u8)) -> PictureLook {
    PictureLook {
        cell: CellPixels { width, height },
        ink: Ink { red, green, blue },
    }
}

/// A door that workers stand at until it is opened. It is opened at the end
/// of a test that fails too, so no thread is left standing.
#[derive(Default)]
pub struct Gate(Arc<(Mutex<(bool, usize)>, Condvar)>);

impl Gate {
    /// Has every worker that is started from now on wait here.
    pub fn hold(session: &mut Session) -> Gate {
        let gate = Gate::default();
        let held = Arc::clone(&gate.0);
        session.hold_drawing(move || {
            let mut open = held.0.lock().unwrap();
            open.1 += 1;
            held.1.notify_all();
            while !open.0 {
                open = held.1.wait(open).unwrap();
            }
        });
        gate
    }

    pub fn open(&self) {
        self.0.0.lock().unwrap().0 = true;
        self.0.1.notify_all();
    }

    /// Waits until `count` workers have come.
    #[track_caller]
    pub fn wait_for(&self, count: usize) {
        let open = self.0.0.lock().unwrap();
        let few = |open: &mut (bool, usize)| open.1 < count;
        let waited = self.0.1.wait_timeout_while(open, TIMEOUT, few).unwrap();
        assert!(!waited.1.timed_out(), "{count} workers");
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        self.open();
    }
}

/// The formulas that are blocks among `blocks`, at any depth: id and TeX.
pub fn formulas(blocks: &[Block]) -> Vec<(BlockId, String)> {
    let mut found = Vec::new();
    for block in blocks {
        if let BlockKind::Math { tex, .. } = &block.kind {
            found.push((block.id.clone(), tex.clone()));
        }
        found.extend(formulas(&block.children));
    }
    found
}

type Made = Result<Bitmap, NotDrawn>;

pub struct Client {
    pub session: Session,
    pub document: Document,
    pub width: usize,
    /// The blocks on the screen.
    pub on_screen: Vec<BlockId>,
    look: Option<PictureLook>,
    wakes: Receiver<()>,
    /// What each formula is as a picture, by its TeX, look and room.
    right: HashMap<(String, PictureLook, usize), Made>,
    dir: tempfile::TempDir,
}

impl Client {
    /// A client that shows `text` in eighty columns and pictures of `look`.
    pub fn of(text: &str, look: Option<PictureLook>) -> Client {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-formula-pictures-")
            .tempdir()
            .unwrap();
        let mut session = Session::new();
        let (woken, wakes) = channel();
        session.set_job_waker(move || {
            let _ = woken.send(());
        });
        session.show_pictures(look);
        let document = opened(&mut session, &dir, "a.md", text);
        Client {
            session,
            document,
            width: 80,
            on_screen: Vec::new(),
            look,
            wakes,
            right: HashMap::new(),
            dir,
        }
    }

    /// Opens another document with `text` and turns to it.
    pub fn open(&mut self, name: &str, text: &str) {
        self.document = opened(&mut self.session, &self.dir, name, text);
    }

    pub fn show(&mut self, look: Option<PictureLook>) {
        self.look = look;
        self.session.show_pictures(look);
    }

    /// The document has become `text`, and is read again.
    pub fn reload(&mut self, text: &str) {
        std::fs::write(&self.document.path, text).unwrap();
        self.session.dispatch("doc.reload", json!({})).unwrap();
        self.document = self.session.current_plain().unwrap().clone();
    }

    /// The columns a picture may have, for each formula.
    fn rooms(&self) -> Vec<(BlockId, String, usize)> {
        let formulas = formulas(&self.document.blocks);
        let ids: Vec<_> = formulas.iter().map(|(id, _)| id.clone()).collect();
        let options = LayoutOptions::default();
        let glyphs = Glyphs::Unicode;
        let rooms = code_rooms(&self.document, &ids, self.width, &options, glyphs);
        let all = formulas.into_iter();
        all.map(|(id, tex)| (id.clone(), tex, rooms[&id])).collect()
    }

    /// What the formula `id` is as a picture now.
    fn right(&mut self, id: &str) -> Made {
        let rooms = self.rooms();
        let (_, tex, room) = rooms.into_iter().find(|(of, ..)| of == id).unwrap();
        let look = self.look.expect("the client shows pictures");
        let key = (tex, look, room);
        let made = self.right.entry(key).or_insert_with_key(|(tex, ..)| {
            formula_svg(tex, true).and_then(|set| formula_bitmap(&set, look, room))
        });
        made.clone()
    }

    /// The drawings of this turn, and whether one came or was started. Each
    /// picture among them has its bitmap; whether it is the right one is
    /// [`assert_right`](Client::assert_right)'s to say.
    #[track_caller]
    pub fn ask(&mut self) -> (Drawings, bool) {
        let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
        let (session, document) = (&mut self.session, &self.document);
        let given = session.drawings(document, self.width, measured, glyphs, &self.on_screen);
        self.assert_shown(&given.0);
        given
    }

    /// Those known already.
    #[track_caller]
    pub fn known(&mut self) -> Drawings {
        let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
        let (session, document) = (&mut self.session, &self.document);
        let given = session.known_drawings(document, self.width, measured, glyphs);
        self.assert_shown(&given);
        given
    }

    /// Every picture has a bitmap of its size, made for the cells there are,
    /// that is no wider than its room; and nothing else has one.
    #[track_caller]
    fn assert_shown(&self, drawn: &Drawings) {
        let rooms = self.rooms();
        let pictures = drawn
            .iter()
            .filter(|(_, d)| matches!(d, Drawing::Picture(_)));
        let count = pictures.count();
        assert!(self.look.is_some() || count == 0, "{count} pictures");
        for (id, tex, room) in rooms {
            let id = DrawnId::from(id);
            let bitmap = self.session.bitmap(&self.document, &id);
            let size = bitmap.as_ref().map(|bitmap| PictureSize {
                cols: bitmap.cols,
                rows: bitmap.rows,
            });
            assert_eq!(drawn.get(&id).cloned(), size.map(Drawing::Picture), "{tex}");
            let (Some(bitmap), Some(look)) = (bitmap, self.look) else {
                continue;
            };
            assert!(usize::from(bitmap.cols) <= room, "in {room} columns: {tex}");
            let number = |at: usize| {
                let bytes = bitmap.png[at..at + 4].try_into().unwrap();
                u32::from_be_bytes(bytes)
            };
            let side = |cells: u16, pixels: u16| u32::from(cells) * u32::from(pixels);
            let cells = (
                side(bitmap.cols, look.cell.width),
                side(bitmap.rows, look.cell.height),
            );
            assert_eq!((number(16), number(20)), cells, "of other cells: {tex}");
        }
    }

    /// Every formula has the picture that it is, or none where it cannot be
    /// drawn, to the byte.
    #[track_caller]
    pub fn assert_right(&mut self) {
        let drawn = self.known();
        for (id, tex) in formulas(&self.document.blocks) {
            let found = self.bitmap(&id);
            let right = self.right(&id).ok();
            assert!(found.as_deref() == right.as_ref(), "{id} is wrong: {tex}");
            assert_eq!(drawn.contains_key(&id.into()), right.is_some(), "{tex}");
        }
    }

    pub fn bitmap(&self, id: &str) -> Option<Arc<Bitmap>> {
        self.session.bitmap(&self.document, &id.into())
    }

    /// The ids of the formulas that are drawn now.
    pub fn drawn(&mut self) -> Vec<BlockId> {
        let known = self.known();
        let all = formulas(&self.document.blocks).into_iter();
        all.map(|(id, _)| id)
            .filter(|id| known.contains_key(&id.as_str().into()))
            .collect()
    }

    /// Waits for a job to end, and collects what has.
    #[track_caller]
    pub fn wait(&mut self) {
        let running = self.running();
        let timeout = if running > 0 { TIMEOUT } else { SHORT };
        let woken = self.wakes.recv_timeout(timeout);
        assert!(woken.is_ok(), "no job ends, {running} run");
        self.session.collect_jobs();
    }

    /// Turns until `done` says so of the drawings.
    #[track_caller]
    pub fn turn_until(&mut self, done: impl Fn(&Drawings) -> bool) {
        loop {
            let (drawn, _) = self.ask();
            if done(&drawn) {
                return;
            }
            self.wait();
        }
    }

    /// Turns until no job runs and none is started: all is drawn that can be.
    /// Not for a client with a job that is cancelled and held.
    #[track_caller]
    pub fn finish(&mut self) {
        loop {
            let (_, news) = self.ask();
            let running = self.running();
            if running == 0 && !news {
                return;
            }
            if running > 0 {
                self.wait();
            }
        }
    }

    pub fn running(&self) -> usize {
        let jobs = self.session.jobs_as_known();
        let running = jobs.iter().filter(|(.., state)| *state == State::Running);
        running.count()
    }

    /// The states of the jobs there have been.
    pub fn states(&self) -> Vec<State> {
        let jobs = self.session.jobs_as_known().into_iter();
        jobs.map(|(.., state)| state).collect()
    }

    /// Whether each of `ids` is known to be one that cannot be drawn.
    pub fn cannot(&self, ids: &[&str]) -> Vec<bool> {
        let cannot = |id: &&str| self.session.cannot_be_drawn(&self.document, *id);
        ids.iter().map(cannot).collect()
    }
}

fn opened(session: &mut Session, dir: &tempfile::TempDir, name: &str, text: &str) -> Document {
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    session.current_plain().unwrap().clone()
}

/// A document of `count` different formulas, `b1` and on.
pub fn many(count: usize) -> String {
    let one = |n: usize| format!("$$\n\\frac{{a_{{{n}}} + b}}{{c}} = \\sqrt{{x^{{{n}}}}}\n$$\n\n");
    (1..=count).map(one).collect()
}

/// The most threads that draw at once, of diagrams and formulas together.
pub const THREADS: usize = 4;

/// A formula in every place a block may be, and a diagram.
pub fn everywhere() -> String {
    format!(
        "$$\n\\frac{{a}}{{b}}\n$$\n\n{DIAGRAM}\n```math\n\\sqrt{{x}}\n```\n\n\
         > $$y^2$$\n\n- item\n\n  $$\n  z + 1\n  $$\n\n- > ```math\n  > \\sum_i i\n  > ```\n"
    )
}

pub fn ids(numbers: impl IntoIterator<Item = usize>) -> Vec<BlockId> {
    numbers.into_iter().map(|n| format!("b{n}")).collect()
}
