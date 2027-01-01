//! What the tests of the memory that diagrams take share (release 5,
//! diagrams-take-little-memory): large diagrams, and a client as the viewer
//! is one.

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use pathlamp_core::jobs::{State, handle_job};
use pathlamp_core::{Document, Session};
use pathlamp_draw::{NotDrawn, Run, TextDrawing, mermaid_text};
use pathlamp_layout::{Drawing, Drawings, DrawnId, Glyphs, LayoutOptions, code_rooms};
use pathlamp_text::WidthOptions;
use serde_json::{Value, json};

/// A worker that does not end within this hangs.
const TIMEOUT: Duration = Duration::from_secs(120);

/// Far more turns than a document of these tests takes.
const TURNS: usize = 2_000;

/// The source of a sequence diagram of `participants` and `messages`, whose
/// last message is `n`: another `n` is another diagram.
pub fn sequence(participants: usize, messages: usize, n: usize) -> String {
    let mut source = "sequenceDiagram\n".to_owned();
    for i in 0..participants {
        source += &format!("participant a{i}\n");
    }
    let far = format!("a0->>a{}:x\n", participants - 1);
    source += &far.repeat(messages);
    source + &format!("a0->>a1:{n}\n")
}

/// The diagram of the finding: 11 kB, whose drawing is 290 cells wide and
/// 2,710 rows.
pub fn large(n: usize) -> String {
    sequence(50, 900, n)
}

/// An ordinary flowchart, another for each `n`.
pub fn small(n: usize) -> String {
    format!("flowchart TD\n    a[Alpha{n}] --> b[Beta]\n")
}

/// A document of these diagrams and nothing else: the blocks `b1` and on.
pub fn document(sources: &[String]) -> String {
    sources
        .iter()
        .map(|source| format!("```mermaid\n{source}```\n\n"))
        .collect()
}

/// The ids of the blocks from the `first` to the `last`, counted from 1.
pub fn ids(first: usize, last: usize) -> Vec<String> {
    (first..=last).map(|n| format!("b{n}")).collect()
}

/// The bytes of a drawing, counted low: what its runs and their texts take.
/// Whoever counts what is kept counts no less.
pub fn bytes(drawing: &TextDrawing) -> usize {
    let run = |run: &Run| size_of::<Run>() + run.text.len();
    let row = |row: &Vec<Run>| row.iter().map(run).sum::<usize>();
    drawing.rows.iter().map(row).sum()
}

/// The bytes of all drawings in `drawn`, one that several blocks show once.
pub fn all_bytes(drawn: &Drawings) -> usize {
    let mut seen: Vec<&Arc<TextDrawing>> = Vec::new();
    for drawing in drawn.values() {
        if let Drawing::Text(text) = drawing
            && !seen.iter().any(|other| Arc::ptr_eq(other, text))
        {
            seen.push(text);
        }
    }
    seen.into_iter().map(|text| bytes(text)).sum()
}

/// Whether `drawn` has the block `id`.
pub fn has(drawn: &Drawings, id: &str) -> bool {
    drawn.contains_key(&DrawnId::from(id))
}

/// The result of the job `doc.draw` starts, or is handed.
#[track_caller]
pub fn draw(session: &mut Session, params: Value) -> Value {
    let handle = session.dispatch("doc.draw", params).unwrap();
    let job = handle_job(&handle).expect("a job's handle").to_owned();
    session.wait_job(&job, None).unwrap()
}

/// A door that workers stand at until it is opened, also at the end of a
/// test that fails. It counts those that came.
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

/// A client of one document that asks for its drawings once a turn.
pub struct Client {
    pub session: Session,
    pub document: Document,
    /// The source of each diagram, in the order of the blocks.
    pub sources: Vec<String>,
    pub width: usize,
    /// The blocks on the screen.
    pub on_screen: Vec<String>,
    /// Whether the client says at each turn that the reader has moved.
    pub has_moved: bool,
    /// One for each worker that has left its answer.
    pub wakes: Receiver<()>,
    /// How many drawings were begun.
    begun: Arc<AtomicUsize>,
    _dir: tempfile::TempDir,
}

