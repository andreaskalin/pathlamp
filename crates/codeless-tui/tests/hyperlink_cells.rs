//! Which cells of the rendered screen belong to a link
//! (`view::render_screen`): exactly those that show the link's text,
//! wherever the text is drawn. Under the breadcrumbs bar, beside a pane,
//! scrolled sideways with a frozen first column, and on the cursor's
//! row. The tests give each link a text in characters nothing else in
//! the document rows uses, and compare the two sets of cells.
//!
//! Also here, because the same code moves the cells and their links: a
//! wide character cut by an edge of a sideways-scrolled line is blank,
//! and a screen too low for the document still renders.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::view::{render, render_screen};
use codeless_tui::{Client, Event, EventLoop, Screen, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 40,
    height: 12,
};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            osc8: Some(true),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing(name: &str, text: &str) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    // No digit and no upper-case letter in the path: the breadcrumbs
    // and status rows are left out of the comparisons anyway.
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "codeless-tui-hyperlink-cells-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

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
    answer.recv().unwrap().unwrap()
}

fn screen(event_loop: &mut EventLoop) -> Screen {
    render_screen(event_loop.view_mut(), SIZE)
}

/// Cells, as `(x, y)`.
type Cells = Vec<(u16, u16)>;

/// The cells of the document rows (all but the first and the last) for
/// which `wanted` holds, as `(x, y)` in row order.
fn cells(screen: &Screen, wanted: impl Fn(&Screen, u16, u16) -> bool) -> Cells {
    let mut found = Vec::new();
    for y in 1..SIZE.height - 1 {
        for x in 0..SIZE.width {
            if wanted(screen, x, y) {
                found.push((x, y));
            }
        }
    }
    found
}

fn symbol(screen: &Screen, x: u16, y: u16) -> char {
    screen.buffer[(x, y)].symbol().chars().next().unwrap_or(' ')
}

/// The cells showing a digit, and those showing an upper-case letter.
fn shown(screen: &Screen) -> (Cells, Cells) {
    (
        cells(screen, |s, x, y| symbol(s, x, y).is_ascii_digit()),
        cells(screen, |s, x, y| symbol(s, x, y).is_ascii_uppercase()),
    )
}

fn linked(screen: &Screen, uri: &str) -> Cells {
    cells(screen, |s, x, y| s.link_at(x, y) == Some(uri))
}

const DIGITS: &str = "https://example.com/digits";
const UPPER: &str = "https://example.com/upper";

/// The digits are one link's text and the upper-case letters another's:
/// each link has exactly the cells that show its text, and no other
/// cell has a link.
fn assert_links_are_on_their_text(screen: &Screen) {
    let (digits, upper) = shown(screen);
    assert_eq!(linked(screen, DIGITS), digits);
    assert_eq!(linked(screen, UPPER), upper);
    let any = cells(screen, |s, x, y| s.link_at(x, y).is_some());
    assert_eq!(any.len(), digits.len() + upper.len());
    for x in 0..SIZE.width {
        assert_eq!(screen.link_at(x, 0), None, "the breadcrumbs bar");
        assert_eq!(screen.link_at(x, SIZE.height - 1), None, "the status line");
    }
}

const PROSE: &str = "\
plain words then [0123456789](https://example.com/digits) and more

second paragraph with [ABCDEFG](https://example.com/upper) in it
";

#[test]
fn a_link_is_on_the_row_and_the_columns_its_text_is_drawn_on() {
    let mut view = viewing("doc.md", PROSE);
    let screen = screen(&mut view);
    assert_links_are_on_their_text(&screen);
    let (digits, upper) = shown(&screen);
    // Under the breadcrumbs bar: the first paragraph starts on row 1.
    assert_eq!(digits.len(), 10);
    assert!(digits.iter().all(|&(_, y)| y == 1 || y == 2), "{digits:?}");
    assert_eq!(upper.len(), 7);
}

#[test]
fn a_link_stays_on_its_text_when_the_cursor_and_the_top_line_move() {
    let mut view = viewing("doc.md", &format!("first\n\nsecond\n\n{PROSE}"));
    assert_links_are_on_their_text(&screen(&mut view));
    dispatch(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 3}),
    );
    let scrolled = screen(&mut view);
    assert_links_are_on_their_text(&scrolled);
    assert_eq!(shown(&scrolled).0.len(), 10);
}

/// The column at which `word` starts on a document row.
fn column_of(screen: &Screen, word: &str) -> usize {
    (1..SIZE.height - 1)
        .find_map(|y| {
            let row: String = (0..SIZE.width).map(|x| symbol(screen, x, y)).collect();
            row.find(word)
        })
        .unwrap_or_else(|| panic!("{word} is on no row"))
}

