//! When the key context `link` (P121) comes and goes: at the first key,
//! after a resize, and under keys half typed.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};

/// A key as the terminal sends it, in a turn of its own: nothing runs
/// between it and what came before.
fn typed(view: &mut EventLoop, key: &str) {
    let key = pathlamp_keymap::parse(key).unwrap();
    view.sender().send(Event::Key(key)).unwrap();
    view.turn().unwrap();
}

/// The first key of a viewer started on a directory is `enter`.
#[test]
fn the_first_key_opens_the_entry_of_the_directory_the_viewer_started_on() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("n.md"), "# n\n").unwrap();
    let config = tempfile::tempdir().unwrap();
    let file = config.path().join("config.toml");
    std::fs::write(&file, "keys.profile = \"less\"\n").unwrap();
    let mut session = Session::with_config(
        &[pathlamp_tui::register],
        load(ConfigSpec {
            file: Some(file),
            ..ConfigSpec::default()
        }),
    );
    no_watch::unwatched(&mut session);
    session.set_cache_dir(None);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(tmp.path().to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    typed(&mut view, "enter");
    assert_eq!(current(&mut view), "n.md");
}

/// Another width lays the document out anew, which ends the focus.
#[test]
fn after_a_resize_of_the_terminal_that_ends_the_focus_enter_is_a_line_down() {
    let (mut view, _tmp) = less(THREE);
    key(&mut view, "tab");
    let before = row(&mut view);
    view.sender()
        .send(Event::Resize(Size { width: 30, ..SIZE }))
        .unwrap();
    view.turn().unwrap();
    typed(&mut view, "enter");
    assert_eq!(current(&mut view), "start.md");
    assert_eq!(row(&mut view), before + 1);
}
