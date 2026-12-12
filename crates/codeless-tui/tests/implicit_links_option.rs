//! Turning `nav.implicit_links` on or off while a markdown document is
//! shown (release 2, implicit-links-turned-on): the viewer asks for the
//! links of the document shown when the option turns on, and shows it
//! without them on the next turn after it turns off. The tests send no
//! `doc.links`; the loop is turned by `job.list` until `doc.finished`.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::view::render_screen;
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

const COMMAND: &str = "doc.implicit_links";

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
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
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

struct Fixture {
    view: EventLoop,
    finished: Receiver<Published>,
    _tmp: tempfile::TempDir,
}

/// A viewer on `notes.md`, which names `docs/architecture.md`, of a
/// project of its own, with the option off from the start.
fn fixture() -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-implicit-option-")
        .tempdir()
        .unwrap();
    std::fs::create_dir_all(tmp.path().join(".git")).unwrap();
    std::fs::create_dir_all(tmp.path().join("docs")).unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    std::fs::write(dir.join("docs/architecture.md"), "# Architecture\n").unwrap();
    std::fs::write(
        dir.join("notes.md"),
        "# Notes\n\nSee docs/architecture.md here.\n",
    )
    .unwrap();
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    session
        .dispatch(
            "config.set",
            json!({"name": "nav.implicit_links", "value": false}),
        )
        .unwrap();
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
        finished,
        _tmp: tmp,
    }
}

impl Fixture {
    fn set(&mut self, on: bool) {
        ok(
            &mut self.view,
            "config.set",
            json!({"name": "nav.implicit_links", "value": on}),
        );
    }

    /// Turns the loop by `job.list` until the detection job has been
    /// collected; a watchdog of the clock only fails the test.
    fn until_job_collected(&mut self) {
        let started = Instant::now();
        loop {
            if self
                .finished
                .try_iter()
                .any(|event| event.data["command"] == COMMAND)
            {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no {COMMAND} job was collected: the viewer never asked for the links"
            );
            ok(&mut self.view, "job.list", json!({}));
        }
    }

    fn link_cells(&mut self) -> usize {
        let screen = render_screen(self.view.view_mut(), SIZE);
        (0..SIZE.height)
            .flat_map(|y| (0..SIZE.width).map(move |x| (x, y)))
            .filter(|&(x, y)| screen.link_at(x, y).is_some())
            .count()
    }
}

#[test]
fn with_the_option_off_the_mention_is_no_link() {
    let mut f = fixture();
    ok(&mut f.view, "job.list", json!({}));
    assert_eq!(f.link_cells(), 0);
}

#[test]
fn turning_the_option_on_finds_the_links_of_the_document_shown() {
    let mut f = fixture();
    f.set(true);
    f.until_job_collected();
    assert_eq!(f.link_cells(), "docs/architecture.md".len());
}

#[test]
fn turning_the_option_off_again_shows_the_document_without_the_links() {
    let mut f = fixture();
    f.set(true);
    f.until_job_collected();
    assert_eq!(f.link_cells(), "docs/architecture.md".len());
    f.set(false);
    ok(&mut f.view, "job.list", json!({}));
    assert_eq!(f.link_cells(), 0);
}

impl Fixture {
    /// Whether the screen shows the file's text (the directory listing
    /// has no such line).
    fn shows_the_file(&mut self) -> bool {
        let lines = ok(&mut self.view, "view.render", json!({}))["lines"].clone();
        let lines: Vec<String> = serde_json::from_value(lines).unwrap();
        lines.iter().any(|line| line.contains("See docs"))
    }
}

#[test]
fn changing_the_option_with_the_directory_pane_focused_keeps_the_file_shown() {
    let mut f = fixture();
    ok(&mut f.view, "pane.toggle", json!({"name": "dir"}));
    assert!(f.shows_the_file());
    f.set(true);
    assert!(f.shows_the_file(), "turned on");
    f.set(false);
    assert!(f.shows_the_file(), "turned off");
    f.set(true);
    assert!(f.shows_the_file(), "turned on again");
    f.set(false);
    ok(&mut f.view, "pane.focus", json!({"name": "document"}));
    assert!(f.shows_the_file(), "the document focused again");
    assert_eq!(f.link_cells(), 0, "shown as the option says");
}
