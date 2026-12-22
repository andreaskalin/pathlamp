//! Coloured input on the virtual client (P58): the cells of a span
//! drawn in the span's style merged over its class's, degraded by the
//! caps; the escape sequences of the file nowhere, neither in
//! `view.render` nor in the bytes a terminal would be sent.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_theme::{Color, Style, Underline};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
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
fn viewing(name: &str, bytes: &[u8], depth: ColorDepth) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-ansi-input-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(depth)), SIZE);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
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

/// The cell where `needle` starts in the document's rows (it is ASCII,
/// and so is what is before it on its row). Not the breadcrumbs and the
/// status line: they show the temporary directory, whose random name may
/// hold a short needle such as `ok`.
fn find(event_loop: &mut EventLoop, needle: &str) -> (u16, u16) {
    let rows = rows(event_loop);
    for (y, row) in rows.iter().enumerate().take(rows.len() - 1).skip(1) {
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
    let (mut event_loop, _tmp) = viewing("diff.txt", GIT_DIFF, ColorDepth::Rgb);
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
    let (mut event_loop, _tmp) = viewing(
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
    let (mut event_loop, _tmp) = viewing(
        "colours.log",
        b"\x1b[38;2;250;130;10mtrue\x1b[0m\n",
        ColorDepth::Ansi16,
    );
    // `#fa820a` is nearest to yellow (pathlamp-term's worked example).
    let true_colour = styles_of(&mut event_loop, "true");
    assert!(
        all(&true_colour, |s| s.fg == Some(Color::Yellow)),
        "{true_colour:?}"
    );
}

#[test]
fn the_screen_shows_the_text_without_the_sequences() {
    let (mut event_loop, _tmp) = viewing("diff.txt", GIT_DIFF, ColorDepth::Rgb);
    let rows = rows(&mut event_loop);
    assert!(rows.iter().any(|r| r == "-fn greet() {"), "{rows:#?}");
    assert!(
        rows.iter().all(|r| !r.contains("^[")),
        "no sequence shows: {rows:#?}"
    );
}

#[test]
fn underline_and_attributes_of_the_input_are_drawn() {
    let (mut event_loop, _tmp) = viewing(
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

// Criterion 2: sequences other than SGR leave nothing.

/// Coloured output with every kind of sequence that is not SGR in it,
/// each between two letters: CSI (erase, cursor position, a private
/// mode, one with an intermediate byte), OSC 0, 52 and 8 ended by BEL
/// or `ESC \`, DCS, APC, PM, SOS, and the two-byte escapes `ESC 7`,
/// `ESC 8` and `ESC c`.
const NON_SGR: &[u8] = b"\x1b[1mstart\x1b[0m a\x1b[2Jb\x1b[10;20Hc\x1b[?25ld\
    \x1b]0;evil title\x07e\x1b]52;c;ZXZpbA==\x1b\\f\x1b]8;;http://evil.example/\x1b\\g\
    \x1bPq#0;2;0;0;0\x1b\\h\x1b_apc payload\x1b\\i\x1b^pm payload\x1b\\j\
    \x1bXsos payload\x1b\\k\x1b7l\x1b8m\x1bcn\x1b[2 qo\n";

/// What only the file's sequences hold.
const PAYLOADS: [&[u8]; 6] = [
    b"evil title",
    b"ZXZpbA==",
    b"evil.example",
    b"q#0;2;0;0;0",
    b"payload",
    b"^[",
];

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn view_render_shows_the_text_and_nothing_of_the_other_sequences() {
    for depth in [ColorDepth::None, ColorDepth::Ansi16, ColorDepth::Rgb] {
        let (mut event_loop, _tmp) = viewing("progress.log", NON_SGR, depth);
        let rows = rows(&mut event_loop);
        assert_eq!(rows[1], "start abcdefghijklmno", "{depth:?}: {rows:#?}");
        for payload in PAYLOADS {
            assert!(
                rows.iter().all(|r| !contains(r.as_bytes(), payload)),
                "{depth:?}: {:?} shows: {rows:#?}",
                String::from_utf8_lossy(payload)
            );
        }
    }
}

#[test]
fn the_bytes_a_terminal_is_sent_hold_only_the_clients_own_sequences() {
    for depth in [ColorDepth::None, ColorDepth::Ansi16, ColorDepth::Rgb] {
        let (event_loop, _tmp) = viewing("progress.log", NON_SGR, depth);
        let redraws = event_loop.front_end().redraws();
        assert!(!redraws.is_empty());
        for redraw in redraws {
            let bytes = &redraw.bytes;
            for payload in PAYLOADS {
                assert!(
                    !contains(bytes, payload),
                    "{depth:?}: {:?} sent",
                    String::from_utf8_lossy(payload)
                );
            }
            // Without hyperlinks the client writes CSI sequences only.
            for (i, _) in bytes.iter().enumerate().filter(|(_, b)| **b == 0x1b) {
                assert_eq!(
                    bytes.get(i + 1),
                    Some(&b'['),
                    "{depth:?}: an escape that is not CSI at {i}: {:?}",
                    String::from_utf8_lossy(&bytes[i..bytes.len().min(i + 16)])
                );
            }
        }
    }
}

// Criterion 4: a cut sequence does not stop the rest from showing.

#[test]
fn cut_sequences_do_not_stop_the_rest_from_showing() {
    let (mut event_loop, _tmp) = viewing(
        "cut.log",
        b"\x1b[32mok\x1b[31\nnext line\x1b\n\x1b[1mlast\x1b[",
        ColorDepth::Rgb,
    );
    let rows = rows(&mut event_loop);
    assert_eq!(rows[1..4], ["ok", "next line", "last"], "{rows:#?}");
    let ok = styles_of(&mut event_loop, "ok");
    assert!(all(&ok, |s| s.fg == Some(Color::Green)), "{ok:?}");
    let last = styles_of(&mut event_loop, "last");
    assert!(all(&last, |s| s.bold), "{last:?}");
}

// Criterion 5, in the viewer: without colour the input's attributes stay.

#[test]
fn without_colour_the_inputs_bold_and_underline_stay() {
    let (mut event_loop, _tmp) = viewing(
        "man.txt",
        b"\x1b[1;31mNAME\x1b[0m\n  \x1b[4;32mfile\x1b[0m\n",
        ColorDepth::None,
    );
    let name = styles_of(&mut event_loop, "NAME");
    assert!(all(&name, |s| s.bold && s.fg.is_none()), "{name:?}");
    let file = styles_of(&mut event_loop, "file");
    assert!(
        all(&file, |s| s.underline != Underline::None && s.fg.is_none()),
        "{file:?}"
    );
}
