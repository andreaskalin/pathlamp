//! A detection job that lands while the link hints show does not end
//! them (nav 4, `detection-budget`): the document is laid out again
//! with its implicit links in the first turn after the hints end.
//!
//! The job is held on a gate, so that it lands exactly when the test
//! opens it; nothing is waited for by time.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::view::render_screen;
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

struct Fixture {
    view: EventLoop,
    open: Option<mpsc::Sender<()>>,
    finished: Receiver<Published>,
    _tmp: tempfile::TempDir,
}

fn fixture() -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-implicit-hints-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("other.md"), "# Other\n").unwrap();
    std::fs::write(
        dir.join("notes.md"),
        "See [one](other.md) and docs.md here.\n",
    )
    .unwrap();
    std::fs::write(dir.join("docs.md"), "# Docs\n").unwrap();
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    let (open, opened) = mpsc::channel::<()>();
    let opened = std::sync::Mutex::new(opened);
    session.hold_implicit_links(move || {
        let _ = opened.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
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
        open: Some(open),
        finished,
        _tmp: tmp,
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

impl Fixture {
    /// Opens the gate and turns the loop until the job is collected.
    fn land(&mut self) {
        self.open.take();
        let started = Instant::now();
        let watchdog = self.view.sender();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            let _ = watchdog.send(Event::Command {
                method: "doc.info".into(),
                params: json!({}),
                reply: None,
            });
        });
        loop {
            while let Ok(event) = self.finished.try_recv() {
                if event.data["command"] == "doc.implicit_links" {
                    return;
                }
            }
            assert!(
                started.elapsed() < Duration::from_secs(9),
                "no job collected"
            );
            self.view.turn().unwrap();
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
fn a_job_landing_while_the_hints_show_leaves_them_and_the_links_come_after() {
    let mut f = fixture();
    let shown = dispatch(&mut f.view, "hints.show", json!({})).unwrap();
    assert_eq!(shown["labels"].as_array().unwrap().len(), 1);
    let written = f.link_cells();

    f.land();

    let again = dispatch(&mut f.view, "hints.show", json!({}));
    assert!(again.is_ok(), "the hints are still showing: {again:?}");
    assert_eq!(f.link_cells(), written, "no new layout while they show");

    dispatch(&mut f.view, "hints.cancel", json!({})).unwrap();
    dispatch(&mut f.view, "doc.info", json!({})).unwrap();
    assert_eq!(
        f.link_cells(),
        written + "docs.md".len(),
        "the first turn after they end shows the implicit link"
    );
}
