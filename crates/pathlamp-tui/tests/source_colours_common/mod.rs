//! Shared by the tests of the colours of markdown shown as it is written
//! (markdown 6, markdown-source-colours): a viewer on a virtual client that
//! can draw every attribute, and readers for what it painted.
//!
//! **A place is a place in the file.** A cell shows a character of the file,
//! and which one is asked of the view as a mouse click asks it
//! ([`pathlamp_tui::mouse::source_offset`]). So a character of one view is
//! found in the other by its byte offset, however the rows are.
//!
//! **What a class looks like** is asked of the theme as a run of the
//! rendered view is drawn: `strong`, or `strong+link` for text of that class
//! in a link.
//!
//! Nothing is waited for by time: [`Viewer::settle`] turns the loop until no
//! job runs.
#![allow(dead_code)]

#[path = "../job_gate_common/mod.rs"]
pub mod gate;

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub use gate::read_whole;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_model::{Block, BlockKind, Document};
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_theme::{Style, Theme, Underline};
use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::view::render;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

pub const THEMES: [&str; 2] = ["dark", "light"];

/// Room for all of a test's text, in either view.
pub const TALL: Size = Size {
    width: 80,
    height: 70,
};

/// Far more than any job here takes on a loaded machine.
const GIVE_UP: Duration = Duration::from_secs(60);

/// A terminal that draws every attribute of a style, in `color`.
pub fn caps(color: ColorDepth) -> Caps {
    let overrides = Overrides {
        color: Some(color),
        italic: Some(true),
        underline: Some(UnderlineStyle::Single),
        strikethrough: Some(true),
        osc8: Some(true),
        synchronized_output: Some(false),
        ..Overrides::default()
    };
    detect(&|_| None, &overrides).caps
}

/// A character of the file on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// Where in the file it is.
    pub at: usize,
    pub text: String,
    pub style: Style,
    /// On the row of the cursor, which is drawn bold.
    pub on_cursor: bool,
    /// Under the column cursor, which is there in the cursor mode and in a
    /// selection.
    pub at_cursor: bool,
    pub cell: (u16, u16),
}

pub struct Viewer {
    pub view: EventLoop,
    pub dir: PathBuf,
    /// The session's `doc.*` and `sym.*` events.
    events: [Receiver<Published>; 2],
    size: Size,
    _tmp: tempfile::TempDir,
}

