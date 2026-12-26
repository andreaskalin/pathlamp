//! Showing a large markdown file as it is written, and rendered again,
//! lays out the window only (markdown 6, markdown-as-written).
//!
//! The switch makes a document of a line block to a source line, once
//! over the text, and lays out what is on the screen. The bound is in
//! times the making of such a document of the same text
//! ([`Document::from_text`]), measured in turns with the switch, in the
//! time of this thread on the CPU: laying out or measuring all the lines
//! is many times that. The reader is at the top: far down a document that
//! is laid out anew the blocks above are measured, as for a jump there.

mod written_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::hint::black_box;
use std::time::Duration;

use in_turns::in_turns;
use pathlamp_model::Document;
use pathlamp_term::ColorDepth;
use pathlamp_text::TextStore;
use serde_json::json;
use thread_time::thread_time;
use written_common::*;

/// The most a switch takes, in times the making of the line blocks. A
/// trial took 3.6 there and 1.3 back in a debug build (1.0 s, 361 ms and
/// 282 ms on a busy machine, 2026-12-26), with the links put on the spans
/// and the document before dropped.
const BOUND: f64 = 8.0;

/// Paragraphs, lists, tables and fences, with links, of 10 MB.
fn text() -> String {
    let mut text = String::new();
    let mut n = 0;
    while text.len() < 10_000_000 {
        text.push_str(&format!(
            "## Section {n}\n\nA paragraph with [a link](a.md) and **words** in it,\nover two lines na\u{ef}ve.\n\n\
             - item {n}\n- another one\n\n| a | b |\n|---|---|\n| {n} | x |\n\n```\ncode {n}\n```\n\n"
        ));
        n += 1;
    }
    text
}

#[test]
fn switching_a_file_of_10_mb_lays_out_the_window_only() {
    let text = text();
    let options = [("nav.implicit_links", json!(false))];
    let mut v = viewer_in(ColorDepth::None, &[("doc.md", &text)], SIZE, &options);
    v.settle();
    let store = TextStore::from_bytes(text.as_bytes());
    let mut switch = |enabled: bool| {
        let (answer, took) = thread_time(|| v.ok("view.format", json!({"enabled": enabled})));
        assert_eq!(answer["enabled"], enabled);
        took
    };
    let round = || {
        let (made, making) = thread_time(|| Document::from_text("t.txt", store.clone()));
        black_box(made);
        [making, switch(false), switch(true)]
    };
    let within = |[making, there, back]: &[Duration; 3]| {
        let most = making.as_secs_f64() * BOUND;
        there.as_secs_f64() < most && back.as_secs_f64() < most
    };
    let fastest = in_turns(3, round, within);
    let (Ok([making, there, back]) | Err([making, there, back])) = fastest;
    println!("as written: {there:.1?}, rendered: {back:.1?}, the blocks alone: {making:.1?}");
    assert!(
        fastest.is_ok(),
        "as written {there:.1?}, rendered {back:.1?}, over {BOUND} times {making:.1?}"
    );
}
