//! What the viewer says of a reload that was remembered while a job read the
//! file (release 5, large-file-read-again): one that a reader asked for says
//! "reloaded" although the watcher's was first, and a file that cannot be read
//! then is told of as at any reload.

mod large_again_common;

use std::path::Path;
use std::process::Command;

use large_again_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// The watcher's reload is held, and `more` reloads come before it ends; no
/// line differs in any.
#[track_caller]
fn unchanged(more: impl Fn(&mut EventLoop, &Path), says: bool) {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = reading_again(&path);
    watcher_reloads(&mut view, &path);
    more(&mut view, &path);
    is_reading(&mut view);
    release(&mut view, &held);
    assert_eq!(current(&mut view).1, json!(3));
    has_read(&mut view, says);
}

#[test]
fn a_readers_reload_that_joins_the_watchers_job_says_reloaded() {
    let reader = |view: &mut EventLoop, path: &Path| {
        ok(view, "doc.reload", json!({ "path": path }));
    };
    unchanged(reader, true);
    // Whichever came last.
    let both = |view: &mut EventLoop, path: &Path| {
        reader(view, path);
        watcher_reloads(view, path);
    };
    unchanged(both, true);
}

#[test]
fn the_watchers_reload_that_joins_its_own_job_says_nothing() {
    unchanged(watcher_reloads, false);
}

/// The document that was parsed is there, and the message says why no other
/// comes.
#[test]
fn a_file_that_is_a_pipe_when_the_job_ends_is_told_of() {
    for opening in [false, true] {
        let (_tmp, path) = project("big.csv", &csv());
        let (mut view, held) = if opening {
            held(&path, WIDE, Glyphs::Unicode)
        } else {
            reading_again(&path)
        };
        watcher_reloads(&mut view, &path);
        if !opening {
            watcher_reloads(&mut view, &path);
        }
        std::fs::remove_file(&path).unwrap();
        let made = Command::new("mkfifo").arg(&path).status();
        if !made.is_ok_and(|status| status.success()) {
            return; // A platform without named pipes.
        }
        release(&mut view, &held);
        let row = status(&mut view);
        assert!(row.contains("the file is a named pipe now"), "{row:?}");
        assert!(!row.contains("reading"), "{row:?}");
        assert_eq!(current(&mut view), (json!("table"), json!(2)));
    }
}
