//! The document view on the virtual client: a document laid out by
//! `pathlamp-layout`, styled through the theme and degraded by `Caps`,
//! and `view.render` / `view.info` returning what is on screen.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::{Glyphs, LayoutOptions, render_plain};
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_theme::{Color, Style, Theme, Underline};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing, view};
use ratatui::backend::{Backend, TestBackend};
use serde_json::{Value, json};

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn fixture(name: &str) -> String {
    repo_root().join(name).to_str().unwrap().to_owned()
}

fn caps(color: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(color),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn size(width: u16, height: u16) -> Size {
    Size { width, height }
}

/// A loop on a virtual client of `size` showing `path`, first frame
/// drawn.
fn viewing(path: &str, size: Size, color: ColorDepth, glyphs: Glyphs) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(color)), size);
    event_loop.open(path, glyphs).unwrap();
    event_loop.draw().unwrap();
    event_loop
}

/// Dispatches `method` through the loop, as a client would.
fn call(event_loop: &mut EventLoop, method: &str) -> Value {
    dispatch(event_loop, method, json!({}))
}

/// Dispatches `method` with `params` through the loop.
fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    answer.try_recv().unwrap().unwrap()
}

/// The rows of document `view.render` returns: all but the breadcrumbs
/// bar on the first row (its text depends on where the checkout is) and
/// the status line on the last.
fn render(event_loop: &mut EventLoop) -> Vec<String> {
    let mut rows: Vec<String> =
        serde_json::from_value(call(event_loop, "view.render")["lines"].clone()).unwrap();
    rows.pop();
    rows.remove(0);
    rows
}

/// What `pathlamp render` prints for `path`: `doc.parse`, then
/// `render_plain`, the one function behind it.
fn plain(path: &str, width: usize, glyphs: Glyphs) -> Vec<String> {
    let mut session = Session::new();
    let parsed = session
        .dispatch("doc.parse", json!({ "path": path }))
        .unwrap();
    let document = serde_json::from_value(parsed["document"].clone()).unwrap();
    render_plain(&document, width, &LayoutOptions::default(), glyphs)
}

/// A file with `text` in a fresh temporary directory.
fn temp_file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-document-view-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

#[test]
fn view_render_of_the_blocks_fixture_matches_the_snapshot() {
    let path = fixture("fixtures/markdown/blocks.md");
    let mut event_loop = viewing(&path, size(40, 82), ColorDepth::Rgb, Glyphs::Unicode);
    insta::assert_snapshot!("blocks_40x80", render(&mut event_loop).join("\n"));
}

#[test]
fn view_render_equals_pathlamp_render_for_the_same_file_width_and_glyphs() {
    let files = [
        "fixtures/markdown/blocks.md",
        "fixtures/markdown/gfm.md",
        "fixtures/markdown/inlines.md",
        "fixtures/markdown/nested-lists.md",
        "prompt.md",
        "idea-review.md",
    ];
    for file in files {
        for width in [40, 80, 120] {
            for glyphs in [Glyphs::Unicode, Glyphs::Ascii] {
                let path = fixture(file);
                let expected = plain(&path, usize::from(width), glyphs);
                let height = u16::try_from(expected.len()).unwrap() + 2;
                let mut event_loop = viewing(&path, size(width, height), ColorDepth::Rgb, glyphs);
                let shown = render(&mut event_loop);
                assert_eq!(shown.len(), expected.len());
                for (shown, expected) in shown.iter().zip(&expected) {
                    if expected.chars().count() <= usize::from(width) {
                        assert_eq!(shown, expected, "{file} at {width} with {glyphs:?}");
                    } else {
                        // Wider than the screen (a table row, until the
                        // table layout of markdown milestone 3): cut at
                        // the right edge.
                        let cut: String = expected.chars().take(usize::from(width)).collect();
                        assert_eq!(shown, cut.trim_end_matches(' '), "{file} at {width}");
                    }
                }
            }
        }
    }
}

