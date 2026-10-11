//! The cells of a link's text are underlined whatever is inside the
//! link, at every colour depth (underline carries the link where there
//! is no colour), over every wrapped row and joined soft break; no
//! other cell is underlined. Links are told apart by their hyperlink.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::view::{render_screen, text_lines};
use codeless_tui::{Client, EventLoop, Screen, Size, Viewing};
use ratatui::style::Modifier;

const SIZE: Size = Size {
    width: 30,
    height: 12,
};

const DEPTHS: [ColorDepth; 4] = [
    ColorDepth::None,
    ColorDepth::Ansi16,
    ColorDepth::Ansi256,
    ColorDepth::Rgb,
];

fn caps(depth: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(depth),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            osc8: Some(true),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn screen(text: &str, depth: ColorDepth) -> Screen {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "codeless-tui-link-styles-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(depth)), SIZE);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    render_screen(event_loop.view_mut(), SIZE)
}

/// The document rows' cells: `(linked, underlined, symbol)`.
fn cells(screen: &Screen) -> Vec<(bool, bool, String)> {
    let mut found = Vec::new();
    for y in 1..SIZE.height - 1 {
        for x in 0..SIZE.width {
            let cell = &screen.buffer[(x, y)];
            found.push((
                screen.link_at(x, y).is_some(),
                cell.modifier.contains(Modifier::UNDERLINED),
                cell.symbol().to_owned(),
            ));
        }
    }
    found
}

fn assert_underline_is_the_link(screen: &Screen, context: &str) {
    let cells = cells(screen);
    assert!(cells.iter().any(|c| c.0), "{context}: no link cell");
    for (linked, underlined, symbol) in cells {
        assert_eq!(linked, underlined, "{context}: cell {symbol:?}");
    }
}

const FIXTURES: [&str; 6] = [
    "A [plain](a.md) and [**bold**](b.md) and **[inner](c.md)** and [`code`](d.md) and [*em*](e.md) and ~~[struck](s.md)~~.\n",
    "[plain](a.md)\n",
    "**[inner](c.md)**\n",
    "[`code`](d.md)\n",
    "*[ital](i.md)* and <https://example.com/x>\n",
    "[**bold**](b.md)\n",
];

#[test]
fn every_links_cells_are_underlined_at_every_depth() {
    for depth in DEPTHS {
        for text in FIXTURES {
            assert_underline_is_the_link(&screen(text, depth), &format!("{depth:?} {text:?}"));
        }
    }
}

#[test]
fn a_link_that_wraps_is_underlined_on_both_rows() {
    let text = "[**one two three four five six seven eight nine ten**](a.md) end\n";
    for depth in DEPTHS {
        let screen = screen(text, depth);
        assert_underline_is_the_link(&screen, &format!("{depth:?}"));
        let rows: Vec<_> = (1..SIZE.height - 1)
            .filter(|&y| (0..SIZE.width).any(|x| screen.link_at(x, y).is_some()))
            .collect();
        assert!(rows.len() >= 2, "{rows:?}");
    }
}

#[test]
fn a_soft_break_joined_inside_a_link_is_underlined() {
    let text = "[*first line\nsecond line*](a.md) after\n";
    let screen = screen(text, ColorDepth::Rgb);
    assert_underline_is_the_link(&screen, "soft break");
    let rows = text_lines(&screen.buffer);
    assert!(
        rows.iter().any(|r| r.contains("first line second")),
        "{rows:?}"
    );
}

#[test]
fn the_text_drawn_is_the_text_of_the_document() {
    let screen = screen(FIXTURES[0], ColorDepth::Rgb);
    let rows = text_lines(&screen.buffer);
    let text: Vec<_> = rows[1..rows.len() - 1]
        .iter()
        .map(|r| r.trim_end())
        .filter(|r| !r.is_empty())
        .collect();
    assert_eq!(
        text,
        ["A plain and bold and inner and", "code and em and struck."]
    );
}

mod property {
    use super::*;
    use proptest::prelude::*;

    /// Inline markdown with links in it; no heading (underlined by
    /// its own class), image or footnote (a link id without a place).
    fn markdown() -> impl Strategy<Value = String> {
        let piece = prop_oneof![
            4 => "[a-z]{1,5}".boxed(),
            3 => Just(" ".to_string()).boxed(),
            2 => Just("*".to_string()).boxed(),
            2 => Just("**".to_string()).boxed(),
            2 => Just("~~".to_string()).boxed(),
            2 => Just("`".to_string()).boxed(),
            3 => Just("[".to_string()).boxed(),
            3 => Just("](a.md)".to_string()).boxed(),
            1 => Just("<https://example.com>".to_string()).boxed(),
            1 => Just("> ".to_string()).boxed(),
            1 => Just("- ".to_string()).boxed(),
            2 => Just("\n".to_string()).boxed(),
            1 => Just("\n\n".to_string()).boxed(),
        ];
        prop::collection::vec(piece, 0..30).prop_map(|v| v.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// Every cell of a link is underlined and no other cell is.
        #[test]
        fn a_linked_cell_is_underlined_and_no_other(md in markdown(), depth in 0..DEPTHS.len()) {
            let screen = screen(&md, DEPTHS[depth]);
            for (linked, underlined, symbol) in cells(&screen) {
                prop_assert_eq!(linked, underlined, "cell {:?} of {:?}", symbol, md);
            }
        }
    }
}
