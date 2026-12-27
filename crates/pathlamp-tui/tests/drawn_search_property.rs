//! Any search among drawn diagrams, with any motion, resize, reload and switch
//! of the view between its steps (markdown 6, mermaid-source). Which blocks
//! are shown as their source follows from the commands alone, and what they
//! answer: the model here knows nothing of the view. After a clear there is
//! none.
//!
//! Left out, because it is not settled what they are to give: a search begun
//! over one in progress, `search.update` by a script, and an abort after a
//! clear of the same search.

mod draw_common;
mod drawn_search_common;

use std::collections::BTreeSet;
use std::ops::Range;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::{Value, json};

/// In the paragraphs and in the diagrams.
const WORDS: [&str; 3] = ["ash", "elm", "oak"];

const PATTERNS: [&str; 9] = [
    "ash", "elm", "oak", "a", "flow", "mermaid", "Node1", "ash|Node", "nowhere",
];

#[derive(Debug, Clone, Copy)]
enum Part {
    Paragraph(usize),
    /// Its word, and what its first line and the others begin with.
    Diagram(usize, &'static str, &'static str),
}

/// The text of `parts`, with the node `Node<n>.` in diagram `n` alone.
fn text_of(parts: &[Part]) -> String {
    let mut diagrams = 0;
    let texts = parts.iter().map(|part| match *part {
        Part::Paragraph(word) => format!("the {} of a wood\n", WORDS[word]),
        Part::Diagram(word, first, others) => {
            let word = WORDS[word];
            let source = format!("flowchart TD\n    x[Node{diagrams}.] --> y[{word}]\n");
            diagrams += 1;
            let lines = fenced(&source);
            let lines = lines.lines().enumerate();
            lines
                .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
                .collect()
        }
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// The source of each diagram of `text`, its fences included.
fn blocks(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut rest = 0;
    while let Some(at) = text[rest..].find("```mermaid") {
        let start = rest + at;
        let end = start + 3 + text[start + 3..].find("```").unwrap() + 3;
        found.push(start..end);
        rest = end;
    }
    found
}

#[derive(Debug, Clone)]
enum Step {
    /// `search.start` by a script.
    Start(usize, bool),
    Next,
    Prev,
    Accept,
    Abort,
    Clear,
    /// A pattern typed in the prompt, some of it taken back and typed again,
    /// and then the prompt accepted or given up.
    Typed(usize, usize, bool),
    Scroll(i64),
    Cursor(usize),
    Goto(usize),
    Column(bool),
    Resize(u16, u16),
    /// `=`.
    Written,
    Draw,
    /// Another document, and back.
    Away,
    /// A paragraph more at the start of the file.
    Reload,
}

fn step() -> impl Strategy<Value = Step> {
    let pattern = 0..PATTERNS.len();
    prop_oneof![
        4 => (pattern.clone(), any::<bool>()).prop_map(|(p, back)| Step::Start(p, back)),
        6 => Just(Step::Next),
        3 => Just(Step::Prev),
        3 => Just(Step::Accept),
        2 => Just(Step::Abort),
        2 => Just(Step::Clear),
        4 => (pattern, 0..4usize, any::<bool>())
            .prop_map(|(p, taken, accept)| Step::Typed(p, taken, accept)),
        2 => (-20..20i64).prop_map(Step::Scroll),
        1 => (1..60usize).prop_map(Step::Cursor),
        1 => (1..60usize).prop_map(Step::Goto),
        1 => any::<bool>().prop_map(Step::Column),
        2 => (40..90u16, 8..90u16).prop_map(|(width, height)| Step::Resize(width, height)),
        1 => Just(Step::Written),
        1 => Just(Step::Draw),
        1 => Just(Step::Away),
        1 => Just(Step::Reload),
    ]
}

/// What the commands say, for diagrams numbered from 0.
#[derive(Default)]
struct Model {
    text: String,
    opened: BTreeSet<usize>,
    /// The ones that were open when the search in progress began.
    before: Option<BTreeSet<usize>>,
    written: bool,
    undrawn: bool,
}

impl Model {
    /// The block the match at `found`, a location, is in is opened, when the
    /// blocks are drawn.
    fn led_to(&mut self, found: &Value) {
        let at = usize::try_from(found["pos"]["offset"].as_u64().unwrap()).unwrap();
        let block = blocks(&self.text)
            .iter()
            .position(|block| block.contains(&at));
        if !(self.written || self.undrawn) {
            self.opened.extend(block);
        }
    }

    fn began(&mut self) {
        self.before = Some(self.opened.clone());
    }

    /// Back to what was open before the search in progress.
    fn returned(&mut self) {
        self.opened = self.before.clone().unwrap();
    }

    fn aborted(&mut self) {
        self.returned();
        self.before = None;
    }

    fn is_live(&self) -> bool {
        self.before.is_some()
    }
}

/// The rows of the document with their marks, and where the reader is in it.
fn place(view: &mut EventLoop) -> impl PartialEq + std::fmt::Debug + use<> {
    let marked = marks(view);
    let at = (cursor(view), screen_row(view), top(view), location(view));
    (body(view), marked, at)
}

struct Case {
    v: Viewer,
    model: Model,
}

impl Case {
    fn new(text: &str, height: u16) -> Case {
        Case {
            v: sized(text, 60, height),
            model: Model {
                text: text.to_owned(),
                ..Model::default()
            },
        }
    }

    fn abort(&mut self) {
        run(&mut self.v.view, "search.abort");
        self.model.aborted();
    }

    /// Where the line typed has led, and what that opens: the blocks of the
    /// letters before are closed. Whether it has a match.
    fn typed(&mut self) -> bool {
        let view = &mut self.v.view;
        let matches = run(view, "search.matches")["matches"].clone();
        let location = run(view, "session.info")["location"].clone();
        self.model.returned();
        let at_one = |m: &Value| m["range"]["start"]["offset"] == location["pos"]["offset"];
        let found = matches.as_array().unwrap().iter().any(at_one);
        if found {
            self.model.led_to(&location);
        }
        found
    }

    fn take(&mut self, step: &Step) -> Result<(), TestCaseError> {
        match *step {
            Step::Start(pattern, backward) if !self.model.is_live() => {
                let direction = if backward { "backward" } else { "forward" };
                let params = json!({
                    "pattern": PATTERNS[pattern], "mode": "regex", "direction": direction,
                });
                let found = ok(&mut self.v.view, "search.start", params);
                self.model.began();
                if !found["match"].is_null() {
                    self.model.led_to(&found["location"]);
                }
            }
            Step::Next | Step::Prev => {
                let next = matches!(step, Step::Next);
                let method = if next { "search.next" } else { "search.prev" };
                if let Ok(found) = dispatch(&mut self.v.view, method, json!({})) {
                    self.model.led_to(&found);
                }
            }
            Step::Accept if self.model.is_live() => {
                if let Ok(found) = dispatch(&mut self.v.view, "search.accept", json!({})) {
                    self.model.led_to(&found);
                    self.model.before = None;
                }
            }
            Step::Abort if self.model.is_live() => self.abort(),
            Step::Clear => {
                run(&mut self.v.view, "search.clear");
                self.model.opened.clear();
                self.compare("cleared")?;
                if self.model.is_live() {
                    run(&mut self.v.view, "search.abort");
                    run(&mut self.v.view, "search.clear");
                    self.model.before = None;
                }
            }
            Step::Typed(pattern, taken, accept) if !self.model.is_live() => {
                self.type_line(PATTERNS[pattern], taken, accept)?;
            }
            Step::Scroll(count) => {
                let params = json!({"unit": "line", "count": count});
                ok(&mut self.v.view, "view.scroll", params);
            }
            Step::Cursor(line) => {
                let line = line.min(self.model.text.lines().count());
                ok(&mut self.v.view, "view.cursor", json!({"line": line}));
            }
            Step::Goto(line) => {
                let line = line.min(self.model.text.lines().count());
                let params = json!({"path": self.v.path, "line": line});
                ok(&mut self.v.view, "nav.goto", params);
            }
            Step::Column(on) => cursor_mode(&mut self.v.view, on),
            Step::Resize(width, height) => resize(&mut self.v.view, width, height),
            Step::Written => {
                key(&mut self.v.view, "=");
                self.model.written = !self.model.written;
            }
            Step::Draw => {
                set_draw(&mut self.v.view, self.model.undrawn);
                self.model.undrawn = !self.model.undrawn;
            }
            Step::Away => {
                if self.model.is_live() {
                    self.abort();
                }
                let other = self.v.dir.path().join("other.md");
                ok(&mut self.v.view, "doc.open", json!({"path": other}));
                run(&mut self.v.view, "nav.back");
                self.model.opened.clear();
            }
            Step::Reload => {
                self.model.text = format!("the oak of a wood\n\n{}", self.model.text);
                reload(&mut self.v, &self.model.text);
            }
            _ => {}
        }
        Ok(())
    }

    fn type_line(
        &mut self,
        pattern: &str,
        taken: usize,
        accept: bool,
    ) -> Result<(), TestCaseError> {
        settle(&mut self.v.view);
        let before = place(&mut self.v.view);
        key(&mut self.v.view, "/");
        self.model.began();
        let taken = taken.min(pattern.len());
        let again = &pattern[pattern.len() - taken..];
        let keys = pattern.chars().map(|c| c.to_string());
        let keys = keys
            .chain((0..taken).map(|_| "backspace".to_owned()))
            .chain(again.chars().map(|c| c.to_string()));
        let mut found = false;
        for name in keys {
            key(&mut self.v.view, &name);
            found = self.typed();
            self.compare(&format!("{name} typed"))?;
        }
        if accept {
            key(&mut self.v.view, "enter");
            if !found {
                // The prompt says so and stays.
                key(&mut self.v.view, "esc");
                self.model.returned();
            }
            self.model.before = None;
        } else {
            key(&mut self.v.view, "esc");
            self.model.aborted();
            settle(&mut self.v.view);
            prop_assert_eq!(place(&mut self.v.view), before, "given up");
        }
        Ok(())
    }

    /// Each diagram whose node is on the screen is shown as the model says.
    fn compare(&mut self, after: &str) -> Result<(), TestCaseError> {
        settle(&mut self.v.view);
        if self.model.written || self.model.undrawn {
            return Ok(());
        }
        for n in 0..blocks(&self.model.text).len() {
            let expected = if self.model.opened.contains(&n) {
                As::Source
            } else {
                As::Drawing
            };
            let shown = node(&mut self.v.view, &format!("Node{n}."));
            prop_assert!(
                shown == expected || shown == As::Nowhere,
                "{after}: diagram {n} is {shown:?}: {:#?}",
                body(&mut self.v.view)
            );
        }
        Ok(())
    }

    /// Cleared and shown as it was at first, every diagram is a drawing.
    fn end(&mut self) -> Result<(), TestCaseError> {
        self.take(&Step::Clear)?;
        for (is, step) in [
            (self.model.written, Step::Written),
            (self.model.undrawn, Step::Draw),
        ] {
            if is {
                self.take(&step)?;
            }
        }
        self.v.view.resized(200);
        settle(&mut self.v.view);
        for n in 0..blocks(&self.model.text).len() {
            let shown = node(&mut self.v.view, &format!("Node{n}."));
            prop_assert_eq!(shown, As::Drawing, "diagram {} at the end", n);
        }
        Ok(())
    }
}

trait Resized {
    fn resized(&mut self, height: u16);
}

impl Resized for EventLoop {
    /// High enough for all of a document.
    fn resized(&mut self, height: u16) {
        resize(self, 60, height);
    }
}

fn parts() -> impl Strategy<Value = Vec<Part>> {
    let inside = prop::sample::select(vec![("", ""), ("- ", "  "), ("> ", "> ")]);
    let diagram =
        (0..3usize, inside).prop_map(|(w, (first, others))| Part::Diagram(w, first, others));
    let paragraph = (0..3usize).prop_map(Part::Paragraph);
    prop::collection::vec(prop_oneof![3 => paragraph, 2 => diagram], 2..12)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        max_shrink_iters: 300,
        ..ProptestConfig::default()
    })]

    #[test]
    fn the_blocks_opened_follow_from_the_commands(
        parts in parts(),
        height in 10u16..60,
        steps in prop::collection::vec(step(), 1..16),
    ) {
        let mut case = Case::new(&text_of(&parts), height);
        for step in &steps {
            case.take(step)?;
            case.compare(&format!("after {step:?}"))?;
        }
        case.end()?;
    }
}