/// The style of the cell at `x`, `y` as the client draws it.
fn drawn(event_loop: &EventLoop, x: u16, y: u16) -> Style {
    event_loop.front_end().style_at(x, y).unwrap()
}

#[test]
fn headings_take_the_builtin_theme_styles() {
    let path = fixture("fixtures/markdown/blocks.md");
    let event_loop = viewing(&path, size(40, 21), ColorDepth::Rgb, Glyphs::Unicode);
    // Row 1 is `# ATX heading`: column 2 is heading text.
    assert_eq!(
        drawn(&event_loop, 2, 1),
        Style {
            fg: Some(Color::Cyan),
            bold: true,
            underline: Underline::Single,
            ..Style::default()
        }
    );
}

const ORANGE_H1: &str = r##"
[classes."heading.1"]
fg = "#fa820a"
bold = true
"##;

/// The blocks fixture under a theme with a true-colour H1, at `color`.
fn orange_heading(color: ColorDepth) -> EventLoop {
    let path = fixture("fixtures/markdown/blocks.md");
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(color)), size(40, 21));
    event_loop
        .view_mut()
        .set_theme(Theme::from_toml(ORANGE_H1).unwrap());
    event_loop.open(&path, Glyphs::Unicode).unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn a_true_colour_heading_is_drawn_in_true_colour_on_a_true_colour_terminal() {
    let event_loop = orange_heading(ColorDepth::Rgb);
    assert_eq!(
        drawn(&event_loop, 2, 1),
        Style {
            fg: Some(Color::Rgb(250, 130, 10)),
            bold: true,
            ..Style::default()
        }
    );
    let bytes = &event_loop.front_end().redraws()[0].bytes;
    assert!(contains(bytes, b"\x1b[1;38;2;250;130;10m"), "{bytes:?}");
}

#[test]
fn a_true_colour_heading_degrades_to_the_nearest_named_colour_on_16_colours() {
    let event_loop = orange_heading(ColorDepth::Ansi16);
    // `#fa820a` is nearest to yellow (pathlamp-term's worked example).
    assert_eq!(
        drawn(&event_loop, 2, 1),
        Style {
            fg: Some(Color::Yellow),
            bold: true,
            ..Style::default()
        }
    );
    let bytes = &event_loop.front_end().redraws()[0].bytes;
    assert!(!contains(bytes, b"38;2;"), "{bytes:?}");
    assert!(contains(bytes, b"\x1b[1;33m"), "{bytes:?}");
}

#[test]
fn a_fenced_code_block_is_framed_in_the_test_backend() {
    let (_tmp, path) = temp_file("fenced.md", "```rust\nfn main() {}\n```\n");
    let size = size(24, 6);
    let mut event_loop = viewing(
        path.to_str().unwrap(),
        size,
        ColorDepth::Rgb,
        Glyphs::Unicode,
    );
    let buffer = view::render(event_loop.view_mut(), size);
    // The rows of document: the bar and the status line have the path in
    // them.
    let mut backend = TestBackend::new(size.width, size.height - 2);
    let cells = buffer
        .content()
        .iter()
        .enumerate()
        .map(|(i, cell)| {
            let (x, y) = buffer.pos_of(i);
            (x, y, cell)
        })
        .filter(|&(_, y, _)| (1..size.height - 1).contains(&y))
        .map(|(x, y, cell)| (x, y - 1, cell));
    backend.draw(cells).unwrap();
    insta::assert_snapshot!("fenced_code_block", backend.to_string());
}

#[test]
fn resizing_the_width_re_wraps_the_document() {
    let path = fixture("prompt.md");
    let mut event_loop = viewing(&path, size(80, 22), ColorDepth::Rgb, Glyphs::Unicode);
    let wide = render(&mut event_loop);
    assert_eq!(wide, plain(&path, 80, Glyphs::Unicode)[..20]);
    event_loop
        .sender()
        .send(Event::Resize(size(40, 22)))
        .unwrap();
    event_loop.turn().unwrap();
    let narrow = render(&mut event_loop);
    assert_eq!(narrow, plain(&path, 40, Glyphs::Unicode)[..20]);
    assert_ne!(narrow, wide);
    assert!(narrow.iter().all(|line| line.chars().count() <= 40));
    assert!(event_loop.front_end().redraws().last().unwrap().full);
}

