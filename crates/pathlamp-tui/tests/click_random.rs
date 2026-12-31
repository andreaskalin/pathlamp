//! Presses, releases that may never come, motions, focus reports, time and
//! selections in any order, in tmux and outside: a viewer ends with what a
//! small model of the rules says is selected, and where its cursor is.

mod click_ends_common;
mod mouse_common;

use click_ends_common::*;
use proptest::prelude::*;
use serde_json::json;

#[derive(Debug, Clone)]
enum Step {
    /// `right` or the left button goes down, at a place of [`PLACES`].
    Press {
        right: bool,
        at: usize,
    },
    /// The pointer moves with the button held, as far as the terminal knows.
    Motion {
        right: bool,
        to: usize,
    },
    Release {
        right: bool,
        at: usize,
    },
    /// Both at one place.
    Click {
        at: usize,
    },
    Focus(bool),
    Pass(u64),
    /// Lines 3 and 4 by `V`.
    Lines,
    /// `alpha` by command.
    Word,
}

/// Lines of [`TEXT`], from 1, and columns on them, from 0, in the middle of
/// a word.
const PLACES: [(usize, usize); 4] = [(1, 2), (3, 7), (4, 2), (5, 3)];

/// The cell a place is shown in.
fn cell((line, col): (usize, usize)) -> Cell {
    // Under the breadcrumbs, and with no gutter.
    (col as u16 + 1, line as u16 + 1)
}

fn offset((line, col): (usize, usize)) -> usize {
    let before: usize = TEXT.lines().take(line - 1).map(|l| l.len() + 1).sum();
    before + col
}

/// The text between two places, both ends included.
fn between(a: usize, b: usize) -> String {
    let (a, b) = (offset(PLACES[a]), offset(PLACES[b]));
    TEXT[a.min(b)..=a.max(b)].to_owned()
}

#[derive(Debug, Clone, Copy)]
struct Held {
    right: bool,
    at: usize,
    brings_focus: bool,
    dragged: bool,
}

/// The rules, by hand.
#[derive(Debug, Default)]
struct Model {
    tmux: bool,
    now: u64,
    tells_focus: bool,
    /// When the focus came, until a button is pressed.
    came: Option<u64>,
    held: Option<Held>,
    selected: Option<String>,
    /// The cursor's line, while the cursor mode was never on: the tests of
    /// the mode say where it goes there.
    line: usize,
    mode: bool,
}

impl Model {
    fn press(&mut self, right: bool, at: usize) {
        let came = self.came.take();
        self.held = Some(Held {
            right,
            at,
            brings_focus: came.is_some_and(|came| self.now - came <= 100),
            dragged: false,
        });
    }

    fn motion(&mut self, right: bool, to: usize) {
        if let Some(held) = &mut self.held
            && held.right == right
            && !right
        {
            held.dragged = true;
            self.selected = Some(between(held.at, to));
        }
    }

    fn release(&mut self, right: bool, at: usize) {
        let Some(held) = self.held.take() else {
            return;
        };
        if held.right != right || right {
            return;
        }
        if held.at != at {
            self.selected = Some(between(held.at, at));
        } else if held.brings_focus && !held.dragged {
            // It did that.
        } else if self.selected.is_none() {
            self.line = PLACES[at].0;
        } else if held.dragged || (self.tells_focus && !self.tmux) {
            self.selected = None;
        }
    }

    fn focus(&mut self, gained: bool) {
        self.tells_focus = true;
        self.held = None;
        self.came = gained.then_some(self.now);
    }
}

fn button(right: bool, code: u8) -> u8 {
    code + if right { 2 } else { 0 }
}

fn report(code: u8, at: usize, end: char) -> String {
    let (col, row) = cell(PLACES[at]);
    format!("\x1b[<{code};{col};{row}{end}")
}

