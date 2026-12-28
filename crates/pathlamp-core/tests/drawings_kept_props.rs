//! Whatever happens between two times that a client asks, the drawings kept of
//! a document are those that would be made now (markdown 6,
//! many-formulas-stop-nothing): one that is forgotten shows a formula at its
//! old size, or as its source.
//!
//! The session makes the others itself for the comparison
//! (`Session::drawings_anew`), from the document and the answers of the jobs.
//! That it does so rightly says another session in the end, which has seen
//! none of the steps.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use std::ops::Range;
use std::time::{Duration, Instant};

use formula_pictures_common::{Client, Gate, look};
use pathlamp_core::PictureLook;
use pathlamp_core::jobs::State;
use pathlamp_layout::{BlockId, Drawing, Drawings, DrawnId, Glyphs, PictureSize};
use pathlamp_text::{AmbiguousWidth, WidthOptions};
use proptest::prelude::*;
use serde_json::json;

/// The thread of a job that was cancelled has one small drawing left to end.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Far more turns than the few drawings of a document take.
const TURNS: usize = 200;

/// One that is made smaller for a narrow room, and one that cannot be drawn.
const TEX: [&str; 5] = [
    "x",
    "\\frac{a}{b}",
    "y^2",
    "abcdefgh+ijklmnop=qrstuvwx",
    "\\nosuch",
];

/// The second is too wide for a narrow frame.
const DIAGRAMS: [&str; 3] = [
    "flowchart TD\n    a[Alpha] --> b[Beta]",
    "flowchart LR\n    a[Alpha] --> b[Beta] --> c[Gamma]",
    "nothing\n    that is one",
];

const WIDTHS: [usize; 4] = [80, 40, 14, 9];

const GLYPHS: [Glyphs; 3] = [Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii];

/// Two inks in the same cell, and two other cells.
const LOOKS: [Option<PictureLook>; 5] = [
    Some(look((9, 17), (220, 220, 220))),
    Some(look((9, 17), (1, 2, 3))),
    Some(look((20, 40), (220, 220, 220))),
    Some(look((9, 40), (220, 220, 220))),
    None,
];

/// In bytes: none, some two or three, and all.
const LIMITS: [usize; 3] = [0, 2_000, 1_000_000];

const NAMES: [&str; 2] = ["a.md", "b.md"];

/// A place of a drawing in the text, and which one it is.
#[derive(Debug, Clone, Copy)]
struct Part {
    form: usize,
    which: usize,
}

const FORMS: usize = 7;

fn text_of(parts: &[Part]) -> String {
    let part = |part: &Part| -> String {
        let tex = TEX[part.which % TEX.len()];
        let diagram = DIAGRAMS[part.which % DIAGRAMS.len()];
        match part.form {
            0 => format!("$$\n{tex}\n$$\n\n"),
            1 => format!("> $$\n> {tex}\n> $$\n\n"),
            2 => format!("so\n$$\n{tex}\n$$\nis\n\n"),
            3 => format!("so ${tex}$ and ${tex}$ is\n\n"),
            4 => format!("| a | ${tex}$ |\n|---|---|\n| b | c |\n\n"),
            5 => format!("```mermaid\n{diagram}\n```\n\n"),
            6 => format!(
                "- ```mermaid\n  {}\n  ```\n\n",
                diagram.replace('\n', "\n  ")
            ),
            _ => unreachable!("one of the forms"),
        }
    };
    parts.iter().map(part).collect()
}

#[derive(Debug, Clone)]
enum Step {
    /// The client asks as at each turn: it takes what has come, and starts
    /// what is missing.
    Turn,
    /// Turns until nothing is under way.
    Finish,
    /// The workers wait from now on, or go on.
    Hold(bool),
    /// The jobs that are missing are started and fail, or are cancelled; and
    /// the client has seen it.
    Fail,
    Cancel,
    /// The current document has become another text, or is only read again.
    Reload(Vec<Part>),
    Again,
    /// The client shows the other document.
    Other,
    /// The current one is closed, and has another text when it is opened.
    Close(Vec<Part>),
    Width(usize),
    Glyphs(usize),
    Ambiguous(bool),
    Look(usize),
    /// `view.draw`.
    Draw(bool),
    Limit(usize),
    /// These of the blocks that have something to draw are on the screen.
    Screen(Range<usize>),
    /// Somebody else asks for one of the diagrams, by `doc.draw`, or for all
    /// the drawings that are text.
    Command(usize, usize),
    Text,
    /// A test's pictures: with so many rows, or none when that is 0.
    Given(u16),
    GivenInLines(u16),
}

fn any_parts() -> impl Strategy<Value = Vec<Part>> {
    let part = (0..FORMS, 0..TEX.len()).prop_map(|(form, which)| Part { form, which });
    prop::collection::vec(part, 0..6)
}