impl Client {
    pub fn of(sources: Vec<String>) -> Client {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-diagrams-")
            .tempdir()
            .unwrap();
        let path = dir.path().join("a.md");
        std::fs::write(&path, document(&sources)).unwrap();
        let mut session = Session::new();
        let (woken, wakes) = channel();
        session.set_job_waker(move || {
            let _ = woken.send(());
        });
        let begun = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&begun);
        session.hold_drawing(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        session.dispatch("doc.open", json!({"path": path})).unwrap();
        let document = session.current_plain().unwrap().clone();
        Client {
            session,
            document,
            sources,
            width: 80,
            on_screen: Vec::new(),
            has_moved: true,
            wakes,
            begun,
            _dir: dir,
        }
    }

    /// The drawings of this turn, and whether one came or was started.
    pub fn ask(&mut self) -> (Drawings, bool) {
        let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
        let (session, document) = (&mut self.session, &self.document);
        let on_screen = self.on_screen.iter().map(|id| id.as_str().into());
        let on_screen: Vec<DrawnId> = on_screen.collect();
        let has_moved = self.has_moved;
        session.drawings_at(
            document, self.width, measured, glyphs, &on_screen, has_moved,
        )
    }

    /// Those known already.
    pub fn known(&mut self) -> Drawings {
        let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
        let (session, document) = (&mut self.session, &self.document);
        session.known_drawings(document, self.width, measured, glyphs)
    }

    pub fn running(&self) -> usize {
        let jobs = self.session.jobs_as_known();
        jobs.iter()
            .filter(|(.., state)| *state == State::Running)
            .count()
    }

    pub fn jobs(&self) -> Vec<String> {
        let jobs = self.session.jobs_as_known().into_iter();
        jobs.map(|(id, ..)| id.to_string()).collect()
    }

    /// How many drawings have been begun since the document was opened.
    pub fn begun(&self) -> usize {
        self.begun.load(Ordering::SeqCst)
    }

    /// Waits for a job to end, and takes in what has.
    #[track_caller]
    pub fn wait(&mut self) {
        let woken = self.wakes.recv_timeout(TIMEOUT);
        assert!(woken.is_ok(), "no job ends, {} run", self.running());
        self.session.collect_jobs();
    }

    /// Turns until no job runs, none is started and none waits for the thread of
    /// a cancelled one, and returns the drawings. `each` sees those of every
    /// turn.
    #[track_caller]
    pub fn finish_seeing(&mut self, mut each: impl FnMut(&Drawings)) -> Drawings {
        for _ in 0..TURNS {
            let (drawn, news) = self.ask();
            each(&drawn);
            if self.running() > 0 {
                self.wait();
            } else if self.session.drawings_under_way(&self.document) {
                // A cancelled job is no running one, but its thread draws to
                // the end, and wakes the client then.
                let _ = self.wakes.recv_timeout(Duration::from_millis(10));
            } else if !news {
                return drawn;
            }
        }
        panic!("drawings are started without end");
    }

    #[track_caller]
    pub fn finish(&mut self) -> Drawings {
        self.finish_seeing(|_| {})
    }

    /// The document has these diagrams now, and is read again.
    pub fn reload(&mut self, sources: Vec<String>) {
        std::fs::write(&self.document.path, document(&sources)).unwrap();
        self.session.dispatch("doc.reload", json!({})).unwrap();
        self.document = self.session.current_plain().unwrap().clone();
        self.sources = sources;
    }

    /// What the block `id` shows when it is drawn, at this width.
    pub fn right(&self, id: &str) -> Result<TextDrawing, NotDrawn> {
        let at: usize = id[1..].parse().unwrap();
        let blocks = [id.to_owned()];
        let options = LayoutOptions::default();
        let rooms = code_rooms(
            &self.document,
            &blocks,
            self.width,
            &options,
            Glyphs::Unicode,
        );
        let source = &self.sources[at - 1];
        let glyphs = pathlamp_draw::Glyphs::Unicode;
        match mermaid_text(source, rooms[id], glyphs) {
            Err(NotDrawn::TooNarrow { needs }) => mermaid_text(source, needs, glyphs),
            answer => answer,
        }
    }

    /// Every drawing in `drawn` is that of its block's source now.
    #[track_caller]
    pub fn assert_right(&self, drawn: &Drawings) {
        for (id, drawing) in drawn.iter() {
            let Drawing::Text(text) = drawing else {
                panic!("a picture of a diagram");
            };
            let id = id.block.to_string();
            let right = self.right(&id).expect("a diagram that can be drawn");
            assert!(**text == right, "{id} shows another drawing");
        }
    }
}