/// A viewer in `caps` over the files `files` of a new directory, showing
/// the first; `prepare` is given the session before anything is opened.
pub fn viewer_prepared(
    files: &[(&str, &str)],
    caps: Caps,
    size: Size,
    prepare: impl FnOnce(&mut pathlamp_core::Session),
) -> Viewer {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-source-colours-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut session = gate::session();
    let bus = session.registry().bus();
    let events = ["doc.*", "sym.*"].map(|names| bus.subscribe_in_process(names));
    prepare(&mut session);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(dir.join(files[0].0).to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    read_whole(&mut view);
    Viewer {
        view,
        dir,
        events,
        size,
        _tmp: tmp,
    }
}

/// A viewer in 24-bit colour on `text` saved as `doc.md`.
pub fn viewer(text: &str, size: Size) -> Viewer {
    viewer_prepared(&[("doc.md", text)], caps(ColorDepth::Rgb), size, |_| {})
}

/// [`viewer`], switched to the text as it is written.
pub fn written(text: &str, size: Size) -> Viewer {
    let mut v = viewer(text, size);
    v.write_out();
    v
}

impl Viewer {
    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        gate::ok(&mut self.view, method, params)
    }

    pub fn press(&mut self, notations: &[&str]) {
        for notation in notations {
            let key = pathlamp_keymap::parse(notation).unwrap();
            self.view.sender().send(Event::Key(key)).unwrap();
        }
        self.ok("job.list", json!({}));
    }

    pub fn write_out(&mut self) {
        self.ok("view.format", json!({"enabled": false}));
    }

    pub fn render(&mut self) {
        self.ok("view.format", json!({"enabled": true}));
    }

    pub fn save(&mut self, text: &str) {
        std::fs::write(self.dir.join("doc.md"), text).unwrap();
    }

    pub fn go_to(&mut self, line: usize) {
        self.ok("view.cursor", json!({"line": line}));
    }

    /// Shows the built-in theme `name` from now on.
    pub fn theme(&mut self, name: &str) {
        let theme = Theme::builtin(name).unwrap();
        self.view.view_mut().set_theme(theme);
        self.view.draw().unwrap();
    }

    /// Turns the loop until no job runs and none was started by what the
    /// last one left.
    pub fn settle(&mut self) {
        let started = Instant::now();
        let (mut quiet, mut before) = (0, Vec::new());
        while quiet < 2 {
            assert!(started.elapsed() < GIVE_UP, "a job never ended");
            let running = |job: &Value| job["state"] == "running";
            // A job may begin and end within the turns of one look, and what
            // it leaves is taken later: a look that has a new job is not quiet.
            let jobs = self.jobs(None);
            let ids: Vec<Value> = jobs.iter().map(|job| job["job"].clone()).collect();
            let is_new = std::mem::replace(&mut before, ids) != before;
            if is_new || jobs.iter().any(running) {
                quiet = 0;
                std::thread::yield_now();
            } else {
                quiet += 1;
            }
        }
    }

    /// The jobs there have been, of `command` or all.
    pub fn jobs(&mut self, command: Option<&str>) -> Vec<Value> {
        let jobs = self.ok("job.list", json!({}))["jobs"].clone();
        let jobs = jobs.as_array().unwrap().iter();
        jobs.filter(|job| command.is_none_or(|command| job["command"] == command))
            .cloned()
            .collect()
    }

    /// How many colouring jobs there have been.
    pub fn colourings(&mut self) -> usize {
        self.jobs(Some("doc.highlight")).len()
    }

    /// The `doc.*` and `sym.*` events since this was last asked.
    pub fn events(&mut self) -> Vec<Published> {
        self.events.iter().flat_map(Receiver::try_iter).collect()
    }

    pub fn screen(&mut self) -> Vec<String> {
        gate::rows(&mut self.view)
    }

    /// The markdown document the session has, with the links found.
    pub fn document(&mut self) -> Arc<Document> {
        let session = self.view.session_mut();
        session.current_document().unwrap()
    }

    /// The style each cell of the screen was last painted in.
    pub fn grid(&self) -> Vec<Vec<Style>> {
        let row = |y| (0..self.size.width).map(move |x| self.style((x, y)));
        (0..self.size.height).map(|y| row(y).collect()).collect()
    }

    pub fn style(&self, (x, y): (u16, u16)) -> Style {
        self.view.front_end().style_at(x, y).unwrap()
    }

    /// The cells of the screen that show something of the file, in the
    /// order of the screen, as they were painted. A tab has several, and a
    /// wide character is its first.
    pub fn cells(&mut self) -> Vec<Drawn> {
        let info = self.ok("view.info", json!({}));
        let place = self.ok("view.cursor", json!({}));
        let cursor = place["index"].as_u64().unwrap();
        let cursor = (cursor + 1).checked_sub(info["top"].as_u64().unwrap());
        let size = self.size;
        let shown = render(self.view.view_mut(), size);
        let mut drawn: Vec<Drawn> = Vec::new();
        for y in 1..size.height - 1 {
            let mut wide = 0;
            for x in 0..size.width {
                if wide > 0 {
                    wide -= 1;
                    continue;
                }
                let Some(at) = source_offset(self.view.view_mut(), x + 1, y + 1) else {
                    continue;
                };
                let text = shown[(x, y)].symbol().to_owned();
                wide = pathlamp_text::width_of(&text, Default::default()).saturating_sub(1);
                drawn.push(Drawn {
                    at,
                    text,
                    style: self.style((x, y)),
                    on_cursor: cursor == Some(u64::from(y)),
                    at_cursor: place["offset"].as_u64() == Some(at as u64),
                    cell: (x, y),
                });
            }
        }
        drawn
    }

    /// The characters on the screen by their place in the file.
    pub fn drawn(&mut self) -> BTreeMap<usize, Drawn> {
        let mut drawn = BTreeMap::new();
        for cell in self.cells() {
            drawn.entry(cell.at).or_insert(cell);
        }
        drawn
    }

    /// The styles of the characters of `needle`, which is in `text`, the
    /// file, once and is on the screen whole.
    #[track_caller]
    pub fn styles_of(&mut self, text: &str, needle: &str) -> Vec<Style> {
        let drawn = self.drawn();
        let place = place_of(text, needle);
        let at = needle.char_indices().map(|(at, _)| place.start + at);
        at.map(|at| match drawn.get(&at) {
            Some(drawn) => drawn.style,
            None => panic!("{needle:?} is not all on the screen: {:#?}", self.screen()),
        })
        .collect()
    }
}