fn run(terminal: &mut Terminal, model: &mut Model, step: &Step) {
    match *step {
        Step::Press { right, at } => {
            terminal.read(&report(button(right, 0), at, 'M'));
            model.press(right, at);
        }
        Step::Motion { right, to } => {
            terminal.read(&report(button(right, 32), to, 'M'));
            model.motion(right, to);
        }
        Step::Release { right, at } => {
            terminal.read(&report(button(right, 0), at, 'm'));
            model.release(right, at);
            // The next click is no second one of a double click.
            pass(terminal, model, 500);
        }
        Step::Click { at } => {
            run(terminal, model, &Step::Press { right: false, at });
            run(terminal, model, &Step::Release { right: false, at });
        }
        Step::Focus(gained) => {
            terminal.read(if gained { FOCUS_IN } else { FOCUS_OUT });
            model.focus(gained);
        }
        Step::Pass(by) => pass(terminal, model, by),
        Step::Lines => {
            if terminal.selected().is_some() {
                terminal.ok("sel.clear", json!({}));
            }
            terminal.select_lines();
            model.selected = terminal.selected();
            model.mode = true;
        }
        Step::Word => {
            // Not in the mode, whose selection is the cursor's.
            if !model.mode {
                terminal.ok(
                    "sel.set",
                    json!({"range": {"start": {"offset": 0}, "end": {"offset": 5}}}),
                );
                model.selected = Some("alpha".to_owned());
            }
        }
    }
}

fn pass(terminal: &mut Terminal, model: &mut Model, by: u64) {
    terminal.pass(ms(by));
    model.now += by;
}

fn step() -> impl Strategy<Value = Step> {
    let place = 0..PLACES.len();
    let right = prop::bool::weighted(0.25);
    prop_oneof![
        3 => (right, place.clone()).prop_map(|(right, at)| Step::Press { right, at }),
        2 => (right, place.clone()).prop_map(|(right, to)| Step::Motion { right, to }),
        2 => (right, place.clone()).prop_map(|(right, at)| Step::Release { right, at }),
        3 => place.prop_map(|at| Step::Click { at }),
        3 => prop::bool::weighted(0.7).prop_map(Step::Focus),
        2 => prop::sample::select(vec![1, 60, 100, 101, 600]).prop_map(Step::Pass),
        1 => Just(Step::Lines),
        1 => Just(Step::Word),
    ]
}

/// A viewer after `steps`, compared with the model after each.
fn check(tmux: bool, steps: &[Step]) -> Result<(), TestCaseError> {
    let new = if tmux {
        Terminal::in_tmux
    } else {
        Terminal::new
    };
    let mut terminal = new(TEXT, "doc.txt");
    let mut model = Model {
        tmux,
        line: 1,
        ..Model::default()
    };
    for (n, step) in steps.iter().enumerate() {
        run(&mut terminal, &mut model, step);
        prop_assert_eq!(
            terminal.selected(),
            model.selected.clone(),
            "step {}: {:?}",
            n,
            step
        );
        if !model.mode {
            let line = terminal.ok("view.cursor", json!({}))["line"].clone();
            prop_assert_eq!(line, json!(model.line), "step {}: {:?}", n, step);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(64) })]

    #[test]
    fn whatever_the_mouse_and_the_focus_do_a_click_keeps_to_the_rules(
        tmux in prop::bool::ANY,
        steps in prop::collection::vec(step(), 1..40),
    ) {
        check(tmux, &steps)?;
    }
}

/// In tmux a press that changes to the pane and is let go in another comes
/// without its release, and no report says that the focus went.
#[test]
fn a_click_long_after_a_press_that_was_never_let_go_is_an_ordinary_one() {
    for tmux in [false, true] {
        let steps = [
            Step::Focus(true),
            Step::Press {
                right: false,
                at: 0,
            },
            Step::Pass(5000),
            Step::Click { at: 3 },
        ];
        check(tmux, &steps).unwrap();
    }
}

#[test]
fn a_click_while_the_button_that_brought_the_focus_is_held_is_an_ordinary_one() {
    let steps = [
        Step::Focus(true),
        Step::Press { right: true, at: 0 },
        Step::Pass(300),
        Step::Click { at: 3 },
        Step::Release { right: true, at: 0 },
        Step::Click { at: 2 },
    ];
    check(false, &steps).unwrap();
}

#[test]
fn a_click_after_a_press_that_another_button_s_release_ended_is_an_ordinary_one() {
    let steps = [
        Step::Focus(true),
        Step::Press {
            right: false,
            at: 0,
        },
        Step::Release { right: true, at: 0 },
        Step::Click { at: 1 },
    ];
    check(false, &steps).unwrap();
}
