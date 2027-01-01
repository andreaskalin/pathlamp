//! Random keys, reloads, closes and moves with random delays of the search
//! end in the state of an instant search (keys-never-wait-for-a-search,
//! release 2). A delay is the number of steps between a search's start and
//! the step that lets it end, so a case is the same every time it runs.
//!
//! The reference is a viewer with an instant search, given the same steps.
//! What another client does while keys wait (behind an Enter or an `n`)
//! happens before them, so the reference gets it first and the waiting
//! keys when the search is let go.
//!
//! `&` and its Enter are among the keys (filter-beside-the-loop, release 5).
//!
//! Left out, because nothing settles what they are to give: `N`, an Enter
//! or an `n` behind an Enter that waits, and a move or a close by another
//! client while keys wait (those have tests of their own in
//! `search_held_changes`). Before a move or a close the search is let go.
//! The text fits on the screen: what the view has scrolled to on the way
//! is not compared.

mod search_held_common;

use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use search_held_common::*;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
enum Step {
    /// `/`, or `?` when backward.
    Open(bool),
    /// `&`, which asks for the lines to show.
    Filter,
    /// A character of the pattern.
    Char(char),
    Backspace,
    Enter,
    Escape,
    Next,
    Down,
    Up,
    /// Another client writes the file with so many lines more above and
    /// below, and reads it again.
    Reload(usize, usize),
    /// Another client moves the cursor.
    Goto(u64),
    /// The searches held are let go.
    Release,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => any::<bool>().prop_map(Step::Open),
        2 => Just(Step::Filter),
        6 => prop_oneof![Just('a'), Just('b')].prop_map(Step::Char),
        1 => Just(Step::Backspace),
        3 => Just(Step::Enter),
        1 => Just(Step::Escape),
        3 => Just(Step::Next),
        1 => Just(Step::Down),
        1 => Just(Step::Up),
        2 => (0..2usize, 0..2usize).prop_map(|(above, below)| Step::Reload(above, below)),
        1 => (1..9u64).prop_map(Step::Goto),
        2 => Just(Step::Release),
    ]
}

/// Every pattern of up to 3 of `a` and `b` is in it.
const BASE: &str = "abab one\n\
                    bbaa two\n\
                    none\n\
                    aaab three\n\
                    abba four\n\
                    bbba five\n\
                    baab six\n\
                    end\n";

/// `BASE` with `above` lines before it and `below` after it, none of which
/// has a match.
fn text(above: usize, below: usize) -> String {
    let above: String = (1..=above).map(|n| format!("zz {n}\n")).collect();
    let below: String = (1..=below).map(|n| format!("yy {n}\n")).collect();
    format!("{above}{BASE}{below}")
}

/// The two viewers, and what the steps so far mean for them.
struct Twins {
    held: Viewer,
    instant: Viewer,
    /// Whether the prompt is open once the keys sent have all run.
    prompt: bool,
    /// The characters in it.
    typed: usize,
    /// The keys that wait in the held viewer, not yet given to the other.
    waiting: Vec<String>,
    above: usize,
    below: usize,
}

impl Twins {
    /// Both with `/ab` accepted, so that `n` and an empty line have a
    /// pattern; the held viewer's gate closed.
    fn new() -> Twins {
        let mut held = Viewer::held(&text(0, 0));
        let mut instant = Viewer::instant(&text(0, 0));
        for view in [&mut held, &mut instant] {
            let asks = "prompt.open kind=lines";
            let params = json!({ "keys": "&", "command": asks, "context": "document" });
            view.run("keys.bind", params);
            view.key("/");
            view.type_keys("ab");
            view.key("enter");
            view.settle();
        }
        held.close();
        Twins {
            held,
            instant,
            prompt: false,
            typed: 0,
            waiting: Vec::new(),
            above: 0,
            below: 0,
        }
    }

    /// A key to both; the instant one gets it later when it waits in the
    /// held one, which it does behind a key whose answer is not there yet;
    /// one whose match is known already runs at once.
    fn key(&mut self, key: &str) {
        self.held.key(key);
        if self.held.view.session_mut().search_awaited() {
            self.waiting.push(key.to_owned());
        } else {
            self.instant.key(key);
        }
    }

    fn release(&mut self) {
        self.held.release();
        for key in std::mem::take(&mut self.waiting) {
            self.instant.key(&key);
        }
        self.instant.settle();
        self.held.close();
    }

