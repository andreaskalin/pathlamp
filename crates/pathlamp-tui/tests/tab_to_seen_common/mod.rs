//! Shared by the tests of `tab` on links beside the screen
//! (tab-selects-what-is-seen, release 5): tables and lists wider than the
//! screen, and what is drawn as selected.
//!
//! A selected link is drawn reversed. The breadcrumbs bar and the status
//! line are reversed too and are left out.

#![allow(dead_code)]

use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use ratatui::style::Modifier;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::less_links_common::{SIZE, less, ok, opened};

/// A cell of a table.
#[derive(Clone, Debug)]
pub enum Cell {
    /// A link of so many columns.
    Link(usize),
    /// Text of so many columns.
    Text(usize),
}

/// The address of the `n`th link of a table, from 0.
pub fn url(n: usize) -> String {
    format!("https://e.test/{n}")
}

/// The first character of the `n`th link of a table, which no other
/// link and no text has.
pub fn first(n: usize) -> char {
    char::from(b'A' + u8::try_from(n).unwrap())
}

/// Markdown of a table of `rows`, which are of one length.
pub fn table_text(rows: &[Vec<Cell>]) -> String {
    let columns = rows[0].len();
    let mut text = format!("|{}\n|{}\n", " h |".repeat(columns), "---|".repeat(columns));
    let mut links = 0;
    for row in rows {
        text.push('|');
        for cell in row {
            let cell = match *cell {
                Cell::Link(width) => {
                    links += 1;
                    let n = links - 1;
                    format!("[{}{}]({})", first(n), "x".repeat(width - 1), url(n))
                }
                Cell::Text(width) => "w".repeat(width),
            };
            text.push_str(&format!(" {cell} |"));
        }
        text.push('\n');
    }
    text
}

/// A viewer in the less profile on `text`, a table first, which is laid
/// out at its full width.
pub fn unwrapped(text: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = less(text);
    let wraps = ok(&mut view, "view.wrap", json!({ "enabled": false }));
    assert_eq!(wraps["kind"], "table", "premise");
    (view, tmp)
}

/// A list of results, in the less profile, of two lines: `x Alpha`, of
/// 160 columns, and `x Bravo`, of 45, which a view scrolled past them has
/// left of the screen. A line that fits the screen never moves.
pub fn results() -> (EventLoop, TempDir) {
    let (long, short) = ("w".repeat(152), "v".repeat(37));
    let text = format!("x Alpha {long}\nx Bravo {short}\n");
    let (mut view, tmp) = opened("lines.txt", &text, "less");
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": "x", "mode": "regex" }),
    );
    (view, tmp)
}

pub fn next(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({ "target": "link", "direction": "next" }),
    );
}

pub fn prev(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({ "target": "link", "direction": "prev" }),
    );
}

pub fn info(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))
}

pub fn hscroll(view: &mut EventLoop) -> u64 {
    info(view)["hscroll"].as_u64().unwrap()
}

pub fn sideways(view: &mut EventLoop, offset: u64) -> u64 {
    ok(view, "view.hscroll", json!({ "offset": offset }))["offset"]
        .as_u64()
        .unwrap()
}

/// What the document's rows draw as selected: the text of the reversed
/// cells, and the addresses of the links they are of, each once.
pub fn selected(view: &mut EventLoop) -> (String, Vec<String>) {
    let screen = render_screen(view.view_mut(), SIZE);
    let (mut text, mut links) = (String::new(), Vec::<String>::new());
    for y in 1..SIZE.height - 1 {
        for x in 0..SIZE.width {
            let cell = &screen.buffer[(x, y)];
            if !cell.modifier.contains(Modifier::REVERSED) {
                continue;
            }
            text.push_str(cell.symbol());
            if let Some(link) = screen.link_at(x, y)
                && !links.iter().any(|seen| seen == link)
            {
                links.push(link.to_owned());
            }
        }
    }
    (text, links)
}

/// Whether a cell of the `n`th link is on the screen.
pub fn on_screen(view: &mut EventLoop, n: usize) -> bool {
    let screen = render_screen(view.view_mut(), SIZE);
    let link = url(n);
    (1..SIZE.height - 1).any(|y| (0..SIZE.width).any(|x| screen.link_at(x, y) == Some(&*link)))
}

/// That the `n`th link, and no other, is drawn as selected, from its
/// first cell.
#[track_caller]
pub fn drawn_selected(view: &mut EventLoop, n: usize, what: &str) {
    let (text, links) = selected(view);
    assert_eq!(links, [url(n)], "{what}: {text:?}");
    assert!(text.starts_with(first(n)), "{what}: {text:?}");
}
