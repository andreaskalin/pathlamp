//! Which blocks are laid out where each is longer than the source that a
//! window holds beside the screen (release 5, plain-cell-costs-little): a
//! motion or a search whose target the window holds lays out nothing, and
//! going to and fro beside such blocks lays each out once.
//!
//! The blocks are paragraphs of 70, 140 and 300 KB, a piece each, alone and
//! with a short one between, wrapped and not.

use std::collections::BTreeMap;
use std::ops::Range;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{EventLoop, Runs, Size, ok, temp_file, viewing};

const SIZE: Size = Size {
    width: 100,
    height: 40,
};

/// The long paragraphs of a document, and the one that the reader is in.
const LONG: usize = 10;
const HERE: usize = 5;

type Step = (&'static str, Value);

struct Document {
    view: EventLoop,
    runs: Runs,
    /// The blocks from a long paragraph to the next.
    step: usize,
    what: String,
    _dir: TempDir,
}

impl Document {
    fn new(bytes: usize, between: bool, wrap: bool) -> Document {
        let words: String = (0..).map(|n| format!("w{n} ")).take(bytes / 5).collect();
        let long = words[..bytes].trim_end();
        let after = if between { "\n\nshort\n\n" } else { "\n\n" };
        let text = format!("{long}{after}").repeat(LONG);
        let (dir, path) = temp_file("long.md", &text);
        let (mut view, runs) = viewing(&path, SIZE, false);
        ok(&mut view, "view.wrap", json!({ "enabled": wrap }));
        Document {
            view,
            runs,
            step: 1 + usize::from(between),
            what: format!("{bytes} bytes, short ones between {between}, wrap {wrap}"),
            _dir: dir,
        }
    }

    /// The source line of long paragraph `n`.
    fn line(&self, n: usize) -> usize {
        2 * n * self.step + 1
    }

    /// Does `step` and draws; the runs of blocks it laid out.
    fn runs(&mut self, (method, params): &Step) -> Vec<Range<usize>> {
        self.runs.take();
        ok(&mut self.view, method, params.clone());
        self.view.draw().unwrap();
        self.runs.take()
    }

    /// Does `steps`; what each block was laid out for, if more than once.
    fn again(&mut self, steps: &[Step]) -> Vec<String> {
        let mut laid: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for step in steps {
            for block in self.runs(step).into_iter().flatten() {
                let steps = laid.entry(block).or_default();
                steps.push(format!("{} {}", step.0, step.1));
            }
        }
        let again = laid.into_iter().filter(|(_, steps)| steps.len() > 1);
        again
            .map(|(block, steps)| format!("{}: block {block} for {steps:?}", self.what))
            .collect()
    }
}

fn goto(line: usize) -> Step {
    ("view.goto", json!({"target": "line", "value": line}))
}

fn scroll(count: i64) -> Step {
    ("view.scroll", json!({"unit": "line", "count": count}))
}

fn step(name: &'static str) -> Step {
    (name, json!({}))
}

/// Every kind of document with paragraphs of `bytes` bytes.
fn documents(bytes: usize) -> impl Iterator<Item = Document> {
    [(false, true), (true, true), (false, false), (true, false)]
        .into_iter()
        .map(move |(between, wrap)| Document::new(bytes, between, wrap))
}

/// Within one paragraph: the first time nothing is laid out twice, and then
/// nothing at all.
#[track_caller]
fn assert_stays(bytes: usize) {
    let mut wrong = Vec::new();
    for mut document in documents(bytes) {
        let here = document.line(HERE);
        let search = (
            "search.start",
            json!({"pattern": "w[0-9]*7", "mode": "regex"}),
        );
        wrong.extend(document.again(&[goto(here), search]));
        let steps = [
            step("search.next"),
            step("search.next"),
            step("search.prev"),
            goto(here),
            goto(here),
            ("view.cursor", json!({ "line": here })),
            ("view.cursor", json!({"line": here, "col": 9})),
            ("view.column", json!({"enabled": false})),
            ("mark.set", json!({"name": "a"})),
            step("search.next"),
            ("mark.jump", json!({"name": "a"})),
        ];
        wrong.extend(document.again(&steps));
        for step in steps.iter().chain(&steps) {
            let runs = document.runs(step);
            if !runs.is_empty() {
                wrong.push(format!("{}: {step:?} lays out {runs:?}", document.what));
            }
        }
    }
    let first = &wrong[..wrong.len().min(6)];
    assert!(wrong.is_empty(), "{} times, first {first:#?}", wrong.len());
}

/// From a paragraph to its neighbour and back, by a jump, by lines over the
/// boundary and by a mark and back, each block is laid out once.
#[track_caller]
fn assert_to_and_fro(bytes: usize) {
    let mut wrong = Vec::new();
    for mut document in documents(bytes) {
        let [above, here] = [HERE - 1, HERE].map(|n| document.line(n));
        let mut steps = vec![goto(here), goto(above), goto(here), goto(above), goto(here)];
        for _ in 0..3 {
            steps.extend([-3, 3, -50, 50].map(scroll));
        }
        let jump = ("mark.jump", json!({"name": "a"}));
        steps.extend([("mark.set", json!({"name": "a"})), goto(above)]);
        steps.extend([jump.clone(), step("nav.back"), jump, step("nav.back")]);
        wrong.extend(document.again(&steps));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_target_in_a_block_of_70_kb_lays_out_nothing() {
    assert_stays(70_000);
}

#[test]
fn a_target_in_a_block_of_140_kb_lays_out_nothing() {
    assert_stays(140_000);
}

#[test]
fn a_target_in_a_block_of_300_kb_lays_out_nothing() {
    assert_stays(300_000);
}

#[test]
fn to_and_fro_between_blocks_of_70_kb_lays_each_out_once() {
    assert_to_and_fro(70_000);
}

#[test]
fn to_and_fro_between_blocks_of_140_kb_lays_each_out_once() {
    assert_to_and_fro(140_000);
}

#[test]
fn to_and_fro_between_blocks_of_300_kb_lays_each_out_once() {
    assert_to_and_fro(300_000);
}
