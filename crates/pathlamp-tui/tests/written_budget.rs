//! Showing a large markdown file as it is written, and rendered again,
//! lays out the window only (markdown 6, markdown-as-written).
//!
//! The bounds are in times work on the same text that is measured in turns
//! with the switch, in the time of this thread on the CPU:
//!
//! * To the source view, from anywhere, and back at the top: the making of
//!   a document of a line block to a source line ([`Document::from_text`]).
//!   The switch makes one, once over the text; laying out or measuring all
//!   the lines is many times that.
//! * Back far down the file: the measuring of the blocks above the reader,
//!   which a view that is laid out anew does, as for a jump there. Laying
//!   the document out whole as well is over the bound.

mod written_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::hint::black_box;
use std::time::Duration;

use in_turns::in_turns;
use pathlamp_layout::{Glyphs, LayoutOptions, heights_pieces, pieces_with_tables};
use pathlamp_model::Document;
use pathlamp_term::ColorDepth;
use pathlamp_text::TextStore;
use serde_json::json;
use thread_time::thread_time;
use written_common::*;

/// The most a switch takes, in times the making of the line blocks. A trial
/// took 4 to 11 in a debug build on a busy machine; laying all the lines out
/// takes 45 or more (2026-12-26).
const BLOCKS: f64 = 15.0;

/// The most the switch back far down takes, in times the measuring of the
/// blocks above. The trial took 0.9 to 1.3, which is nearly all that
/// measuring; laying the document out as well adds 1.8 or more.
const ABOVE: f64 = 2.0;

/// Paragraphs, lists, tables and fences, with links, of 1 MB.
fn text() -> String {
    let mut text = String::new();
    let mut n = 0;
    while text.len() < 1_000_000 {
        text.push_str(&format!(
            "## Section {n}\n\nA paragraph with [a link](a.md) and **words** in it,\nover two lines na\u{ef}ve.\n\n\
             - item {n}\n- another one\n\n| a | b |\n|---|---|\n| {n} | x |\n\n```\ncode {n}\n```\n\n"
        ));
        n += 1;
    }
    text
}

fn switch(v: &mut Viewer, enabled: bool) -> Duration {
    let (answer, took) = thread_time(|| v.ok("view.format", json!({"enabled": enabled})));
    assert_eq!(answer["enabled"], enabled);
    took
}

#[test]
fn switching_a_large_file_lays_out_the_window_only() {
    let text = text();
    let options = [("nav.implicit_links", json!(false))];
    // A viewer keeps the view it does not show, so only its first switch
    // makes the line blocks: each round has a viewer of its own.
    let fresh = || {
        let mut v = viewer_in(ColorDepth::None, &[("doc.md", &text)], SIZE, &options);
        v.settle();
        v
    };
    let far_down = || {
        let mut v = fresh();
        v.ok("view.goto", json!({"target": "percent", "value": 60}));
        v
    };
    let store = TextStore::from_bytes(text.as_bytes());
    let making = || {
        let (made, took) = thread_time(|| Document::from_text("t.txt", store.clone()));
        black_box(made);
        took
    };
    let times = |took: Duration, of: Duration| took.as_secs_f64() / of.as_secs_f64();

    let top = in_turns(
        3,
        || {
            let mut v = fresh();
            [making(), switch(&mut v, false), switch(&mut v, true)]
        },
        |&[making, there, back]: &[Duration; 3]| {
            times(there, making) < BLOCKS && times(back, making) < BLOCKS
        },
    );
    println!("at the top, the line blocks, there and back: {top:.1?}");

    let mut v = far_down();
    let line = usize::try_from(v.line()).unwrap();
    let document = v
        .view
        .session_mut()
        .current_document()
        .unwrap()
        .into_owned();
    let blocks = &document.blocks;
    let above = blocks.partition_point(|block| block.source.start.line < line);
    assert!(above * 2 > blocks.len(), "the premise: far down");
    let options = LayoutOptions::default();
    let width = usize::from(SIZE.width);
    let table = pieces_with_tables(&document, width, &options, Glyphs::Unicode);
    assert_eq!(table.len(), blocks.len(), "a piece is a block");
    let measuring = || {
        let measure = || {
            heights_pieces(
                &document,
                &table,
                width,
                &options,
                Glyphs::Unicode,
                0..above,
            )
        };
        let (measured, took) = thread_time(measure);
        black_box(measured);
        took
    };
    let far = in_turns(
        2,
        || {
            let mut v = far_down();
            let there = switch(&mut v, false);
            [making(), measuring(), there, switch(&mut v, true)]
        },
        |&[making, measuring, there, back]: &[Duration; 4]| {
            times(there, making) < BLOCKS && times(back, measuring) < ABOVE
        },
    );
    println!("at 60 %, the line blocks, the blocks above, there and back: {far:.1?}");
    assert!(
        top.is_ok(),
        "over {BLOCKS} times the line blocks: {top:.1?}"
    );
    assert!(
        far.is_ok(),
        "over {BLOCKS} times the line blocks or {ABOVE} times the blocks above: {far:.1?}"
    );
}
