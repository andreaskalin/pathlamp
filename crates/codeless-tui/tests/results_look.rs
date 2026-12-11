//! A `results` document drawn by the viewer: every line is a link, and
//! none of them is underlined, in both themes and on every colour tier;
//! a link in a markdown document keeps its underline.

#![cfg(unix)]

#[path = "../../codeless-core/tests/git_support/mod.rs"]
mod git_support;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_theme::Theme;
use codeless_tui::view::render_screen;
use codeless_tui::{Client, Event, EventLoop, Screen, Size, Viewing};
use git_support::Repo;
use ratatui::style::Modifier;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size {
    width: 50,
    height: 10,
};

fn caps(depth: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(depth),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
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

/// A repository with one modified file, `git.status` shown in a viewer
/// drawn with `theme` on `depth`.
fn status_screen(theme: &str, depth: ColorDepth) -> Screen {
    let mut repo = Repo::new("results-look");
    repo.write("lib.rs", b"one\n");
    repo.commit("Add the file");
    repo.write("lib.rs", b"one\ntwo\n");
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(depth)), SIZE);
    event_loop
        .open(&repo.path("lib.rs"), Glyphs::Unicode)
        .unwrap();
    let job = ok(&mut event_loop, "git.status", json!({}))["job"]
        .as_str()
        .unwrap()
        .to_owned();
    let give_up = Instant::now() + TIMEOUT;
    while ok(&mut event_loop, "job.status", json!({ "job": job }))["state"] == "running" {
        assert!(Instant::now() < give_up, "git.status did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    event_loop
        .view_mut()
        .set_theme(Theme::builtin(theme).unwrap());
    event_loop.draw().unwrap();
    render_screen(event_loop.view_mut(), SIZE)
}

fn underlined(screen: &Screen) -> Vec<(u16, u16)> {
    let area = screen.buffer.area;
    (0..area.height)
        .flat_map(|y| (0..area.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            screen.buffer[(x, y)]
                .modifier
                .contains(Modifier::UNDERLINED)
        })
        .collect()
}

fn text(screen: &Screen) -> String {
    codeless_tui::view::text_lines(&screen.buffer).join("\n")
}

#[test]
fn no_cell_of_a_results_list_is_underlined_in_either_theme_on_any_tier() {
    for theme in ["dark", "light"] {
        for depth in [
            ColorDepth::Rgb,
            ColorDepth::Ansi256,
            ColorDepth::Ansi16,
            ColorDepth::None,
        ] {
            let screen = status_screen(theme, depth);
            assert!(text(&screen).contains("lib.rs"), "{theme} {depth:?}");
            assert_eq!(underlined(&screen), vec![], "{theme} {depth:?}");
        }
    }
}

#[test]
fn a_markdown_link_is_still_underlined() {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-results-look-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("a.md");
    std::fs::write(&path, "see [here](other.md) now\n").unwrap();
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(ColorDepth::Rgb)), SIZE);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    let screen = render_screen(event_loop.view_mut(), SIZE);
    assert!(!underlined(&screen).is_empty());
}
