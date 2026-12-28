//! The view after a walk of slides, resizes and jumps is as one made afresh
//! (release 5, kept-lines-are-moved): it shows what the view of the whole
//! document does, and its layout is the one of its window laid out alone,
//! with the entries of the tables and the blocks of code. In markdown of
//! blocks of every kind: `property` has it for long tables, and
//! `super::super::property` for the lines of a text.

use proptest::prelude::*;
use proptest::sample::Index;
use proptest::strategy::ValueTree;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use serde_json::json;

use super::property::config;
use super::{Action, Pair, Size};
use crate::front_end::Viewing;

/// Each `@` becomes a number that no other block has. No code names its
/// language and there is no formula: their colours come when a job is done, not
/// in both viewers at once.
const BLOCKS: [&str; 8] = [
    "## Heading @\n",
    "Words @ with a [link](other.md), `code` and **bold** text, long enough to wrap.\n",
    "```\nfn a@() {\n\tlet long = \"a line that is wider than a narrow window is\";\n}\n```\n",
    "- item @\n  ```\n  code in a list\n  ```\n- | a | b |\n  |---|---|\n  | c | d@ |\n",
    "> quoted @\n>\n> ```\n> ls\n> ```\n",
    "| a | b |\n|---|--:|\n| `c` | [d](other.md) |\n| more words in a cell | @ |\n",
    "| first column | second column | third column | fourth | fifth |\n|---|---|---|---|---|\n\
     | wide words here | others over there | and yet some more | x | @ |\n",
    "---\n",
];

fn text() -> impl Strategy<Value = String> {
    let blocks = prop::collection::vec(prop::sample::select(BLOCKS.to_vec()), 60..160);
    blocks.prop_map(|blocks| {
        let numbered = blocks.iter().enumerate();
        let numbered = numbered.map(|(i, block)| block.replace('@', &i.to_string()));
        numbered.collect::<Vec<_>>().join("\n")
    })
}

#[derive(Debug, Clone)]
enum Step {
    Scroll(&'static str, i64),
    Line(Index),
    Percent(u8),
    End(&'static str),
    Block(bool),
    Sideways(i64),
    Resize(u16, u16),
    Numbers(bool),
}

fn step() -> impl Strategy<Value = Step> {
    let unit = prop::sample::select(vec!["line", "half_page", "page"]);
    let end = prop::sample::select(vec!["top", "bottom"]);
    prop_oneof![
        8 => (unit, prop_oneof![1i64..=6, -4i64..=-1])
            .prop_map(|(unit, count)| Step::Scroll(unit, count)),
        2 => any::<Index>().prop_map(Step::Line),
        1 => (0u8..=100).prop_map(Step::Percent),
        1 => end.prop_map(Step::End),
        2 => any::<bool>().prop_map(Step::Block),
        1 => prop_oneof![1i64..30, -30i64..0].prop_map(Step::Sideways),
        2 => size().prop_map(|size| Step::Resize(size.width, size.height)),
        1 => any::<bool>().prop_map(Step::Numbers),
    ]
}

fn size() -> impl Strategy<Value = Size> {
    (20u16..100, 7u16..18).prop_map(|(width, height)| Size { width, height })
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(step(), 5..30)
}

impl Step {
    fn action(&self, lines: usize) -> Action {
        let goto = |to| Action::Run("view.goto", to);
        match self {
            Step::Scroll(unit, count) => {
                Action::Run("view.scroll", json!({"unit": unit, "count": count}))
            }
            Step::Line(index) => goto(json!({"target": "line", "value": index.index(lines) + 1})),
            Step::Percent(value) => goto(json!({"target": "percent", "value": value})),
            Step::End(target) => goto(json!({ "target": target })),
            Step::Block(next) => {
                let direction = if *next { "next" } else { "prev" };
                goto(json!({"target": "block", "direction": direction}))
            }
            Step::Sideways(count) => Action::Run("view.hscroll", json!({ "count": count })),
            Step::Resize(width, height) => {
                Action::Run("view.resize", json!({"width": width, "height": height}))
            }
            Step::Numbers(on) => {
                let set = json!({"name": "view.code_line_numbers", "value": on});
                Action::Run("config.set", set)
            }
        }
    }
}

/// How the layout that the viewer holds differs from the one of its window
/// made without a layout before it.
fn afresh(pair: &mut Pair) -> Result<(), String> {
    let area = pair.windowed.view.view_mut().area();
    let lay = area.window_layout.as_ref().ok_or("no document")?;
    let options = area.layout_options();
    let fresh = lay(&area.pieces, area.text_width, &options, area.window(), None);
    let held = &area.layout;
    if held.tables != fresh.tables || held.code_blocks != fresh.code_blocks {
        let entries = [held, &fresh].map(|l| format!("{:?}, {:?}", l.tables, l.code_blocks));
        return Err(format!("the entries, held and afresh: {entries:#?}"));
    }
    if *held != fresh {
        return Err("the lines or the position map".to_owned());
    }
    Ok(())
}

/// Does `steps` on `text`, and compares after each. How many of them slid the
/// window to one that has some of the pieces of the one before.
fn walk(text: &str, size: Size, steps: &[Step]) -> Result<usize, String> {
    let mut pair = Pair::new("blocks.md", text, size);
    let lines = text.lines().count();
    let mut slid = 0;
    pair.alike()?;
    afresh(&mut pair).map_err(|differ| format!("the first frame: {differ}"))?;
    for (i, step) in steps.iter().enumerate() {
        let before = pair.windowed.view.view_mut().area().window();
        let action = step.action(lines);
        let failed = |differ| format!("step {i}, {action:?}: {differ}");
        pair.act(&action).map_err(failed)?;
        afresh(&mut pair).map_err(failed)?;
        let after = pair.windowed.view.view_mut().area().window();
        let moves = matches!(step, Step::Scroll(..) | Step::Line(_) | Step::Block(_));
        let kept = before.start.max(after.start) < before.end.min(after.end);
        slid += usize::from(moves && before != after && kept);
    }
    Ok(slid)
}

proptest! {
    #![proptest_config(config(12))]

    #[test]
    fn a_view_after_a_walk_is_as_one_made_afresh(
        text in text(), size in size(), steps in steps(),
    ) {
        walk(&text, size, &steps).map_err(TestCaseError::fail)?;
    }
}

/// Over walks of a fixed seed, drawn as the property draws its own.
#[test]
fn the_random_walks_slide_the_window_over_lines_that_it_keeps() {
    const WALKS: usize = 8;
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    let mut slid = 0;
    for _ in 0..WALKS {
        let drawn = (text(), size(), steps()).new_tree(&mut runner).unwrap();
        let (text, size, steps) = drawn.current();
        slid += walk(&text, size, &steps).unwrap();
    }
    println!("{slid} slides that keep lines in {WALKS} walks");
    assert!(slid >= WALKS, "only {slid} slides in {WALKS} walks");
}