fn any_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        8 => Just(Step::Turn),
        6 => Just(Step::Finish),
        3 => any::<bool>().prop_map(Step::Hold),
        2 => Just(Step::Fail),
        2 => Just(Step::Cancel),
        4 => any_parts().prop_map(Step::Reload),
        2 => Just(Step::Again),
        4 => Just(Step::Other),
        2 => any_parts().prop_map(Step::Close),
        5 => (0..WIDTHS.len()).prop_map(Step::Width),
        2 => (0..GLYPHS.len()).prop_map(Step::Glyphs),
        2 => any::<bool>().prop_map(Step::Ambiguous),
        5 => (0..LOOKS.len()).prop_map(Step::Look),
        2 => any::<bool>().prop_map(Step::Draw),
        2 => (0..LIMITS.len()).prop_map(Step::Limit),
        3 => (0..6usize, 0..4usize).prop_map(|(from, count)| Step::Screen(from..from + count)),
        2 => (0..6usize, 0..WIDTHS.len()).prop_map(|(of, width)| Step::Command(of, width)),
        2 => Just(Step::Text),
        2 => (0..3u16).prop_map(Step::Given),
        2 => (0..2u16).prop_map(Step::GivenInLines),
    ]
}

/// The size of the picture that a test gives the formula `tex`.
fn given(tex: &str, rows: u16) -> Option<PictureSize> {
    let cols = u16::try_from(tex.len()).unwrap();
    (rows > 0 && tex != TEX[1]).then_some(PictureSize { cols, rows })
}

struct Walk {
    client: Client,
    gate: Option<Gate>,
    /// The text of each document that is open.
    texts: [String; 2],
    shown: usize,
    glyphs: Glyphs,
    measured: WidthOptions,
    look: Option<PictureLook>,
    draw: bool,
    given: [Option<u16>; 2],
    /// Whether a job of the document has failed or was cancelled, after which
    /// what it had stays its source.
    given_up: bool,
}

impl Walk {
    fn new(text: String, other: String) -> Walk {
        let mut client = Client::of(&text, LOOKS[0]);
        let first = client.document.clone();
        client.open(NAMES[1], &other);
        client.document = first;
        let mut walk = Walk {
            client,
            gate: None,
            texts: [text, other],
            shown: 0,
            glyphs: Glyphs::Unicode,
            measured: WidthOptions::default(),
            look: LOOKS[0],
            draw: true,
            given: [None; 2],
            given_up: false,
        };
        walk.open();
        walk
    }

    /// Opens the document shown, or turns to it, with the text it has.
    fn open(&mut self) {
        self.client.open(NAMES[self.shown], &self.texts[self.shown]);
    }

    fn known(&mut self) -> Drawings {
        let (session, document) = (&mut self.client.session, &self.client.document);
        session.known_drawings(document, self.client.width, self.measured, self.glyphs)
    }

    /// A turn of the client. Whether one had come or was started.
    fn turn(&mut self) -> bool {
        let (session, document) = (&mut self.client.session, &self.client.document);
        let (width, on_screen) = (self.client.width, &self.client.on_screen);
        let (_, news) = session.drawings(document, width, self.measured, self.glyphs, on_screen);
        news
    }

    /// Lets the workers go on and waits for all jobs to end.
    fn wait_for_all(&mut self) {
        self.gate = None;
        while self.client.running() > 0 {
            self.client.wait();
        }
    }

    #[track_caller]
    fn finish(&mut self) {
        for _ in 0..TURNS {
            self.wait_for_all();
            if !self.turn() {
                return;
            }
        }
        panic!("after {TURNS} turns there is always more to draw");
    }

    fn set(&mut self, name: &str, value: bool) {
        let set = json!({"name": name, "value": value});
        self.client.session.dispatch("config.set", set).unwrap();
    }

