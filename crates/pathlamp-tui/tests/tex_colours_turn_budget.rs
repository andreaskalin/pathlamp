//! While the colours of long formulas arrive no turn of the loop takes much
//! longer than while those of as many fences of the same TeX do (markdown 6,
//! tex-colours): what a turn takes in is bounded by the bytes of the TeX and
//! not by the number of formulas.
//!
//! A turn is all on the thread of the loop, so its CPU time is measured. The
//! two are measured in turns.

mod source_colours_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::time::Duration;

use in_turns::in_turns;
use pathlamp_term::ColorDepth;
use pathlamp_tui::Size;
use serde_json::{Value, json};
use source_colours_common::gate::Gate;
use source_colours_common::*;
use thread_time::thread_time;

const SIZE: Size = Size {
    width: 100,
    height: 40,
};

/// So many that they are several events, however short they are.
const FORMULAS: usize = 250;

/// The most the longest turn may take, in times that of the fences.
const TIMES: u32 = 3;

/// The longest turn from when the job of `text` begins to its end. All else
/// that the opening starts is done before.
fn longest_turn(text: &str) -> Duration {
    let gate = Gate::default();
    gate.close();
    let hook = gate.hook();
    let files = [("doc.md", text)];
    let mut v = viewer_prepared(&files, caps(ColorDepth::Rgb), SIZE, |session| {
        session.hold_highlighting(hook);
    });
    gate.wait_arrived(1);
    while running(&v.ok("job.list", json!({}))) > 1 {
        std::thread::yield_now();
    }
    gate.open();
    let mut longest = Duration::ZERO;
    loop {
        let (jobs, took) = thread_time(|| v.ok("job.list", json!({})));
        longest = longest.max(took);
        if running(&jobs) == 0 {
            return longest;
        }
        // So that a turn takes in what one event brings, not more.
        std::thread::sleep(Duration::from_micros(300));
    }
}

/// How many of `jobs` run.
fn running(jobs: &Value) -> usize {
    let jobs = jobs["jobs"].as_array().unwrap().iter();
    jobs.filter(|job| job["state"] == "running").count()
}

#[test]
fn no_turn_is_long_while_the_colours_of_long_formulas_arrive() {
    for bytes in [300, 2_000] {
        let tex = "x_1 + ".repeat(bytes / 6);
        let formulas = format!("${tex}y$\n\n").repeat(FORMULAS);
        let fences = format!("```latex\n${tex}y$\n```\n\n").repeat(FORMULAS);
        let took = in_turns(
            1,
            || [longest_turn(&fences), longest_turn(&formulas)],
            |[fences, formulas]| *formulas < *fences * TIMES,
        );
        println!("the longest turn of fences and of formulas of {bytes} bytes: {took:.1?}");
        assert!(
            took.is_ok(),
            "of {bytes} bytes, over {TIMES} times: {took:.1?}"
        );
    }
}
