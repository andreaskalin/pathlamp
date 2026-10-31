//! The viewer says when the file shown is not watched, naming the
//! reason once, and not again on the retries that follow every command.
//! The system's watcher is replaced by one that fails when told to.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use codeless_core::{FileWatcher, Session};
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::view::render_screen;
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 100,
    height: 12,
};
const LIMIT: &str = "inotify watch limit reached";

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

struct Fake(Arc<AtomicBool>);

impl FileWatcher for Fake {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        if self.0.load(Ordering::SeqCst) {
            Err(io::Error::other(LIMIT))
        } else {
            Ok(())
        }
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A viewer on a file whose watch fails while `fails` is set.
fn viewer(fails: &Arc<AtomicBool>) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "codeless-tui-wf-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("notes.md");
    std::fs::write(&path, "# Title\n\nOne.\n\nTwo.\n").unwrap();
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    let fails = Arc::clone(fails);
    session.set_watcher_factory(Box::new(move |_| Ok(Box::new(Fake(Arc::clone(&fails))))));
    session.set_change_poster(|_| {});
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn status(view: &mut EventLoop) -> String {
    let screen = render_screen(view.view_mut(), SIZE);
    let area = screen.buffer.area;
    (0..area.width)
        .map(|x| screen.buffer[(x, area.height - 1)].symbol().to_owned())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn ok(view: &mut EventLoop, method: &str, params: Value) {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
            return;
        }
    }
}

#[test]
fn a_file_that_cannot_be_watched_says_why_in_the_status_line() {
    let fails = Arc::new(AtomicBool::new(true));
    let mut view = viewer(&fails);
    let line = status(&mut view);
    assert!(line.contains(&format!("not watched: {LIMIT}")), "{line}");
}

#[test]
fn a_watched_file_says_nothing() {
    let fails = Arc::new(AtomicBool::new(false));
    let mut view = viewer(&fails);
    assert!(!status(&mut view).contains("not watched"));
}

#[test]
fn the_retries_do_not_say_it_again() {
    let fails = Arc::new(AtomicBool::new(true));
    let mut view = viewer(&fails);
    assert!(status(&mut view).contains("not watched"));
    // Something else is said, which the retry must not overwrite.
    view.session_mut()
        .state_mut::<codeless_tui::ViewState>()
        .unwrap()
        .set_message(Some("something else".into()));
    ok(&mut view, "session.info", json!({}));
    assert!(status(&mut view).contains("something else"));
}