/// Where `needle` is in `text`, which has it once.
#[track_caller]
pub fn place_of(text: &str, needle: &str) -> Range<usize> {
    let mut found = text.match_indices(needle).map(|(at, _)| at);
    let at = found.next();
    let at = at.unwrap_or_else(|| panic!("{needle:?} is not in the text"));
    assert_eq!(found.next(), None, "{needle:?} is in the text twice");
    at..at + needle.len()
}

/// The look of `class` in `theme`: a class of the theme, `+link` after it
/// for text in a link, or `plain`.
pub fn look(theme: &str, class: &str) -> Style {
    let theme = Theme::builtin(theme).unwrap();
    match class.strip_suffix("+link") {
        Some(class) => theme.resolve_run(class, true),
        None if class == "plain" => theme.resolve("text"),
        None => theme.resolve(class),
    }
}

/// `style` on the row of the cursor.
pub fn on_cursor(style: Style) -> Style {
    Style {
        bold: true,
        ..style
    }
}

/// Whether nothing of `style` can be seen on a blank.
fn is_blank(drawn: &Drawn) -> bool {
    let style = drawn.style;
    let bare = Style {
        fg: None,
        bold: false,
        italic: false,
        ..style
    };
    drawn.text.trim().is_empty() && bare == Style::default()
}

/// `v` shows the file `text` as it is written, and what is on the screen of
/// it has the look of the last of `pieces` it is in, and else is plain. A
/// piece is text that the file has once, and a class ([`look`]).
#[track_caller]
pub fn assert_painted(v: &mut Viewer, theme: &str, text: &str, pieces: &[(&str, &str)]) {
    assert_painted_over(v, theme, text, pieces, &[]);
}

/// [`assert_painted`] where the characters in `reversed`, places in the
/// file, are reversed over what they look like, and no others but the one
/// under the column cursor. Where that one is reversed already its bold and
/// its underline are flipped, as in any file.
#[track_caller]
pub fn assert_painted_over(
    v: &mut Viewer,
    theme: &str,
    text: &str,
    pieces: &[(&str, &str)],
    reversed: &[Range<usize>],
) {
    assert_painted_at(v, theme, text, &places_of(text, pieces), reversed);
}

/// A place in a file and the class of what is there ([`look`]).
pub type Place = (Range<usize>, String);

/// The place of each of `pieces`, which `text` has once.
#[track_caller]
pub fn places_of(text: &str, pieces: &[(&str, &str)]) -> Vec<Place> {
    let place = |&(needle, class): &(&str, &str)| (place_of(text, needle), class.to_owned());
    pieces.iter().map(place).collect()
}

/// [`assert_painted_over`] of pieces that are told by their places.
#[track_caller]
pub fn assert_painted_at(
    v: &mut Viewer,
    theme: &str,
    text: &str,
    places: &[Place],
    reversed: &[Range<usize>],
) {
    let mut wrong = Vec::new();
    for drawn in v.cells() {
        let of = places.iter().rev().find(|(at, _)| at.contains(&drawn.at));
        let class = of.map_or("plain", |(_, class)| class.as_str());
        let mut expected = look(theme, class);
        if drawn.on_cursor {
            expected = on_cursor(expected);
        }
        expected.reverse = reversed.iter().any(|place| place.contains(&drawn.at));
        if drawn.at_cursor && expected.reverse {
            expected.bold = !expected.bold;
            expected.underline = match expected.underline {
                Underline::None => Underline::Single,
                _ => Underline::None,
            };
        }
        expected.reverse |= drawn.at_cursor;
        let blank = of.is_none() && !expected.reverse && is_blank(&drawn);
        if drawn.style != expected && !blank {
            let line = text[..drawn.at].matches('\n').count() + 1;
            wrong.push(format!(
                "line {line}: {:?} should be {class}: {:?}",
                drawn.text, drawn.style
            ));
        }
    }
    let shown: Vec<_> = wrong.iter().take(12).collect();
    assert!(
        wrong.is_empty(),
        "{} cells in {theme}: {shown:#?}\n{:#?}",
        wrong.len(),
        v.screen()
    );
}

