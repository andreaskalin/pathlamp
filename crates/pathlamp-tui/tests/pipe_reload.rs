//! What the status line says of the reloads that nobody asks for, of a
//! pipe that grows and of a file that has become a pipe (story
//! process-substitution-opens). The test posts them, as the reader thread
//! and the watcher do.
#![cfg(unix)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::json;

const SIZE: Size = Size {
    width: 100,
    height: 12,
};

fn mkfifo(path: &Path) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
}

/// A directory; its name has no word that is looked for.
fn directory() -> (PathBuf, tempfile::TempDir) {
    let temp = tempfile::Builder::new().prefix("pl-pr-").tempdir().unwrap();
    (fs::canonicalize(temp.path()).unwrap(), temp)
}

fn viewer(path: &Path) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let mut view = EventLoop::new(session, Client::new_virtual(caps), SIZE);
    view.session_mut().set_change_poster(|_| {});
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

/// The screen after a reload of `path` that nobody asked for.
fn reloaded(view: &mut EventLoop, path: &Path) -> String {
    let command = Event::Command {
        method: "doc.reload".into(),
        params: json!({ "path": path }),
        reply: None,
    };
    view.sender().send(command).unwrap();
    view.turn().unwrap();
    let screen = render_screen(view.view_mut(), SIZE);
    let cells = screen.buffer.content.iter();
    cells.map(|cell| cell.symbol()).collect()
}

#[test]
fn more_of_a_pipe_is_said_as_more_of_standard_input_is() {
    let (dir, _temp) = directory();
    let pipe = dir.join("p.md");
    mkfifo(&pipe);
    let mut writer = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&pipe)
        .unwrap();
    let mut view = viewer(&pipe);
    writer.write_all(b"arrived\n").unwrap();
    let give_up = Instant::now() + Duration::from_secs(20);
    let mut screen = String::new();
    while !screen.contains("arrived") {
        assert!(Instant::now() < give_up, "{screen}");
        std::thread::sleep(Duration::from_millis(10));
        screen = reloaded(&mut view, &pipe);
    }
    assert!(screen.contains("reloaded"), "{screen}");
}

#[test]
fn that_a_file_has_become_a_pipe_is_said_each_time_it_becomes_one() {
    let (dir, _temp) = directory();
    let (file, pipe) = (dir.join("a.md"), dir.join("p"));
    fs::write(&file, "one\n").unwrap();
    let mut view = viewer(&file);
    for text in ["two\n", "three\n"] {
        mkfifo(&pipe);
        fs::rename(&pipe, &file).unwrap();
        let screen = reloaded(&mut view, &file);
        assert!(screen.contains("is a named pipe"), "{screen}");
        // Not again, when another message has taken its place.
        view.view_mut().set_message(None);
        let screen = reloaded(&mut view, &file);
        assert!(!screen.contains("is a named pipe"), "{screen}");
        fs::remove_file(&file).unwrap();
        fs::write(&file, text).unwrap();
        let screen = reloaded(&mut view, &file);
        assert!(screen.contains(text.trim()), "{screen}");
        assert!(!screen.contains("is a named pipe"), "{screen}");
    }
}

/// The path is on the status line already: what is said has room beside it,
/// however long it is.
#[test]
fn that_a_file_has_become_a_pipe_is_said_whole_beside_a_long_path() {
    let (dir, _temp) = directory();
    let dir = dir.join("a-directory-of-a-long-name/and-another-one-below-it");
    fs::create_dir_all(&dir).unwrap();
    let (file, pipe) = (dir.join("a.md"), dir.join("p"));
    fs::write(&file, "one\n").unwrap();
    let mut view = viewer(&file);
    mkfifo(&pipe);
    fs::rename(&pipe, &file).unwrap();
    let screen = reloaded(&mut view, &file);
    assert!(screen.contains("is a named pipe"), "{screen}");
}
