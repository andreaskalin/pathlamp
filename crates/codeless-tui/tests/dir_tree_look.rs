//! The directory pane as a quiet tree (P89): the toc's look for the
//! listing. A marker column (`>` on the cursor's row), two columns of
//! indent a level, `▼`/`▶` for an open or a closed folder (`-`/`+` in
//! the Ascii tier) and two spaces for a file, the name in its `dir.*`
//! class, an unreadable entry's message dim after two spaces, and a
//! name too wide for the pane cut in the middle (`…`, `..` in the Ascii
//! tier) so that the pair `…parser.rs`/`…printer.rs` stays apart.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::view::{render_screen, text_lines};
use codeless_tui::{Client, Event, EventLoop, Screen, Size, Viewing};
use ratatui::style::{Color, Modifier};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 80,
    height: 15,
};

/// The columns of the pane's listing: the pane is 32 wide with its
/// divider.
const ROOM: usize = 31;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            ..Overrides::default()
        },
    )
    .caps
}

/// The fixture: `alpha/` (open: `deeper/` closed, `inner.md`), `beta/`
/// (closed), `gone/` (removed after the listing, so that expanding it
/// fails), `.env`, `readme.md` and the parser/printer pair. Its root,
/// canonical.
fn tree() -> PathBuf {
    static TREES: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "codeless-tui-dir-tree-look-{}-{}",
        std::process::id(),
        TREES.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    for dir in ["alpha/deeper", "beta", "gone"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    for file in [
        "alpha/deeper/x.md",
        "alpha/inner.md",
        "beta/y.md",
        ".env",
        "readme.md",
        "very-long-module-name-for-parser.rs",
        "very-long-module-name-for-printer.rs",
    ] {
        std::fs::write(root.join(file), "x\n").unwrap();
    }
    std::fs::canonicalize(root).unwrap()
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
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap();
        }
    }
}

fn path_of(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

/// The pane open on the fixture, with `alpha/` expanded, `gone/` failed
/// and the dotfile shown; the cursor on the first entry.
fn pane(glyphs: Glyphs) -> EventLoop {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    let root = tree();
    event_loop
        .open(root.join("readme.md").to_str().unwrap(), glyphs)
        .unwrap();
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "dir"}));
    dispatch(&mut event_loop, "dir.toggle_hidden", json!({}));
    dispatch(
        &mut event_loop,
        "dir.expand",
        json!({"path": path_of(&root.join("alpha"))}),
    );
    std::fs::remove_dir_all(root.join("gone")).unwrap();
    dispatch(
        &mut event_loop,
        "dir.expand",
        json!({"path": path_of(&root.join("gone"))}),
    );
    dispatch(
        &mut event_loop,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    event_loop.draw().unwrap();
    event_loop
}

fn screen(event_loop: &mut EventLoop) -> Screen {
    render_screen(event_loop.view_mut(), SIZE)
}

/// The pane's listing as drawn: the rows below the breadcrumbs bar,
/// each its first [`ROOM`] columns with the trailing blanks trimmed; the
/// pane's title row first.
fn rows(screen: &Screen) -> Vec<String> {
    text_lines(&screen.buffer)[1..14]
        .iter()
        .map(|row| {
            let row: String = row.chars().take(ROOM).collect();
            row.trim_end().to_owned()
        })
        .collect()
}

/// The cell of the first character of `word` on the row whose text
/// contains `on`.
fn cell_of(screen: &Screen, on: &str, word: &str) -> ratatui::buffer::Cell {
    for (y, row) in text_lines(&screen.buffer).iter().enumerate() {
        if row.contains(on) {
            let at = row
                .find(word)
                .unwrap_or_else(|| panic!("{word:?} in {row:?}"));
            let x = row[..at].chars().count();
            return screen.buffer[(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())].clone();
        }
    }
    panic!("no row contains {on:?}");
}

