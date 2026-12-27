//! Painting a screen of markdown as it is written costs what the screen
//! has, not what the file has (markdown 6, markdown-source-colours): far
//! down a file of 10 MB what it costs at the top, and in one enormous block
//! what it costs in a small one.
//!
//! What is timed is the drawing of a whole frame ([`render`]), which is all
//! on the test's thread, in that thread's time on the CPU; the two frames of
//! a bound have the same rows and are measured in turns.

mod source_colours_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::hint::black_box;
use std::time::Duration;

use in_turns::in_turns;
use pathlamp_term::ColorDepth;
use pathlamp_tui::view::render;
use pathlamp_tui::{Size, Viewing};
use serde_json::json;
use source_colours_common::*;
use thread_time::thread_time;

const SIZE: Size = Size {
    width: 80,
    height: 40,
};

/// The most a frame may take, in times the frame it is compared with.
const TIMES: f64 = 3.0;

/// How often a frame is drawn for one time.
const FRAMES: usize = 5;

/// A viewer on `text` as it is written, in colour.
fn open(text: &str) -> Viewer {
    let color = caps(ColorDepth::Rgb);
    let mut v = viewer_prepared(&[("doc.md", text)], color, SIZE, |session| {
        let set = json!({"name": "nav.implicit_links", "value": false});
        session.dispatch("config.set", set).unwrap();
    });
    v.write_out();
    v
}

fn frame(v: &mut Viewer) -> Duration {
    let view = v.view.view_mut();
    let ((), took) = thread_time(|| {
        for _ in 0..FRAMES {
            black_box(render(view, SIZE));
        }
    });
    took
}

fn times(took: Duration, of: Duration) -> f64 {
    took.as_secs_f64() / of.as_secs_f64()
}

/// The premise of a bound: text of each of `classes` is on the screen.
#[track_caller]
fn assert_shows(v: &Viewer, classes: &[&str]) {
    let rows = v.grid();
    for class in classes {
        let look = look("dark", class);
        let shown = rows[1..rows.len() - 1].iter().flatten();
        assert!(shown.into_iter().any(|style| *style == look), "no {class}");
    }
}

fn section(n: usize) -> String {
    format!(
        "## Section {n:06}\n\nA paragraph with [a link](a.md) and **words** in it,\n\
         *over two* lines and `code`.\n\n- item {n:06}\n- **another** one\n\n\
         | a | b |\n|---|---|\n| *c* | x |\n\n```nolang\ncode {n:06}\n```\n\n<p>\n\n"
    )
}

#[test]
fn a_screen_far_down_a_file_of_10_mb_costs_what_it_costs_at_the_top() {
    let one = section(0).len();
    let count = 10_000_000 / one + 1;
    let text: String = (0..count).map(section).collect();
    let mut v = open(&text);
    let lines = section(0).lines().count();
    // The same rows of a section at the top of each screen.
    let mut at = |section: usize| {
        v.ok(
            "view.goto",
            json!({"target": "line", "value": section * lines + 1}),
        );
        v.ok("view.scroll", json!({"unit": "line", "count": 60}));
        v.ok("view.scroll", json!({"unit": "line", "count": -30}));
        assert_shows(
            &v,
            &[
                "heading.2",
                "strong",
                "emphasis",
                "code.block",
                "html.block",
            ],
        );
        frame(&mut v)
    };
    let far = count * 9 / 10;
    let took = in_turns(
        2,
        || [at(0), at(far)],
        |&[top, far]: &[Duration; 2]| times(far, top) < TIMES,
    );
    println!("{FRAMES} frames at the top and at 90 % of 10 MB: {took:.1?}");
    assert!(took.is_ok(), "over {TIMES} times the top: {took:.1?}");
}

/// The frame at the end of the file `large` against the one at the end of
/// `small`, which have the same rows there, with `class` on them.
fn assert_costs_the_same(what: &str, class: &str, large: &str, small: &str) {
    let [mut large, mut small] = [large, small].map(|text| {
        let mut v = open(text);
        v.ok("view.goto", json!({"target": "bottom"}));
        assert_shows(&v, &[class]);
        v
    });
    let body = |v: &mut Viewer| {
        let rows = v.screen();
        rows[1..rows.len() - 1].to_vec()
    };
    assert_eq!(body(&mut large), body(&mut small), "the premise");
    let took = in_turns(
        2,
        || [frame(&mut small), frame(&mut large)],
        |&[small, large]: &[Duration; 2]| times(large, small) < TIMES,
    );
    println!("{FRAMES} frames of a small {what} and an enormous one: {took:.1?}");
    assert!(took.is_ok(), "{what}, over {TIMES} times: {took:.1?}");
}

/// The end of one enormous block is painted without a walk over the block.
#[test]
fn a_screen_of_an_enormous_block_costs_what_it_costs_in_a_small_one() {
    let shapes: [(&str, &str, &str, &str, &str); 6] = [
        ("list", "strong", "", "- item with **words** in it\n", ""),
        (
            "quote",
            "emphasis",
            "",
            "> a line with *words* in it\n>\n",
            "",
        ),
        (
            "paragraph",
            "strong",
            "",
            "a line with **words** in it\n",
            "",
        ),
        (
            "table",
            "emphasis",
            "| a | b |\n|---|---|\n",
            "| c | *d* |\n",
            "",
        ),
        (
            "fence",
            "code.block",
            "```nolang\n",
            "let code = 1;\n",
            "```\n",
        ),
        (
            "block of html",
            "html.block",
            "<div>\n",
            "<p>words</p>\n",
            "</div>\n",
        ),
    ];
    for (what, class, before, line, after) in shapes {
        let text = |bytes: usize| {
            let lines = line.repeat(bytes / line.len());
            format!("{before}{lines}{after}")
        };
        assert_costs_the_same(what, class, &text(1_000_000), &text(4_000));
    }
}