#[test]
fn a_link_is_on_its_text_beside_an_open_pane() {
    let mut view = viewing("doc.md", &format!("# heading\n\n{PROSE}"));
    assert_eq!(column_of(&screen(&mut view), "plain"), 0);
    dispatch(&mut view, "pane.toggle", json!({"name": "toc"}));
    let beside = screen(&mut view);
    // The document area no longer starts at column 0.
    assert!(column_of(&beside, "plain") > 0);
    assert_links_are_on_their_text(&beside);
    assert_eq!(shown(&beside).0.len(), 10);
}

/// A table too wide for 40 columns, with a link in its frozen first
/// column and one in its second.
const TABLE: &str = "\
| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| [ROWLINKABCD](https://example.com/upper) | [0123456789](https://example.com/digits) | cc-ccccccccccc | dd-ddddddddddd | ee-eeeeeeeeeee |
| rowb-aaaaaaa | bb-bbbbbbbbbbb | cc-ccccccccccc | dd-ddddddddddd | ee-eeeeeeeeeee |
";

#[test]
fn scrolled_sideways_a_link_is_on_the_cells_that_show_its_text() {
    let mut view = viewing("table.md", TABLE);
    let unscrolled = screen(&mut view);
    assert_links_are_on_their_text(&unscrolled);
    let (digits, upper) = shown(&unscrolled);
    assert_eq!((digits.len(), upper.len()), (10, 11));
    let mut partly = false;
    for count in 1..=30 {
        dispatch(&mut view, "view.hscroll", json!({"offset": count}));
        let scrolled = screen(&mut view);
        assert_links_are_on_their_text(&scrolled);
        let (moved, frozen) = shown(&scrolled);
        // The first column stays where it is, link and all.
        assert_eq!(frozen, upper, "at {count}");
        // The second scrolls under it, a column at a time.
        if let Some(&(x, _)) = moved.last() {
            assert_eq!(x + count, digits[9].0, "at {count}");
        }
        partly |= (1..10).contains(&moved.len());
    }
    assert!(
        partly,
        "the link is cut by the frozen column at some offset"
    );
    assert!(shown(&screen(&mut view)).0.is_empty(), "and scrolls out");
}

/// A line of 100 columns: `ab`, a wide character on columns 2 and 3,
/// 36 `x`, a wide character on columns 40 and 41, and `y` to the end.
fn wide_line() -> String {
    format!("ab\u{65e5}{}\u{65e5}{}", "x".repeat(36), "y".repeat(58))
}

fn row_symbols(view: &mut EventLoop) -> Vec<String> {
    let buffer = render(view.view_mut(), SIZE);
    (0..SIZE.width)
        .map(|x| buffer[(x, 1)].symbol().to_owned())
        .collect()
}

#[test]
fn a_wide_character_cut_by_the_left_edge_of_a_scrolled_line_is_blank() {
    let mut view = viewing("long.txt", &format!("{}\n", wide_line()));
    dispatch(&mut view, "view.hscroll", json!({"offset": 3}));
    let row = row_symbols(&mut view);
    assert_eq!(row[0], " ", "{row:?}");
    assert_eq!(row[1], "x");
    // The other wide character is whole, in the middle of the row.
    assert_eq!(row[37], "\u{65e5}", "{row:?}");
    assert_eq!(row[39], "y");
}

#[test]
fn a_wide_character_cut_by_the_right_edge_of_a_scrolled_line_is_blank() {
    let mut view = viewing("long.txt", &format!("{}\n", wide_line()));
    dispatch(&mut view, "view.hscroll", json!({"offset": 1}));
    let row = row_symbols(&mut view);
    assert_eq!(row[0], "b");
    assert_eq!(row[1], "\u{65e5}", "{row:?}");
    assert_eq!(row[38], "x");
    assert_eq!(row[39], " ", "{row:?}");
}

#[test]
fn a_wide_character_at_either_edge_of_a_scrolled_line_is_whole() {
    let mut view = viewing("long.txt", &format!("{}\n", wide_line()));
    dispatch(&mut view, "view.hscroll", json!({"offset": 2}));
    let row = row_symbols(&mut view);
    assert_eq!(row[0], "\u{65e5}", "{row:?}");
    assert_eq!(row[2], "x");
    assert_eq!(row[38], "\u{65e5}", "{row:?}");
}

#[test]
fn a_screen_of_one_row_or_none_renders_without_a_document_row() {
    let mut view = viewing("doc.md", PROSE);
    let one = render_screen(
        view.view_mut(),
        Size {
            width: 40,
            height: 1,
        },
    );
    assert_eq!(one.buffer.area.height, 1);
    assert!((0..40).all(|x| one.link_at(x, 0).is_none()));
    let none = render_screen(
        view.view_mut(),
        Size {
            width: 40,
            height: 0,
        },
    );
    assert!(none.buffer.content.is_empty());
}
