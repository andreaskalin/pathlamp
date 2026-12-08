//! A `diff` document drawn by the viewer, seen on the virtual client's
//! screen: the marker of an added or removed line is a solid coloured
//! cell, a removed line's code is red, an added line's code and a
//! context line's carry the highlighting tokens as in a source file, and
//! without colour the markers are still drawn and still reversed. The
//! fixture repository is built with the real `git` (the core tests'
//! `git_support`, [`Repo`]).

#![cfg(unix)]

#[path = "../../codeless-core/tests/git_support/mod.rs"]
mod git_support;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, degrade, detect};
use codeless_theme::{Style, Theme};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use git_support::Repo;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn caps(depth: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(depth),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A viewer of `path` and the style `class` has in it.
struct Diff {
    view: EventLoop,
    caps: Caps,
}

impl Diff {
    fn dispatch(&mut self, method: &str, params: Value) -> Value {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params: params.clone(),
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.unwrap_or_else(|error| panic!("{method} {params}: {error:?}"));
            }
        }
    }

    /// Turns the loop until no job runs: the diff is shown and its
    /// highlighting is on the screen.
    fn settle(&mut self) {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            let jobs = self.dispatch("job.list", json!({}));
            if jobs["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .all(|job| job["state"] != "running")
            {
                return;
            }
            assert!(Instant::now() < give_up, "a job did not end: {jobs}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn lines(&mut self) -> Vec<String> {
        serde_json::from_value(self.dispatch("view.render", json!({}))["lines"].clone()).unwrap()
    }

    /// The cell where `needle` starts: its first row from the top.
    fn find(&mut self, needle: &str) -> (u16, u16) {
        let lines = self.lines();
        let (y, line) = lines
            .iter()
            .enumerate()
            .find(|(_, line)| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is not on the screen: {lines:#?}"));
        let x = line[..line.find(needle).unwrap()].chars().count();
        (u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
    }

    fn style(&self, x: u16, y: u16) -> Style {
        self.view.front_end().style_at(x, y).unwrap()
    }

    /// The style of each cell of the `needle`'s width from where it
    /// starts.
    fn styles_of(&mut self, needle: &str) -> Vec<Style> {
        let (x, y) = self.find(needle);
        let width = u16::try_from(needle.chars().count()).unwrap();
        (x..x + width).map(|x| self.style(x, y)).collect()
    }

    /// The style the client draws `class` in: the dark theme's, at the
    /// client's colour depth.
    fn class(&self, class: &str) -> Style {
        let theme = Theme::builtin("dark").unwrap();
        degrade(&theme.resolve(class), &self.caps).style
    }
}

const BEFORE: &str = "fn main() {\n    let x = 1;\n}\n";
const AFTER: &str = "fn main() {\n    let y = 2;\n}\n";

/// `src/lib.rs` committed, then changed in the work tree to have
/// `let y = 2;` where `let x = 1;` was; its diff shown at `depth`.
fn diff_of_a_change(name: &str, depth: ColorDepth) -> (Repo, Diff) {
    let mut repo = Repo::new(name);
    repo.write("lib.rs", BEFORE.as_bytes());
    repo.commit("Add lib");
    repo.write("lib.rs", AFTER.as_bytes());
    let file = repo.path("lib.rs");
    let caps = caps(depth);
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 60,
        height: 14,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps.clone()), size);
    view.open(&file, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    let mut diff = Diff { view, caps };
    let handle = diff.dispatch("git.diff", json!({ "path": file }));
    assert_eq!(handle["state"], "running", "{handle}");
    diff.settle();
    assert_eq!(
        diff.dispatch("doc.info", json!({}))["path"],
        format!("git:diff:{file}")
    );
    (repo, diff)
}

#[test]
fn an_added_lines_keyword_has_the_tokens_style_and_its_plus_the_marker_style() {
    let (_repo, mut diff) = diff_of_a_change("tui-diff-look-added", ColorDepth::Rgb);
    let keyword = diff.class("token.keyword");
    assert_ne!(keyword, Style::default());
    let (x, y) = diff.find("let y = 2;");
    assert!(
        diff.styles_of("let y")[..3].iter().all(|s| *s == keyword),
        "{:?}",
        diff.styles_of("let y")
    );
    assert_eq!(diff.style(x - 1, y), diff.class("diff.added.marker"));
    assert!(diff.class("diff.added.marker").reverse);
}

#[test]
fn every_cell_of_a_removed_lines_code_has_the_removed_style_and_its_minus_the_marker_style() {
    let (_repo, mut diff) = diff_of_a_change("tui-diff-look-removed", ColorDepth::Rgb);
    let removed = diff.class("diff.removed");
    assert_ne!(removed, Style::default());
    let (x, y) = diff.find("let x = 1;");
    assert!(
        diff.styles_of("let x = 1;").iter().all(|s| *s == removed),
        "{:?}",
        diff.styles_of("let x = 1;")
    );
    assert_eq!(diff.style(x - 1, y), diff.class("diff.removed.marker"));
}

#[test]
fn a_token_on_a_context_line_is_drawn_as_in_a_source_document() {
    let (_repo, mut diff) = diff_of_a_change("tui-diff-look-context", ColorDepth::Rgb);
    let keyword = diff.class("token.keyword");
    let (x, y) = diff.find("fn main() {");
    let context_marker = diff.class("diff.context.marker");
    assert_eq!(diff.style(x - 1, y), context_marker);
    assert_eq!(diff.style(x - 1, y), Style::default());
    assert!(
        diff.styles_of("fn main")[..2].iter().all(|s| *s == keyword),
        "{:?}",
        diff.styles_of("fn main")
    );
    assert_eq!(diff.style(x + 3, y), Style::default());
}

#[test]
fn without_colour_the_markers_are_drawn_reversed_and_no_cell_has_a_colour() {
    let (_repo, mut diff) = diff_of_a_change("tui-diff-look-none", ColorDepth::None);
    let rows = diff.lines();
    for text in ["+    let y = 2;", "-    let x = 1;"] {
        assert!(
            rows.iter().any(|row| row.contains(text)),
            "{text:?} in {rows:#?}"
        );
    }
    let (x, y) = diff.find("let y = 2;");
    assert!(diff.style(x - 1, y).reverse);
    let (x, y) = diff.find("let x = 1;");
    assert!(diff.style(x - 1, y).reverse);
    for y in 0..14 {
        for x in 0..60 {
            assert_eq!(diff.style(x, y).fg, None, "cell {x},{y}");
        }
    }
}
