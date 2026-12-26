//! When the key context `link` (P121) comes and goes: at the first key,
//! after a resize, and under keys half typed.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::json;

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

// ----- keys half typed when something else changes what there is to follow

/// The file changes on the disk after the count: the link goes with the
/// old text.
#[test]
fn a_count_typed_outlives_the_link_that_a_reload_takes_away() {
    let (mut view, tmp) = less(THREE);
    key(&mut view, "tab");
    let before = row(&mut view);
    typed(&mut view, "2");
    let path = tmp.path().join("start.md");
    std::fs::write(&path, "p0\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n").unwrap();
    ok(&mut view, "doc.reload", json!({ "path": path }));
    typed(&mut view, "enter");
    assert_eq!(current(&mut view), "start.md");
    assert_eq!(row(&mut view), before + 2);
}

#[test]
fn a_sequence_begun_before_a_link_was_selected_ends_as_it_began() {
    let config = "[keys.link]\nm = \"view.scroll unit=page\"\n";
    let (mut view, _tmp) = configured(THREE, "less", config);
    select_link(&mut view);
    assert_eq!(key(&mut view, "m"), ["view.scroll unit=page"], "premise");
    let (mut view, _tmp) = configured(THREE, "less", config);
    typed(&mut view, "m");
    select_link(&mut view);
    typed(&mut view, "a");
    ok(&mut view, "mark.jump", json!({"name": "a"}));
}

/// `z` keeps the bindings it began with when the link comes; once the
/// pending timeout has elapsed the next key is read in the context in
/// effect.
#[test]
fn a_sequence_that_keys_feed_lets_elapse_leaves_no_bindings_behind() {
    let config = "[keys.document]\n\"z z z\" = \"view.redraw\"\n";
    let (mut view, _tmp) = configured(THREE, "less", config);
    typed(&mut view, "z");
    select_link(&mut view);
    assert_eq!(key(&mut view, "z"), Vec::<String>::new());
    follows(&mut view, "enter", "a.md");
}

// ----- where the context is told

fn context(view: &mut EventLoop) -> String {
    ok(view, "pane.list", json!({}))["context"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn pane_list_tells_the_context_link_while_it_is_in_effect() {
    let (mut view, _tmp) = less(AT_THE_TOP);
    assert_eq!(context(&mut view), "document");
    key(&mut view, "tab");
    assert_eq!(context(&mut view), "link");
    key(&mut view, "space");
    assert_eq!(context(&mut view), "document");
    let (mut view, _tmp) = filtered("less");
    assert_eq!(context(&mut view), "link");
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    assert_eq!(context(&mut view), "results");
}

fn first_section_of_the_help(view: &mut EventLoop) -> String {
    key(view, "f1");
    first_section(view)
}

/// The first section of the reference in the help shown.
fn first_section(view: &mut EventLoop) -> String {
    assert_eq!(current(view), "help:keys");
    let text = ok(view, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let section = text.lines().find_map(|line| line.strip_prefix("## "));
    section.unwrap().to_owned()
}

#[test]
fn the_help_opened_where_enter_follows_has_the_keys_of_link_first() {
    let (mut view, _tmp) = filtered("less");
    assert_eq!(first_section_of_the_help(&mut view), "link");
    let (mut view, _tmp) = less(THREE);
    assert_eq!(first_section_of_the_help(&mut view), "document");
}

/// They bind nothing in `link`, so its keys are the document's.
#[test]
fn the_help_of_vi_and_emacs_has_the_keys_of_document_first_as_before() {
    for profile in ["vi", "emacs"] {
        let (mut view, _tmp) = filtered(profile);
        assert_eq!(first_section_of_the_help(&mut view), "document");
    }
}

#[test]
fn a_help_asked_for_with_another_context_has_the_keys_of_that_one_first() {
    let (mut view, _tmp) = filtered("less");
    ok(&mut view, "help.open", json!({"context": "toc"}));
    assert_eq!(first_section(&mut view), "toc");
}