/// Every character of `text` but its line endings is on the screen of `v`.
#[track_caller]
pub fn assert_all_shown(v: &mut Viewer, text: &str) {
    let drawn = v.drawn();
    for (at, c) in text.char_indices().filter(|(_, c)| c.is_ascii_graphic()) {
        assert!(
            drawn.contains_key(&at),
            "{c:?} at {at} is not on the screen"
        );
    }
}

/// In both themes the file `text`, shown whole as it is written, is painted
/// by `pieces` ([`assert_painted`]), and as the rendered view paints it
/// ([`differences`]).
#[track_caller]
pub fn assert_colours(text: &str, pieces: &[(&str, &str)]) {
    assert_colours_at(text, &places_of(text, pieces), |_, _| {});
}

/// [`assert_colours`] of pieces that are told by their places. In each theme
/// `and` looks at the rendered view too.
#[track_caller]
pub fn assert_colours_at(text: &str, places: &[Place], mut and: impl FnMut(&mut Viewer, &str)) {
    let mut v = written(text, TALL);
    let mut rendered = viewer(text, TALL);
    for v in [&mut v, &mut rendered] {
        v.settle();
        // No piece is on the cursor's row, which is all bold.
        v.ok("view.goto", json!({"target": "bottom"}));
    }
    assert_all_shown(&mut v, text);
    for theme in THEMES {
        v.theme(theme);
        rendered.theme(theme);
        assert_painted_at(&mut v, theme, text, places, &[]);
        and(&mut rendered, theme);
        let (compared, differences) = differences(&mut rendered, &mut v);
        assert!(compared > 0, "the views have nothing in common");
        assert!(differences.is_empty(), "{theme}: {differences:#?}");
    }
}

/// The characters that both screens draw, `rendered` of the document
/// rendered and `source` of the same file as it is written: how many there
/// are, and those that look different.
///
/// A character of the one is found in the other by its place in the file: a
/// cell that shows a character of the file knows its byte offset. It is
/// drawn by both when the cells of that offset show the same character; a
/// `•`, an entity's character or a frame's line is not in the file as it is
/// drawn. Of cells side by side with one offset only the first counts: the
/// frame of a fence and the language in it are all at the start of the fence
/// line. Left out are the cells of a table and a drawn diagram, and the
/// label of an alert, whose place the document does not have; and the rows
/// of the two cursors, drawn bold.
pub fn differences(rendered: &mut Viewer, source: &mut Viewer) -> (usize, Vec<String>) {
    let document = source.document();
    let mut left_out = Vec::new();
    places_left_out(document.text.text(), &document.blocks, &mut left_out);
    let there = source.drawn();
    let mut compared = 0;
    let mut different = Vec::new();
    let mut cells = rendered.cells();
    cells.dedup_by_key(|cell| (cell.cell.1, cell.at));
    for here in cells {
        let Some(there) = there.get(&here.at) else {
            continue;
        };
        let out = left_out.iter().any(|place| place.contains(&here.at));
        if out || here.on_cursor || there.on_cursor || here.text != there.text {
            continue;
        }
        compared += 1;
        if here.style != there.style {
            different.push(format!(
                "{:?} at {}: rendered {:?}, as written {:?}",
                here.text, here.at, here.style, there.style
            ));
        }
    }
    (compared, different)
}

fn places_left_out(text: &str, blocks: &[Block], out: &mut Vec<Range<usize>>) {
    for block in blocks {
        let place = block.source.start.offset..block.source.end.offset;
        match &block.kind {
            BlockKind::Table { .. } => out.push(place),
            BlockKind::Code { lang, .. } if lang.as_deref() == Some("mermaid") => out.push(place),
            BlockKind::Alert { .. } => {
                let line = text[place.clone()].find('\n').unwrap_or(place.len());
                out.push(place.start..place.start + line);
            }
            _ => {}
        }
        places_left_out(text, &block.children, out);
    }
}
