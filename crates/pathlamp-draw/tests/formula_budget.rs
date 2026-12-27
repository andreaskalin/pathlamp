//! Hostile TeX has its answer within a second in a release build (markdown 6,
//! formula-svg). The library cannot be stopped, so what would take longer must
//! not reach it, or not be let grow in it.
//!
//! The time is this thread's on the CPU: `formula_svg` does its work on the
//! thread that calls it. The name ends in `_budget`, so `cargo xtask ci` runs
//! it on its own.

#![cfg(feature = "pictures")]

mod formula_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::time::Duration;

use pathlamp_draw::{MAX_TEX, NotDrawn, formula_svg};

/// A debug build is 10 to 20 times slower here.
const BOUND: Duration = Duration::from_secs(if cfg!(debug_assertions) { 15 } else { 1 });

/// `leaf` as often as makes `total` characters, by macros in macros, within
/// `levels` of `open` and `close`.
fn grown(leaf: &str, total: usize, (open, close): (&str, &str), levels: usize) -> String {
    let some = (1_500 / leaf.len()).clamp(1, 60);
    let times = total / (leaf.len() * some);
    let across = times.isqrt().max(1);
    let tex = format!(
        r"\def\p{{{}}}\def\q{{{}}}{}{}{}",
        leaf.repeat(some),
        r"\p".repeat(across),
        open.repeat(levels),
        r"\q".repeat(times / across),
        close.repeat(levels),
    );
    assert!(tex.len() <= MAX_TEX, "{} bytes", tex.len());
    tex
}

/// Each asks the most of another part of the library. The times given are of
/// the library alone in a release build, where the ones over a second are met
/// only by a source that is not let grow so far.
fn hostile() -> Vec<(&'static str, String)> {
    // A bracket as high as it gets is 200 parts.
    let bracket = r"\left(\rule{1em}{999em}\right)";
    vec![
        ("letters", grown("x", 190_000, ("", ""), 0)),
        (
            "rows",
            grown(r"x&x\\", 190_000, (r"\begin{matrix}", r"\end{matrix}"), 1),
        ),
        ("roots", grown(r"\sqrt{x}", 190_000, ("", ""), 0)),
        ("chemistry", grown(r"\ce{H2O}", 190_000, ("", ""), 0)),
        // 1.2 to 1.8 s, 2.4 million parts.
        ("brackets", grown(bracket, 190_000, ("", ""), 0)),
        // 10 s: each level copies all that is in it.
        ("nested", grown(bracket, 190_000, (r"\binom{", "}{x}"), 30)),
        // 12 s, and half a gigabyte.
        (
            "nested rows",
            grown(bracket, 190_000, (r"\begin{cases}", r"\end{cases}"), 30),
        ),
        (
            "doubled",
            format!(
                r"\newcommand{{\a}}[1]{{\frac{{#1}}{{#1}}}}{}x{}",
                r"\a{".repeat(40),
                "}".repeat(40)
            ),
        ),
        // As many cells as a formula may have, within others.
        (
            "columns",
            format!(
                r"{}\begin{{array}}{{*{{50}}{{|c|}}}}{}\end{{array}}{}",
                r"\begin{cases}".repeat(25),
                r"x\\".repeat(60),
                r"\end{cases}".repeat(25)
            ),
        ),
        // 2.2 s: each table by itself has few cells, but many lines.
        (
            "tables beside each other",
            format!(
                r"\def\p{{\begin{{array}}{{{}c}}{}\end{{array}}}}{}x{}{}",
                "|".repeat(160),
                r"\\".repeat(60),
                r"\begin{pmatrix}".repeat(29),
                r"\p".repeat(49),
                r"\end{pmatrix}".repeat(29)
            ),
        ),
        // 1.5 s: each is as high as the bracket.
        (
            "signs in the middle",
            format!(
                r"\def\p{{{}}}\def\q{{{}}}{}\left(\rule{{1em}}{{999em}}\q\right){}",
                r"\middle|".repeat(20),
                r"\p".repeat(115),
                r"\begin{cases}".repeat(30),
                r"\end{cases}".repeat(30)
            ),
        ),
        (
            "deep binomials",
            format!("{}x{}", r"\binom{".repeat(31), "}{x}".repeat(31)),
        ),
    ]
}

#[test]
fn hostile_tex_is_answered_within_the_budget() {
    for (name, tex) in hostile() {
        assert!(tex.len() <= MAX_TEX, "{name}: {} bytes", tex.len());
        let mut answer = None;
        let round = || {
            let (found, took) = thread_time::thread_time(|| formula_svg(&tex, true));
            answer = Some(found.map(|set| set.svg.len()));
            [took]
        };
        let took = in_turns::in_turns(1, round, |[took]| *took < BOUND);
        println!("{name}: {took:?}, {answer:?}");
        assert!(took.is_ok(), "{name}: {took:?} is over {BOUND:?}");
        assert_ne!(answer, Some(Err(NotDrawn::Unsupported)), "{name}");
    }
}
