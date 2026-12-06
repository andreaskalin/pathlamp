//! A directory document drawn in the document area (P89, the quiet
//! tree): a folder's name bold in its own colour with the trailing `/`,
//! a file plain, a dotfile dim, and nothing underlined, though every
//! name is a link.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_theme::Theme;
use codeless_tui::view::render_screen;
use codeless_tui::{Client, Event, EventLoop, Screen, Size, Viewing};
use ratatui::style::{Color, Modifier};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 30,
    height: 8,
};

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

/// A tree of a folder, a file and a dotfile; its root, canonical.
fn tree() -> PathBuf {
    static TREES: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "codeless-tui-dir-classes-{}-{}",
        std::process::id(),
        TREES.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("folder")).unwrap();
    std::fs::write(root.join("folder").join("inner.md"), "x\n").unwrap();
    std::fs::write(root.join("file.md"), "x\n").unwrap();
    std::fs::write(root.join(".dot"), "x\n").unwrap();
    std::fs::canonicalize(root).unwrap()
}

fn command(event_loop: &mut EventLoop, method: &str, params: Value) {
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
            result.unwrap();
            return;
        }
    }
}

fn listing(theme: Option<Theme>) -> Screen {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    let root = tree();
    command(
        &mut event_loop,
        "dir.open",
        json!({ "path": root.to_str().unwrap() }),
    );
    command(&mut event_loop, "dir.toggle_hidden", json!({}));
    if let Some(theme) = theme {
        event_loop.view_mut().set_theme(theme);
    }
    event_loop.draw().unwrap();
    render_screen(event_loop.view_mut(), SIZE)
}

/// The cell of the first character of `word` in the document rows.
fn cell_of(screen: &Screen, word: &str) -> ratatui::buffer::Cell {
    for y in 1..SIZE.height - 1 {
        let row: String = (0..SIZE.width)
            .map(|x| screen.buffer[(x, y)].symbol().to_owned())
            .collect();
        if let Some(at) = row.find(word) {
            return screen.buffer[(u16::try_from(at).unwrap(), y)].clone();
        }
    }
    panic!("{word:?} is not drawn");
}

#[test]
fn a_folder_is_bold_in_its_colour_a_file_plain_a_dotfile_dim_and_nothing_underlined() {
    let screen = listing(None);
    let folder = cell_of(&screen, "folder/");
    let file = cell_of(&screen, "file.md");
    let dot = cell_of(&screen, ".dot");
    assert!(folder.modifier.contains(Modifier::BOLD), "{folder:?}");
    assert_ne!(folder.fg, Color::Reset, "{folder:?}");
    assert!(!file.modifier.contains(Modifier::BOLD), "{file:?}");
    assert_eq!(file.fg, Color::Reset, "{file:?}");
    assert!(!dot.modifier.contains(Modifier::BOLD), "{dot:?}");
    assert_ne!(dot.fg, Color::Reset, "{dot:?}");
    assert_ne!(dot.fg, folder.fg, "dim is not the folder colour");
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
fn a_user_theme_file_without_dir_classes_still_draws_the_listing() {
    let theme = Theme::from_toml("[classes.\"heading.1\"]\nbold = true\n").unwrap();
    let screen = listing(Some(theme));
    let folder = cell_of(&screen, "folder/");
    assert!(folder.modifier.contains(Modifier::BOLD), "{folder:?}");
    let _ = cell_of(&screen, "file.md");
}

#[test]
fn an_expanded_folders_own_line_is_drawn_before_its_entries() {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    let root = tree();
    command(
        &mut event_loop,
        "dir.open",
        json!({ "path": root.to_str().unwrap() }),
    );
    command(
        &mut event_loop,
        "dir.expand",
        json!({ "path": root.join("folder").to_str().unwrap() }),
    );
    event_loop.draw().unwrap();
    let screen = render_screen(event_loop.view_mut(), SIZE);
    let rows = codeless_tui::view::text_lines(&screen.buffer);
    let shown: Vec<_> = rows[1..rows.len() - 1]
        .iter()
        .map(|r| r.trim_end())
        .filter(|r| !r.is_empty())
        .collect();
    assert_eq!(shown, ["folder/", "  inner.md", "file.md"]);
}
