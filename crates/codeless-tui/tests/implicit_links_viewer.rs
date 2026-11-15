//! The viewer shows the implicit links of a markdown document by
//! itself once the `doc.implicit_links` job has been collected
//! (nav 4, `detection-budget`): the first frame shows the mention as
//! plain text, the frame of the turn that collects the job shows it as
//! a link, with the top line, the cursor line and the history where
//! they were.
//!
//! Nothing is waited for by time: the loop is turned until
//! `doc.finished` of the job is on the bus. A watchdog event only
//! ends a test whose job never comes, so that it fails instead of
//! blocking in the loop's `recv`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::view::render_screen;
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

const COMMAND: &str = "doc.implicit_links";

/// Longer than the screen, the mention on the third line.
fn notes() -> String {
    let mut text = String::from("# Notes\n\nSee docs/architecture.md here.\n\n");
    for n in 1..=30 {
        text.push_str(&format!("Paragraph {n}.\n\n"));
    }
    text
}

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            osc8: Some(true),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

struct Fixture {
    view: EventLoop,
    dir: PathBuf,
    finished: Receiver<Published>,
}

/// A viewer on `notes.md` of a project of its own, after the first
/// frame and nothing else.
fn fixture() -> Fixture {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-implicit-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("docs/architecture.md"), "# Architecture\n").unwrap();
    std::fs::write(dir.join("notes.md"), notes()).unwrap();
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("doc.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(dir.join("notes.md").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        dir,
        finished,
    }
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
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
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

impl Fixture {
    /// Sends keys, without turning.
    fn keys(&mut self, notations: &[&str]) {
        for notation in notations {
            self.view
                .sender()
                .send(Event::Key(codeless_keymap::parse(notation).unwrap()))
                .unwrap();
        }
    }

    /// Turns the loop until the job of the command has been
    /// collected, and returns its `doc.finished` data. One received
    /// already counts: the job may be collected in the turns of a
    /// dispatch before the wait. Nothing is sent but a watchdog that
    /// fails the test after ten seconds.
    fn until_job_collected(&mut self) -> Value {
        let watchdog = self.view.sender();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            let _ = watchdog.send(Event::Command {
                method: "doc.info".into(),
                params: json!({}),
                reply: None,
            });
        });
        let started = std::time::Instant::now();
        loop {
            while let Ok(event) = self.finished.try_recv() {
                if event.data["command"] == COMMAND {
                    return event.data;
                }
            }
            assert!(
                started.elapsed() < Duration::from_secs(9),
                "no {COMMAND} job was collected: the viewer never asked for the links"
            );
            self.view.turn().unwrap();
        }
    }

    /// The number of cells of the frame that belong to a link.
    fn link_cells(&mut self) -> usize {
        let screen = render_screen(self.view.view_mut(), SIZE);
        (0..SIZE.height)
            .flat_map(|y| (0..SIZE.width).map(move |x| (x, y)))
            .filter(|&(x, y)| screen.link_at(x, y).is_some())
            .count()
    }

    fn jobs(&mut self) -> usize {
        ok(&mut self.view, "job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == COMMAND)
            .count()
    }

    fn info(&mut self) -> Value {
        ok(&mut self.view, "view.info", json!({}))
    }

    fn current(&mut self) -> String {
        ok(&mut self.view, "doc.info", json!({}))["path"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn history(&mut self) -> Value {
        ok(&mut self.view, "nav.history", json!({}))
    }
}

#[test]
fn the_first_frame_shows_the_mention_as_plain_text_and_the_collected_job_as_a_link() {
    let mut f = fixture();
    assert_eq!(f.link_cells(), 0, "the first frame has no link");
    let data = f.until_job_collected();
    assert_eq!(data["result"]["links"], 1);
    let cells = f.link_cells();
    assert_eq!(
        cells,
        "docs/architecture.md".len(),
        "the mention, and only it, is a link in the frame of that turn"
    );
}

#[test]
fn the_link_is_labelled_by_hints_and_followed_by_goto_and_follow() {
    let mut f = fixture();
    f.until_job_collected();
    let shown = ok(&mut f.view, "hints.show", json!({}));
    assert_eq!(shown["labels"].as_array().unwrap().len(), 1);
    ok(&mut f.view, "hints.cancel", json!({}));
    ok(
        &mut f.view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    ok(&mut f.view, "view.follow", json!({}));
    assert_eq!(
        f.current(),
        f.dir.join("docs/architecture.md").to_str().unwrap()
    );
}

#[test]
fn the_top_line_the_cursor_line_and_the_history_are_where_they_were() {
    let mut f = fixture();
    let before = f.info();
    let history = f.history();
    f.until_job_collected();
    assert_eq!(f.info(), before);
    assert_eq!(f.history(), history, "no new history entry");
}

#[test]
fn a_key_sent_with_the_open_is_kept_and_the_link_is_there() {
    let mut f = fixture();
    let before = f.info();
    f.keys(&["j"]);
    f.until_job_collected();
    let after = f.info();
    assert_eq!(
        after["cursor"].as_u64().unwrap(),
        before["cursor"].as_u64().unwrap() + 1,
        "one line down"
    );
    assert_eq!(f.link_cells(), "docs/architecture.md".len());
}

#[test]
fn a_document_shown_again_after_back_shows_its_links_in_its_first_frame_with_no_second_job() {
    let mut f = fixture();
    f.until_job_collected();
    let notes = f.current();
    ok(
        &mut f.view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    ok(&mut f.view, "view.follow", json!({}));
    assert_ne!(f.current(), notes);
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.current(), notes);
    assert_eq!(f.link_cells(), "docs/architecture.md".len());
    // One for `notes.md` and one for `docs/architecture.md`, itself
    // markdown; a second job for `notes.md` would make three.
    assert_eq!(f.jobs(), 2, "no second job for notes.md");
}

/// The job may be collected in the turns of a dispatch made before the
/// wait (`job.list` collects): the wait counts the `doc.finished`
/// already received and turns no more, since no other event may ever
/// come. A command queued before the wait is the witness: the wait
/// must leave it unanswered.
#[test]
fn a_job_collected_before_the_wait_is_counted_without_turning_again() {
    let mut f = fixture();
    loop {
        let jobs = ok(&mut f.view, "job.list", json!({}));
        let detecting: Vec<&Value> = jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == COMMAND)
            .collect();
        if !detecting.is_empty() && detecting.iter().all(|job| job["state"] != "running") {
            break;
        }
        std::thread::yield_now();
    }
    let (reply, witness) = mpsc::channel();
    f.view
        .sender()
        .send(Event::Command {
            method: "job.list".into(),
            params: json!({}),
            reply: Some(reply),
        })
        .unwrap();
    assert_eq!(f.until_job_collected()["result"]["links"], 1);
    assert!(
        witness.try_recv().is_err(),
        "the wait turned the loop again"
    );
}
