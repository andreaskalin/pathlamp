//! Coloured input on the virtual client (P58): the cells of a span
//! drawn in the span's style merged over its class's, degraded by the
//! caps; the escape sequences of the file nowhere, neither in
//! `view.render` nor in the bytes a terminal would be sent.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_theme::{Color, Style, Underline};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

const GIT_DIFF: &[u8] = include_bytes!("../../../fixtures/ansi/git-diff.txt");

fn caps(depth: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(depth),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A loop on a virtual client with `depth` showing a file `name` that
/// holds `bytes`; its first frame is drawn.
fn viewing(name: &str, bytes: &[u8], depth: ColorDepth) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "codeless-tui-ansi-input-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(depth)), SIZE);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

/// Dispatches `method` through the loop, as a client would.
fn call(event_loop: &mut EventLoop, method: &str) -> Value {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params: json!({}),
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    answer.try_recv().unwrap().unwrap()
}

/// Every row `view.render` returns, the bar and the status line
/// included.
fn rows(event_loop: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(call(event_loop, "view.render")["lines"].clone()).unwrap()
}

/// The cell where `needle` starts on screen (it is ASCII, and so is
/// what is before it on its row).
fn find(event_loop: &mut EventLoop, needle: &str) -> (u16, u16) {
    let rows = rows(event_loop);
    for (y, row) in rows.iter().enumerate() {
        if let Some(at) = row.find(needle) {
            let x = row[..at].chars().count();
            return (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
        }
    }
    panic!("{needle:?} is not on screen: {rows:#?}");
}

/// The drawn style of each cell of `needle`.
fn styles_of(event_loop: &mut EventLoop, needle: &str) -> Vec<Style> {
    let (x, y) = find(event_loop, needle);
    let width = u16::try_from(needle.chars().count()).unwrap();
    (x..x + width)
        .map(|x| event_loop.front_end().style_at(x, y).unwrap())
        .collect()
}

fn all(styles: &[Style], what: impl Fn(&Style) -> bool) -> bool {
    !styles.is_empty() && styles.iter().all(what)
}

// Criterion 1: the colours reach the cells.

#[test]
fn the_git_diff_is_drawn_in_gits_colours() {
    let mut event_loop = viewing("diff.txt", GIT_DIFF, ColorDepth::Rgb);
    let removed = styles_of(&mut event_loop, "-fn greet() {");
    assert!(all(&removed, |s| s.fg == Some(Color::Red)), "{removed:?}");
    let added = styles_of(&mut event_loop, "+fn greet(name: &str) {");
    assert!(all(&added, |s| s.fg == Some(Color::Green)), "{added:?}");
    let hunk = styles_of(&mut event_loop, "@@ -1,7 +1,7 @@");
    assert!(all(&hunk, |s| s.fg == Some(Color::Cyan)), "{hunk:?}");
    let header = styles_of(&mut event_loop, "diff --git a/greet.rs");
    assert!(all(&header, |s| s.bold && s.fg.is_none()), "{header:?}");
    let context = styles_of(&mut event_loop, " fn main() {");
    assert!(
        all(&context, |s| *s == Style::default()),
        "a context line is plain: {context:?}"
    );
}

#[test]
fn an_indexed_and_a_true_colour_are_drawn_as_they_are_on_a_true_colour_terminal() {
    let mut event_loop = viewing(
        "colours.log",
        b"\x1b[38;5;208morange\x1b[0m and \x1b[1;38;2;250;130;10mtrue\x1b[0m\n",
        ColorDepth::Rgb,
    );
    let orange = styles_of(&mut event_loop, "orange");
    assert!(
        all(&orange, |s| s.fg == Some(Color::Indexed(208))),
        "{orange:?}"
    );
    let true_colour = styles_of(&mut event_loop, "true");
    assert!(
        all(&true_colour, |s| s.fg == Some(Color::Rgb(250, 130, 10))
            && s.bold),
        "{true_colour:?}"
    );
}

#[test]
fn a_true_colour_is_degraded_on_sixteen_colours() {
    let mut event_loop = viewing(
        "colours.log",
        b"\x1b[38;2;250;130;10mtrue\x1b[0m\n",
        ColorDepth::Ansi16,
    );
    // `#fa820a` is nearest to yellow (codeless-term's worked example).
    let true_colour = styles_of(&mut event_loop, "true");
    assert!(
        all(&true_colour, |s| s.fg == Some(Color::Yellow)),
        "{true_colour:?}"
    );
}

#[test]
fn the_screen_shows_the_text_without_the_sequences() {
    let mut event_loop = viewing("diff.txt", GIT_DIFF, ColorDepth::Rgb);
    let rows = rows(&mut event_loop);
    assert!(rows.iter().any(|r| r == "-fn greet() {"), "{rows:#?}");
    assert!(
        rows.iter().all(|r| !r.contains("^[")),
        "no sequence shows: {rows:#?}"
    );
}

#[test]
fn underline_and_attributes_of_the_input_are_drawn() {
    let mut event_loop = viewing(
        "man.txt",
        b"\x1b[1mNAME\x1b[0m\n  \x1b[4mfile\x1b[24m and \x1b[3mitalic\x1b[0m\n",
        ColorDepth::Rgb,
    );
    let name = styles_of(&mut event_loop, "NAME");
    assert!(all(&name, |s| s.bold), "{name:?}");
    let file = styles_of(&mut event_loop, "file");
    assert!(all(&file, |s| s.underline != Underline::None), "{file:?}");
    let italic = styles_of(&mut event_loop, "italic");
    assert!(all(&italic, |s| s.italic), "{italic:?}");
}
