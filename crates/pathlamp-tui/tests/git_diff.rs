//! A `diff` document drawn by the viewer, seen through `view.render`
//! on the virtual client: an added line with a raw ESC byte shows the
//! ESC in caret form, `^[`, never the byte. The fixture repository is
//! built with the real `git` (the core tests' `git_support`, [`Repo`]).

#![cfg(unix)]

#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use git_support::{ESCAPE_LINE, Repo};
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing(path: &str) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 120,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop.open(path, Glyphs::Unicode).unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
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
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params.clone())
        .unwrap_or_else(|error| panic!("{method} {params}: {error}"))
}

fn screen(event_loop: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(event_loop, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// `git.diff path=<path>`, the loop turned until its job has ended;
/// the job's status.
fn diff(event_loop: &mut EventLoop, path: &str) -> Value {
    let handle = ok(event_loop, "git.diff", json!({ "path": path }));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    let give_up = Instant::now() + TIMEOUT;
    loop {
        let status = ok(event_loop, "job.status", json!({ "job": job }));
        if status["state"] != "running" {
            return status;
        }
        assert!(Instant::now() < give_up, "git.diff did not end: {status}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A repository with `notes.txt` committed, then a line with a raw ESC
/// byte added to it in the work tree.
fn escape_repo(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("notes.txt", b"one\ntwo\n");
    repo.commit("Add notes");
    let mut text = b"one\ntwo\n".to_vec();
    text.extend_from_slice(ESCAPE_LINE);
    repo.write("notes.txt", &text);
    repo
}

#[test]
fn view_render_of_a_diff_shows_an_esc_in_an_added_line_in_caret_form_never_the_byte() {
    let repo = escape_repo("tui-diff-esc");
    let file = repo.path("notes.txt");
    let mut view = viewing(&file);
    let status = diff(&mut view, &file);
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(
        ok(&mut view, "doc.info", json!({}))["path"],
        format!("git:diff:{file}")
    );
    let rows = screen(&mut view);
    assert!(
        rows.iter()
            .any(|row| row.contains("+red ^[[31mALERT^[[0m done")),
        "{rows:#?}"
    );
    for row in &rows {
        assert!(!row.contains('\x1b'), "a raw ESC in {row:?}");
    }
}

#[test]
fn view_render_of_an_untracked_file_s_diff_shows_an_esc_in_caret_form() {
    let mut repo = Repo::new("tui-diff-esc-new");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    repo.write("escape.txt", ESCAPE_LINE);
    let file = repo.path("escape.txt");
    let mut view = viewing(&repo.path("keep.txt"));
    let status = diff(&mut view, &file);
    assert_eq!(status["state"], "done", "{status}");
    let rows = screen(&mut view);
    assert!(
        rows.iter()
            .any(|row| row.contains("+red ^[[31mALERT^[[0m done")),
        "{rows:#?}"
    );
    for row in &rows {
        assert!(!row.contains('\x1b'), "a raw ESC in {row:?}");
    }
}
