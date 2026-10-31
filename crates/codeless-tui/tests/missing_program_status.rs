//! A triggered hook whose program is missing says so in the status line
//! (ext 1, `missing-program-warning`): `hook:<event>: program missing`.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 100,
    height: 10,
};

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

struct Fixture {
    view: EventLoop,
    dir: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn fixture() -> Fixture {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-missing-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let dir = fs::canonicalize(dir).unwrap();
    fs::write(
        dir.join("config.toml"),
        "[hooks.\"doc.opened\"]\nrun = \"codeless-no-such-program-anywhere\"\n",
    )
    .unwrap();
    let document = dir.join("doc.md");
    let text: String = (1..=20).map(|n| format!("line {n}\n\n")).collect();
    fs::write(&document, text).unwrap();
    let mut session = Session::with_config(
        &[codeless_tui::register],
        load(ConfigSpec {
            file: Some(dir.join("config.toml")),
            ..ConfigSpec::default()
        }),
    );
    session.set_cache_dir(None);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(document.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.view_mut().set_path(Some("story.md".to_owned()));
    view.draw().unwrap();
    Fixture { view, dir }
}

impl Fixture {
    fn ok(&mut self, method: &str, params: Value) -> Value {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
            }
        }
    }

    /// A key as the terminal delivers it, and the turn that runs it.
    fn key(&mut self, notation: &str) {
        self.view
            .sender()
            .send(Event::Key(codeless_keymap::parse(notation).unwrap()))
            .unwrap();
        self.view.turn().unwrap();
    }

    fn status(&mut self) -> String {
        let lines = self.ok("view.render", json!({}));
        let lines: Vec<String> = serde_json::from_value(lines["lines"].clone()).unwrap();
        lines.last().unwrap().clone()
    }
}

#[test]
fn a_hook_with_a_missing_program_shows_program_missing_once_per_reload() {
    let mut f = fixture();
    let second = f.dir.join("second.md");
    fs::write(&second, "x\n").unwrap();
    let path = second.display().to_string();

    // The hook already said so for the document the fixture opened;
    // reloading starts the count again.
    f.ok("config.reload", json!({}));
    f.ok("doc.open", json!({"path": path}));
    let row = f.status();
    assert!(row.contains("hook:doc.opened: program missing"), "{row}");

    f.key("j");
    assert!(!f.status().contains("program missing"));
    f.ok("doc.open", json!({"path": path}));
    let row = f.status();
    assert!(
        !row.contains("program missing"),
        "not again for the same hook: {row}"
    );

    f.ok("config.reload", json!({}));
    f.ok("doc.open", json!({"path": path}));
    let row = f.status();
    assert!(row.contains("hook:doc.opened: program missing"), "{row}");
}

#[test]
fn the_first_file_s_hook_with_a_missing_program_shows_program_missing() {
    let mut f = fixture();
    // The view takes the event after a command; the next one shows it.
    f.ok("session.info", json!({}));
    let row = f.status();
    assert!(row.contains("hook:doc.opened: program missing"), "{row}");
}