#[test]
fn a_literal_escape_byte_never_reaches_the_rendered_text_or_the_frame() {
    for file in [
        "fixtures/hostile/escape-sequences.txt",
        "fixtures/hostile/c1-controls.bin",
    ] {
        let mut event_loop = viewing(
            &fixture(file),
            size(80, 40),
            ColorDepth::Rgb,
            Glyphs::Unicode,
        );
        let lines = render(&mut event_loop);
        assert!(lines.iter().any(|line| !line.is_empty()), "{file}");
        for line in &lines {
            assert!(!line.chars().any(char::is_control), "{file}: {line:?}");
        }
        // Only pathlamp's own sequences are in the frame: cursor moves,
        // SGR and the clear, never the file's. The file's `ESC [ 31 m` is
        // known by the text before it: pathlamp draws the run it colours
        // red with the same SGR, after a cursor move and a reset.
        let bytes = &event_loop.front_end().redraws()[0].bytes;
        for forbidden in [
            &b"\x1b]"[..],
            b"\x1bP",
            b"\x1b\\",
            b"\x07",
            b"\x1b[10A",
            b"colour: \x1b[31m",
            b"\x1b[H",
            b"\xc2\x9b",
        ] {
            assert!(!contains(bytes, forbidden), "{file}: {forbidden:?}");
        }
    }
}

#[test]
fn view_info_reports_size_top_cursor_percent_and_panes() {
    let path = fixture("fixtures/markdown/blocks.md");
    let mut event_loop = viewing(&path, size(40, 10), ColorDepth::Rgb, Glyphs::Unicode);
    assert_eq!(
        call(&mut event_loop, "view.info"),
        json!({
            "size": {"cols": 40, "rows": 10},
            "top": 0,
            "cursor": 1,
            "hscroll": 0,
            "percent": 0,
            "document": {"cols": 40, "rows": 8},
            "panes": [],
            "format": {"kind": "markdown", "enabled": true, "formatted": true},
        })
    );
}

#[test]
fn view_info_percent_is_the_cursor_s_position_0_on_the_first_line_and_100_on_the_last() {
    let (_tmp, path) = temp_file("short.md", "# Short\n\nOne paragraph.\n");
    let mut event_loop = viewing(
        path.to_str().unwrap(),
        size(40, 10),
        ColorDepth::Rgb,
        Glyphs::Unicode,
    );
    assert_eq!(call(&mut event_loop, "view.info")["percent"], 0);
    let last = json!({"target": "bottom"});
    dispatch(&mut event_loop, "view.goto", last);
    assert_eq!(call(&mut event_loop, "view.info")["percent"], 100);
}

#[test]
fn view_info_without_a_client_is_1006() {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let error = session.dispatch("view.info", json!({})).unwrap_err();
    assert_eq!(error.code(), 1006);
    assert_eq!(error.kind(), "view.no_client");
}

#[test]
fn opening_a_missing_file_is_doc_parse_s_error() {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut event_loop = EventLoop::new(
        session,
        Client::new_virtual(caps(ColorDepth::Rgb)),
        size(10, 2),
    );
    let error = event_loop
        .open("no-such-file.md", Glyphs::Unicode)
        .unwrap_err();
    assert_eq!(error.code(), 1001);
}

#[test]
fn a_wide_character_is_rendered_once() {
    let (_tmp, path) = temp_file("wide.txt", "日本語 text\n");
    let mut event_loop = viewing(
        path.to_str().unwrap(),
        size(20, 3),
        ColorDepth::Rgb,
        Glyphs::Unicode,
    );
    assert_eq!(render(&mut event_loop), ["日本語 text"]);
}
