//! The first screen of a document of 2,000 formulas has its colours no later
//! than one of as many fences of code with the same TeX, and so has the last
//! (markdown 6, tex-colours).
//!
//! The job is a thread's and the loop is woken by what it publishes, so what
//! is measured is the time passed, from the gate the job waits at to the
//! frame that has the colour. The syntaxes are loaded before, by another
//! document. The two are measured in turns.

mod source_colours_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use std::time::{Duration, Instant};

use in_turns::in_turns;
use pathlamp_term::ColorDepth;
use pathlamp_tui::Size;
use serde_json::json;
use source_colours_common::gate::Gate;
use source_colours_common::*;

const SIZE: Size = Size {
    width: 60,
    height: 30,
};

const FORMULAS: usize = 2_000;

/// The most the colours of formulas may take, in times those of the fences.
const TIMES: f64 = 2.0;

/// What they may take over that. A screen has more formulas than fences, up to
/// 200 of them in a paragraph; all 2,000 take several times this.
const SLACK: Duration = Duration::from_millis(150);

/// The formula of a number, and what is around it.
type Written = fn(usize) -> String;

/// How long the first screen of `text` waits for its last `\alpha` to be
/// coloured, and how long the job takes to its end.
fn measure(text: &str) -> [Duration; 2] {
    let gate = Gate::default();
    let hook = gate.hook();
    let files = [
        ("warm.md", "```latex\n$\\alpha_1 + 2$\n```\n"),
        ("doc.md", text),
    ];
    let mut v = viewer_prepared(&files, caps(ColorDepth::Rgb), SIZE, |session| {
        session.hold_highlighting(hook);
        let set = json!({"name": "nav.implicit_links", "value": false});
        session.dispatch("config.set", set).unwrap();
    });
    v.settle();
    gate.close();
    let path = v.dir.join("doc.md");
    v.ok("doc.open", json!({"path": path.to_str().unwrap()}));
    gate.wait_arrived(2);
    let rows = v.screen();
    let shown = rows
        .iter()
        .rposition(|row| row.contains("\\alpha"))
        .unwrap();
    let col = rows[shown].split("\\alpha").next().unwrap().chars().count();
    let cell = (u16::try_from(col).unwrap(), u16::try_from(shown).unwrap());
    let keyword = look("dark", "token.keyword");
    assert_ne!(v.style(cell), keyword, "the job is at the gate");
    let started = Instant::now();
    gate.open();
    while v.style(cell) != keyword {
        // Asked in a turn of the loop, which takes what a job that has ended
        // published.
        let jobs = v.jobs(Some("doc.highlight"));
        v.view.draw().unwrap();
        let runs = jobs.iter().any(|job| job["state"] == "running");
        assert!(runs || v.style(cell) == keyword, "no colour: {rows:#?}");
    }
    let first = started.elapsed();
    v.settle();
    let all = started.elapsed();
    assert_eq!(v.colourings(), 2, "one job for each document");
    [first, all]
}

#[test]
fn the_colours_of_2000_formulas_come_as_soon_as_those_of_fences() {
    let fences: String = (0..FORMULAS)
        .map(|n| format!("```latex\n$\\alpha_{n} + x^2$\n```\n\n"))
        .collect();
    let shapes: [(&str, Written); 4] = [
        ("alone", |n| format!("$$\n\\alpha_{n} + x^2\n$$\n\n")),
        ("in fences", |n| {
            format!("```math\n\\alpha_{n} + x^2\n```\n\n")
        }),
        ("in paragraphs", |n| {
            format!("so $\\alpha_{n} + x^2$ is\n\n")
        }),
        // One paragraph, and many on a line.
        ("in one paragraph", |n| {
            let end = if n % 8 == 7 { "\n" } else { " " };
            format!("$\\alpha_{n} + x^2${end}")
        }),
    ];
    for (what, formula) in shapes {
        let formulas: String = (0..FORMULAS).map(formula).collect();
        let took = in_turns(
            2,
            || {
                let [first, all] = measure(&fences);
                let [formulas_first, formulas_all] = measure(&formulas);
                [first, formulas_first, all, formulas_all]
            },
            |&[first, formulas_first, all, formulas_all]: &[Duration; 4]| {
                let within = |took: Duration, of: Duration| took < of.mul_f64(TIMES) + SLACK;
                within(formulas_first, first) && within(formulas_all, all)
            },
        );
        println!(
            "the first screen of {FORMULAS} fences and of formulas {what}, and all: {took:.1?}"
        );
        assert!(took.is_ok(), "{what}, over {TIMES} times: {took:.1?}");
    }
}
