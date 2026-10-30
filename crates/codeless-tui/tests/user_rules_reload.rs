//! `config.reload` with a changed rule file, in a viewer: the contents
//! pane shows the new outline with no further command, and one
//! highlighting job ends `done` after the reload, with colour on and off.

mod token_colours_common;

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_layout::Glyphs;
use codeless_term::ColorDepth;
use codeless_tui::{Client, Event, EventLoop, Viewing};
use serde_json::{Value, json};
use token_colours_common::{SIZE, caps};

const FIXTURE: &str = include_str!("../../../fixtures/code/symbols.rs");
const FUNCTIONS_ONLY: &str =
    "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n";

struct Walk {
    view: EventLoop,
    dir: PathBuf,
}

fn walking(depth: ColorDepth, name: &str) -> Walk {
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-user-rules-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("config/rules")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("symbols.rs"), FIXTURE).unwrap();
    let spec = ConfigSpec {
        file: Some(dir.join("config/config.toml")),
        ..ConfigSpec::default()
    };
    let mut session = Session::with_config(&[codeless_tui::register], load(spec));
    session.set_cache_dir(None);
    let mut view = EventLoop::new(session, Client::new_virtual(caps(depth)), SIZE);
    view.open(dir.join("symbols.rs").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Walk { view, dir }
}

impl Walk {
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

    fn jobs(&mut self) -> Vec<String> {
        self.ok("job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == "doc.highlight")
            .map(|job| job["state"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Turns the loop until no highlighting job runs.
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let jobs = self.jobs();
            if !jobs.is_empty() && jobs.iter().all(|state| state != "running") {
                return;
            }
            assert!(Instant::now() < deadline, "the job never finished");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The pane's rows, as text.
    fn pane(&mut self) -> Vec<String> {
        self.ok("view.render", json!({}))["lines"]
            .as_array()
            .unwrap()
            .iter()
            .skip(2)
            .take(11)
            .map(|row| {
                let row = row.as_str().unwrap();
                row.split('│').next().unwrap_or("").trim_end().to_owned()
            })
            .filter(|row| !row.is_empty())
            .collect()
    }
}

impl Drop for Walk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn reload_shows_the_new_outline(depth: ColorDepth, name: &str) {
    let mut walk = walking(depth, name);
    walk.ok("pane.open", json!({"name": "toc"}));
    walk.settle();
    walk.ok("view.info", json!({}));
    let before = walk.pane().join("\n");
    assert!(
        before.contains("geometry") && before.contains("Point"),
        "{before}"
    );

    std::fs::write(walk.dir.join("config/rules/rust.toml"), FUNCTIONS_ONLY).unwrap();
    walk.ok("config.reload", json!({}));
    walk.settle();
    walk.ok("view.info", json!({}));
    let after = walk.pane().join("\n");
    let done = walk.jobs().iter().filter(|state| *state == "done").count();
    assert_eq!(done, 2, "one job before the reload and one after it");
    if walk.ok("sym.outline", json!({}))["source"] == "tree-sitter" {
        // A rule file is the scope tier's: tree-sitter reads Rust with its
        // grammar, and the outline stays (code 5).
        assert_eq!(after, before);
        return;
    }
    for gone in ["geometry", "UNIT", "Point", "Shape", "Area", "square"] {
        assert!(
            !after.contains(gone),
            "{gone} is still in the pane:\n{after}"
        );
    }
    for name in ["area", "norm", "scaled", "total", "main"] {
        assert!(after.contains(name), "{name} is not in the pane:\n{after}");
    }
}

#[test]
fn with_colour_on_the_pane_shows_the_new_outline_after_a_reload_with_one_job() {
    reload_shows_the_new_outline(ColorDepth::Rgb, "colour");
}

#[test]
fn with_colour_off_the_pane_shows_the_new_outline_after_a_reload_with_one_job() {
    reload_shows_the_new_outline(ColorDepth::None, "plain");
}