/// The fixture with the message of the unreadable folder replaced, as
/// the message is the system's.
fn normalised(rows: &[String]) -> String {
    rows.iter()
        .map(|row| match row.find("gone/") {
            Some(at) => format!("{}  <message>", &row[..at + "gone/".len()]),
            None => row.clone(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_pane_draws_the_tree_with_arrows_a_marker_and_middle_cuts() {
    let mut view = pane(Glyphs::Unicode);
    let screen = screen(&mut view);
    let shown = rows(&screen);
    insta::assert_snapshot!("dir_tree_look", normalised(&shown));

    let find = |word: &str| shown.iter().find(|row| row.contains(word)).unwrap();
    assert!(find("alpha/").starts_with(">▼ alpha/"), "marker, open");
    assert!(
        find("deeper/").starts_with("   ▶ deeper/"),
        "closed, a level in"
    );
    assert!(find("inner.md").starts_with("     inner.md"), "a level in");
    assert!(find("beta/").starts_with(" ▶ beta/"), "closed");
    assert!(find(".env").starts_with("   .env"), "a file is two spaces");
    assert!(
        !find("gone/").contains('['),
        "no brackets: {}",
        find("gone/")
    );
    let parser = find("parser.rs");
    let printer = find("printer.rs");
    assert!(
        parser.contains('…') && printer.contains('…'),
        "{parser} {printer}"
    );
    assert_ne!(parser, printer, "the cut keeps the two names apart");
    assert!(parser.chars().count() <= ROOM && printer.chars().count() <= ROOM);
}

#[test]
fn the_marker_follows_the_cursor() {
    let mut view = pane(Glyphs::Unicode);
    dispatch(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 1}),
    );
    view.draw().unwrap();
    let shown = rows(&screen(&mut view));
    let marked: Vec<_> = shown.iter().filter(|row| row.starts_with('>')).collect();
    assert_eq!(marked.len(), 1, "{shown:?}");
    assert!(marked[0].contains("deeper/"), "{marked:?}");
}

#[test]
fn names_are_in_their_classes_the_message_is_dim_and_nothing_is_underlined() {
    let mut view = pane(Glyphs::Unicode);
    let screen = screen(&mut view);
    let folder = cell_of(&screen, "beta/", "beta/");
    let file = cell_of(&screen, "readme.md", "readme.md");
    let dot = cell_of(&screen, ".env", ".env");
    let gone = cell_of(&screen, "gone/", "gone/");
    assert!(folder.modifier.contains(Modifier::BOLD), "{folder:?}");
    assert_ne!(folder.fg, Color::Reset);
    assert_eq!(file.fg, Color::Reset, "{file:?}");
    assert_ne!(dot.fg, Color::Reset, "a dotfile is dim");
    assert_ne!(gone.fg, dot.fg, "an error is not the dim colour: {gone:?}");
    // The message starts two columns after the name.
    let lines = text_lines(&screen.buffer);
    let y = lines.iter().position(|row| row.contains("gone/")).unwrap();
    let at = lines[y].find("gone/").unwrap() + "gone/".len() + 2;
    let x = u16::try_from(lines[y][..at].chars().count()).unwrap();
    let message = &screen.buffer[(x, u16::try_from(y).unwrap())];
    assert_ne!(message.symbol(), " ", "the message follows two spaces");
    assert_eq!(
        message.fg, dot.fg,
        "the message is dim like a dotfile: {message:?}"
    );
    for y in 0..SIZE.height {
        for x in 0..SIZE.width {
            let cell = &screen.buffer[(x, y)];
            assert!(
                !cell.modifier.contains(Modifier::UNDERLINED),
                "underlined {:?} at {x},{y}",
                cell.symbol()
            );
        }
    }
}

#[test]
fn the_ascii_tier_draws_minus_and_plus_and_two_dots() {
    let mut view = pane(Glyphs::Ascii);
    let shown = rows(&screen(&mut view));
    let find = |word: &str| shown.iter().find(|row| row.contains(word)).unwrap();
    assert!(find("alpha/").starts_with(">- alpha/"), "{shown:?}");
    assert!(find("beta/").starts_with(" + beta/"), "{shown:?}");
    let parser = find("parser.rs");
    assert!(parser.contains("..") && !parser.contains('…'), "{parser}");
    assert!(shown.iter().all(|row| row.is_ascii()), "{shown:?}");
}

#[test]
fn a_fresh_directory_is_cut_whatever_the_option_view_wrap_says() {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    dispatch(
        &mut event_loop,
        "config.set",
        json!({"name": "view.wrap", "value": true}),
    );
    let root = tree();
    event_loop
        .open(root.join("readme.md").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "dir"}));
    event_loop.draw().unwrap();
    let shown = rows(&screen(&mut event_loop));
    let at = |word: &str| shown.iter().position(|row| row.contains(word)).unwrap();
    assert_eq!(at("printer.rs"), at("parser.rs") + 1, "{shown:?}");
    assert_eq!(
        at("readme.md") + 1,
        at("parser.rs"),
        "no row to spare: {shown:?}"
    );
}