    fn apply(&mut self, step: &Step) {
        match *step {
            Step::Open(backward) if !self.prompt => {
                self.key(if backward { "?" } else { "/" });
                self.prompt = true;
                self.typed = 0;
            }
            Step::Filter if !self.prompt => {
                self.key("&");
                self.prompt = true;
                self.typed = 0;
            }
            Step::Char(c) if self.prompt && self.typed < 3 => {
                self.key(&c.to_string());
                self.typed += 1;
            }
            Step::Backspace if self.prompt && self.typed > 0 => {
                self.key("backspace");
                self.typed -= 1;
            }
            Step::Enter if self.prompt && self.waiting.is_empty() => {
                self.key("enter");
                self.prompt = false;
            }
            Step::Escape => {
                // What waits is dropped. On an `n` that waits it ends the
                // wait and nothing else.
                let wait_only = self.waiting.first().is_some_and(|key| key == "n");
                self.waiting.clear();
                self.held.key("esc");
                if !wait_only {
                    self.instant.key("esc");
                }
                self.release();
                // Once more in the document, which empties the marks and
                // ends the cursor mode in both.
                self.key("esc");
                self.prompt = false;
            }
            Step::Next if !self.prompt => self.key("n"),
            Step::Down if !self.prompt => self.key("j"),
            Step::Up if !self.prompt => self.key("k"),
            Step::Reload(above, below) => {
                // Lines are only added, so that no line the cursor or the
                // search stands on goes.
                self.above += above;
                self.below += below;
                let new = text(self.above.min(2), self.below.min(2));
                self.held.reload(&new);
                self.instant.reload(&new);
            }
            Step::Goto(line) => {
                self.release();
                for view in [&mut self.held, &mut self.instant] {
                    let path = view.path.clone();
                    view.run("nav.goto", json!({ "path": path, "line": line }));
                }
                // The marks, when that was from a list to the file.
                self.release();
            }
            Step::Release => self.release(),
            _ => {}
        }
    }

    /// Both have the same, with no search waited for.
    fn compare(&mut self, after: &str) -> Result<(), TestCaseError> {
        prop_assert_eq!(self.held.seen(), self.instant.seen(), "{}", after);
        if self.prompt {
            prop_assert_eq!(self.held.status(), self.instant.status(), "{}", after);
        }
        Ok(())
    }
}

fn run(steps: &[Step], close: bool) -> Result<(), TestCaseError> {
    let mut twins = Twins::new();
    for step in steps {
        twins.apply(step);
        if matches!(step, Step::Release | Step::Goto(_) | Step::Escape) {
            twins.compare(&format!("after {step:?}"))?;
        }
    }
    if close {
        // The last step, with the search still held when nothing waits.
        if !twins.waiting.is_empty() {
            twins.release();
        }
        for view in [&mut twins.held, &mut twins.instant] {
            let path = view.path.clone();
            view.run("doc.close", json!({ "path": path }));
        }
        twins.release();
        let open = |view: &mut Viewer| {
            let list = view.run("doc.list", json!({})).to_string();
            (
                list.contains("doc.txt"),
                view.run("session.info", json!({}))["location"] == Value::Null,
            )
        };
        prop_assert_eq!(open(&mut twins.held), open(&mut twins.instant));
    } else {
        twins.release();
        twins.compare("at the end")?;
    }
    Ok(())
}

/// The cases run by default: a few seconds. `PROPTEST_CASES` raises it.
const CASES: u32 = 32;

#[test]
fn random_steps_with_delays_end_as_with_an_instant_search() {
    // The premise, once, outside the cases: the search is held.
    let mut twins = Twins::new();
    let held = twins.held.gate().arrived();
    twins.held.key("/");
    twins.held.type_keys("a");
    twins.held.gate().wait_arrived(held + 1);
    drop(twins);

    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(CASES);
    let mut runner = TestRunner::new(Config {
        cases,
        max_shrink_iters: 200,
        source_file: Some(file!()),
        ..Config::default()
    });
    let strategy = (
        proptest::collection::vec(step(), 1..30),
        proptest::bool::weighted(0.15),
    );
    let result = runner.run(&strategy, |(steps, close)| run(&steps, close));
    if let Err(error) = result {
        panic!("{error}\n{runner}");
    }
}