    fn play(&mut self, step: &Step) {
        match step {
            Step::Turn => {
                self.turn();
            }
            Step::Finish => self.finish(),
            Step::Hold(true) => self.gate = Some(Gate::hold(&mut self.client.session)),
            Step::Hold(false) => self.gate = None,
            Step::Fail => {
                self.finish_held();
                // As a panic, but it writes no message.
                let fail = || std::panic::resume_unwind(Box::new("a test's"));
                self.client.session.hold_drawing(fail);
                self.turn();
                self.wait_for_all();
                self.client.session.hold_drawing(|| {});
                self.turn();
                self.given_up = true;
            }
            Step::Cancel => {
                let gate = Gate::hold(&mut self.client.session);
                self.turn();
                for (job, _, state) in self.client.session.jobs_as_known() {
                    if state == State::Running {
                        let job = json!({"job": job});
                        self.client.session.dispatch("job.cancel", job).unwrap();
                    }
                }
                gate.open();
                self.turn();
                self.given_up = true;
            }
            Step::Reload(parts) => {
                self.texts[self.shown] = text_of(parts);
                self.client.reload(&self.texts[self.shown]);
            }
            Step::Again => self.client.reload(&self.texts[self.shown]),
            Step::Other => {
                self.shown = 1 - self.shown;
                self.open();
            }
            Step::Close(parts) => {
                self.client
                    .session
                    .dispatch("doc.close", json!({}))
                    .unwrap();
                self.texts[self.shown] = text_of(parts);
                self.open();
            }
            Step::Width(width) => self.client.width = WIDTHS[*width],
            Step::Glyphs(glyphs) => self.glyphs = GLYPHS[*glyphs],
            Step::Ambiguous(wide) => {
                self.measured.ambiguous = match wide {
                    true => AmbiguousWidth::Wide,
                    false => AmbiguousWidth::Narrow,
                };
            }
            Step::Look(look) => {
                self.look = LOOKS[*look];
                self.client.show(self.look);
            }
            Step::Draw(on) => {
                self.draw = *on;
                self.set("view.draw", *on);
            }
            Step::Limit(limit) => self.client.session.limit_pictures(LIMITS[*limit]),
            Step::Screen(blocks) => {
                let all = self.blocks().into_iter();
                self.client.on_screen = all.skip(blocks.start).take(blocks.len()).collect();
            }
            Step::Command(of, width) => {
                let Some(block) = self.blocks().into_iter().nth(*of) else {
                    return;
                };
                let params = json!({"block": block, "width": WIDTHS[*width]});
                // Refused for a paragraph.
                let _ = self.client.session.dispatch("doc.draw", params);
            }
            Step::Text => {
                self.gate = None;
                let (session, document) = (&mut self.client.session, &self.client.document);
                session.all_drawings(document, self.client.width, self.measured, self.glyphs);
                self.assert_kept("asked for text");
            }
            Step::Given(rows) => {
                let rows = *rows;
                self.given[0] = Some(rows);
                self.client
                    .session
                    .set_pictures(move |tex| given(tex, rows));
            }
            Step::GivenInLines(rows) => {
                let rows = *rows;
                self.given[1] = Some(rows);
                let of = move |tex: &str| given(tex, rows);
                self.client.session.set_pictures_in_lines(of);
            }
        }
    }

    /// The blocks of the document that are, or have, something to draw.
    fn blocks(&self) -> Vec<BlockId> {
        let document = &self.client.document;
        let all = 0..document.text.text().len();
        let there = pathlamp_core::drawables(document, all).into_iter();
        let mut blocks: Vec<BlockId> = there.map(|(id, _)| id.block).collect();
        blocks.dedup();
        blocks
    }

    /// Has the workers that wait end, and what they made taken.
    fn finish_held(&mut self) {
        self.wait_for_all();
        self.turn();
        self.wait_for_all();
    }

    /// The drawings that the client is given are those that are made now for
    /// what it asked.
    #[track_caller]
    fn assert_kept(&mut self, what: &str) {
        let known = self.known();
        let made = self.client.session.drawings_made();
        let anew = self.client.session.drawings_anew(&self.client.document);
        assert_eq!(known, anew, "kept, and made anew, {what}");
        assert_eq!(self.client.session.drawings_made(), made, "{what}");
        assert_eq!(self.known(), known, "it changed something, {what}");
    }

    /// What another session draws of the document as it is shown now.
    fn right(&self) -> Drawings {
        let mut fresh = Walk::new(self.texts[self.shown].clone(), String::new());
        fresh.client.width = self.client.width;
        (fresh.glyphs, fresh.measured) = (self.glyphs, self.measured);
        fresh.play(&Step::Draw(self.draw));
        fresh.look = self.look;
        fresh.client.show(self.look);
        if let Some(rows) = self.given[0] {
            fresh.play(&Step::Given(rows));
        }
        if let Some(rows) = self.given[1] {
            fresh.play(&Step::GivenInLines(rows));
        }
        fresh.finish();
        fresh.known()
    }

    /// With all of the document on the screen all of it comes in the end, also
    /// what was dropped.
    #[track_caller]
    fn assert_all_comes(&mut self) {
        if self.given_up {
            return;
        }
        self.client.on_screen = self.blocks();
        let right = self.right();
        // The thread of a job that is cancelled may hold others up still, and
        // nothing tells of its end.
        let begun = Instant::now();
        loop {
            self.finish();
            self.assert_kept("in the end");
            let known = self.known();
            if known == right || begun.elapsed() > TIMEOUT {
                assert_eq!(known, right, "in the end, and in another session");
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.given != [None; 2] {
            return;
        }
        let picture = |(id, drawing): (&DrawnId, &Drawing)| {
            matches!(drawing, Drawing::Picture(_)).then(|| id.clone())
        };
        for id in right.iter().filter_map(picture) {
            let bitmap = self.client.session.bitmap(&self.client.document, &id);
            assert!(bitmap.is_some(), "{id:?} is on the screen without a bitmap");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        // In milliseconds: a case whose drawings never come takes long.
        max_shrink_time: 60_000,
        ..ProptestConfig::with_cases(256)
    })]

    #[test]
    fn the_drawings_kept_are_those_that_are_made_anew(
        parts in any_parts(),
        other in any_parts(),
        steps in prop::collection::vec(any_step(), 1..24),
    ) {
        let mut walk = Walk::new(text_of(&parts), text_of(&other));
        walk.assert_kept("at first");
        for (n, step) in steps.iter().enumerate() {
            walk.play(step);
            walk.assert_kept(&format!("after step {n}, {step:?}"));
        }
        walk.assert_all_comes();
    }
}
