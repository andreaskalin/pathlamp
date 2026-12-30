//! Whatever is done with a document that has images, formulas, diagrams and
//! tables, while files change and are read late, it is shown in the end as a
//! viewer that is opened then shows it: the same rows, links and pictures, at
//! the same places.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::time::{Duration, Instant};

use pathlamp_core::{ImageStep, Session};
use pathlamp_layout::Glyphs;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::draw_common::*;
use crate::drawn_search_common::{cursor_mode, reload};
use crate::image_common::*;
use crate::inside;
use crate::mouse_common::no_watch::unwatched;

const FILES: [&str; 3] = ["a.png", "b.png", "sub/c.png"];

/// What a file may have: a picture of a colour and a size, or none.
const CONTENTS: [Option<(&str, (u32, u32))>; 6] = [
    Some(("red.png", (60, 40))),
    Some(("green.png", (200, 120))),
    Some(("blue.png", (700, 100))),
    Some(("gold.png", (95, 330))),
    Some(("pink.png", (430, 900))),
    None,
];

/// What the first line and the others of a part begin with.
type Around = (&'static str, &'static str);

#[derive(Debug, Clone, Copy)]
enum Part {
    Text(usize),
    /// An image of a file on a line of its own, within a link or not, with a
    /// line above it and one below it or not.
    Image(usize, bool, bool, bool, Around),
    /// Two in a paragraph.
    Images(usize, usize, Around),
    Formula(Around),
    Diagram(Around),
    /// With an image, a link and a formula in its cells.
    Table(usize),
    /// Within its lines.
    Sentence(usize),
}

fn image_of(file: usize, linked: bool) -> String {
    let image = format!("![alt {file}]({})", FILES[file]);
    if linked {
        format!("[{image}](other.md)")
    } else {
        image
    }
}

fn text_of(parts: &[Part]) -> String {
    let part = |part: &Part| match *part {
        Part::Text(n) => format!("the words of paragraph {n}, a [link](third.md) too\n"),
        Part::Image(file, linked, above, below, (first, others)) => {
            let above = if above { "a line above\n" } else { "" };
            let below = if below { "\na line below" } else { "" };
            let image = image_of(file, linked);
            inside(&format!("{above}{image}{below}"), first, others)
        }
        Part::Images(one, two, (first, others)) => {
            let (one, two) = (image_of(one, false), image_of(two, true));
            inside(&format!("{one}\nbetween\n{two}"), first, others)
        }
        Part::Formula((first, others)) => inside("$$\nx^2 + y\n$$", first, others),
        Part::Diagram((first, others)) => inside(&fenced(AB), first, others),
        Part::Table(file) => format!(
            "| {} | [link](other.md) |\n|---|---|\n| $x^2$ | words |\n",
            image_of(file, false)
        ),
        Part::Sentence(file) => format!("so {} is $y$\n", image_of(file, false)),
    };
    let parts: Vec<_> = parts.iter().map(part).collect();
    parts.join("\n")
}

#[derive(Debug, Clone)]
enum Step {
    Scroll(i64),
    Cursor(usize),
    Column(bool),
    Resize(u16, u16),
    /// The table of contents beside the document.
    Pane,
    PaneWidth(u16),
    /// An option of the view, turned to what it is not.
    Toggle(usize),
    /// `=`.
    Written,
    /// A file is given another content, or taken away, and all is read again.
    File(usize, usize),
    /// A paragraph more at the start of the document.
    Reload,
    Tab,
    /// The readers wait at a file, or go on.
    Hold(usize, bool),
    LetGo,
    Turns(usize),
}

const OPTIONS: [&str; 3] = ["view.images", "view.draw", "view.join_lines"];

fn step() -> impl Strategy<Value = Step> {
    let file = 0..FILES.len();
    prop_oneof![
        3 => (-20..30i64).prop_map(Step::Scroll),
        2 => (1..60usize).prop_map(Step::Cursor),
        1 => any::<bool>().prop_map(Step::Column),
        4 => (12..90u16, 6..50u16).prop_map(|(width, height)| Step::Resize(width, height)),
        1 => Just(Step::Pane),
        1 => (4..40u16).prop_map(Step::PaneWidth),
        3 => (0..OPTIONS.len()).prop_map(Step::Toggle),
        1 => Just(Step::Written),
        4 => (file.clone(), 0..CONTENTS.len()).prop_map(|(file, new)| Step::File(file, new)),
        1 => Just(Step::Reload),
        1 => Just(Step::Tab),
        3 => (file, any::<bool>()).prop_map(|(file, size)| Step::Hold(file, size)),
        2 => Just(Step::LetGo),
        2 => (1..8usize).prop_map(Step::Turns),
    ]
}

fn content(new: usize) -> Option<Vec<u8>> {
    CONTENTS[new].map(|(colour, size)| image(colour, size))
}

struct Walk {
    v: Viewer,
    door: Door,
    text: String,
    size: (u16, u16),
    /// The columns of the pane, when it is open.
    pane: Option<u16>,
    options: [bool; 3],
    written: bool,
    held: bool,
}

impl Walk {
    fn new(parts: &[Part], size: (u16, u16)) -> Walk {
        let text = text_of(parts);
        let door = Door::default();
        let files = [0, 1, 3].map(|n| content(n).unwrap());
        let files: Vec<_> = FILES.into_iter().zip(files).collect();
        let mut v = viewer_of(&text, &files, size, &door);
        // As the options are at first.
        let options = OPTIONS.map(|name| {
            let value = ok(&mut v.view, "config.get", json!({"name": name}));
            value.as_bool().unwrap()
        });
        Walk {
            v,
            door,
            text,
            size,
            pane: None,
            options,
            written: false,
            held: false,
        }
    }

    /// Lets what is under way come, as far as nothing holds it.
    fn settle(&mut self) {
        if self.held {
            some_turns(&mut self.v.view);
        } else {
            settle(&mut self.v.view);
        }
    }

    fn take(&mut self, step: &Step) {
        let lines = self.text.lines().count();
        let view = &mut self.v.view;
        match *step {
            Step::Scroll(count) => {
                ok(view, "view.scroll", json!({"unit": "line", "count": count}));
            }
            Step::Cursor(line) => {
                ok(view, "view.cursor", json!({"line": line.min(lines)}));
            }
            Step::Column(on) => cursor_mode(view, on),
            Step::Resize(width, height) => {
                self.size = (width, height);
                resize(view, width, height);
            }
            Step::Pane => {
                if self.pane.take().is_some() {
                    ok(view, "pane.close", json!({"name": "toc"}));
                } else {
                    self.pane = Some(32);
                    open_pane(view, 32);
                }
            }
            Step::PaneWidth(width) => {
                if let Some(now) = &mut self.pane {
                    *now = width;
                    ok(view, "pane.resize", json!({"name": "toc", "width": width}));
                }
            }
            Step::Toggle(option) => {
                let on = &mut self.options[option];
                *on = !*on;
                let value = json!({"name": OPTIONS[option], "value": *on});
                ok(view, "config.set", value);
            }
            Step::Written => {
                self.written = !self.written;
                key(view, "=");
            }
            Step::File(file, new) => {
                let path = self.v.dir.path().join(FILES[file]);
                match content(new) {
                    Some(bytes) => write(&path, &bytes),
                    // It may be gone already.
                    None => drop(std::fs::remove_file(&path)),
                }
                reload(&mut self.v, &self.text);
            }
            Step::Reload => {
                self.text = format!("one more paragraph\n\n{}", self.text);
                reload(&mut self.v, &self.text);
            }
            Step::Tab => key(view, "tab"),
            Step::Hold(file, size) => {
                let step = if size {
                    ImageStep::Size
                } else {
                    ImageStep::Picture
                };
                self.door.hold(FILES[file], step);
                self.held = true;
            }
            Step::LetGo => {
                self.door.let_all_go();
                self.held = false;
            }
            Step::Turns(count) => {
                for _ in 0..count {
                    ok(view, "job.list", json!({}));
                }
            }
        }
    }

    /// A viewer of the same file that is opened now, with the same options, on
    /// a screen and beside a pane as this one's.
    fn fresh(&self) -> EventLoop {
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        unwatched(&mut session);
        for (name, on) in OPTIONS.iter().zip(self.options) {
            let value = json!({"name": name, "value": on});
            session.dispatch("config.set", value).unwrap();
        }
        let client = Client::new_virtual(of_pictures(caps(true)));
        let (width, height) = self.size;
        let mut view = EventLoop::new(session, client, Size { width, height });
        let path: &Path = &self.v.path;
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        if let Some(width) = self.pane {
            open_pane(&mut view, width);
        }
        if self.written {
            key(&mut view, "=");
        }
        settle(&mut view);
        view
    }

    fn end(mut self) -> Result<(), TestCaseError> {
        self.take(&Step::LetGo);
        self.settle();
        let mut fresh = self.fresh();
        let view = &mut self.v.view;
        cursor_mode(view, false);
        // Where the reader is, and then all of the document from its start.
        assert_same(view, &mut fresh, None)?;
        let mut at = 0;
        loop {
            let top = assert_same(view, &mut fresh, Some(at))?;
            if top < at {
                return Ok(());
            }
            at += u64::from(self.size.1).saturating_sub(2).max(1);
        }
    }
}

/// Checks that both show the same from row `at` of the document on, or from
/// where `view` is; the row at the top then. It is tried anew for a time: no job
/// may run and an image still be to come, since the reader of a job that was not
/// wanted any more has to end first, and a room that comes moves the rows.
fn assert_same(
    view: &mut EventLoop,
    fresh: &mut EventLoop,
    at: Option<u64>,
) -> Result<u64, TestCaseError> {
    let begun = Instant::now();
    loop {
        if let Some(at) = at {
            scroll_to(view, at);
            settle(view);
        }
        let from = top(view);
        scroll_to(fresh, at.unwrap_or(from));
        settle(fresh);
        let (seen, right) = (all_seen(view), all_seen(fresh));
        let tops = (top(view), top(fresh));
        let is_same = seen == right && tops.0 == tops.1;
        if !is_same && begun.elapsed() < Duration::from_secs(5) {
            some_turns(view);
            continue;
        }
        prop_assert_eq!(tops.0, tops.1, "the row at the top, for {:?}", at);
        prop_assert_eq!(seen, right, "from row {:?}", at);
        return Ok(tops.0);
    }
}

fn open_pane(view: &mut EventLoop, width: u16) {
    ok(view, "pane.open", json!({"name": "toc", "focus": false}));
    ok(view, "pane.resize", json!({"name": "toc", "width": width}));
}

type Seen = (Vec<String>, Vec<(u64, u16, u16, [u16; 4])>, Value);

/// The rows of the screen, the pictures there, byte for byte, and the links
/// with the cells of their hints.
fn all_seen(view: &mut EventLoop) -> Seen {
    let size = view.view_mut().size().unwrap();
    // Which looks at the cells under each of them.
    images_on(view);
    let screen = render_screen(view.view_mut(), size);
    let mut pictures: Vec<_> = screen
        .pictures()
        .iter()
        .map(|placement| {
            let mut hasher = DefaultHasher::new();
            placement.picture.png().hash(&mut hasher);
            let part = placement.part;
            let part = [part.x, part.y, part.cols, part.rows];
            (hasher.finish(), placement.x, placement.y, part)
        })
        .collect();
    pictures.sort_unstable();
    let rows = body(view);
    let hints = dispatch(view, "hints.show", json!({})).unwrap_or_default();
    let labels = body(view);
    let _ = dispatch(view, "hints.cancel", json!({}));
    (rows, pictures, json!([hints, labels]))
}

fn parts() -> impl Strategy<Value = Vec<Part>> {
    let file = || 0..FILES.len();
    let around =
        || prop::sample::select(vec![("", ""), ("- ", "  "), ("> ", "> "), ("- > ", "  > ")]);
    let flag = any::<bool>;
    let image = (file(), flag(), flag(), flag(), around());
    let part = prop_oneof![
        3 => (0..9usize).prop_map(Part::Text),
        5 => image.prop_map(|(f, linked, a, b, around)| Part::Image(f, linked, a, b, around)),
        2 => (file(), file(), around()).prop_map(|(a, b, around)| Part::Images(a, b, around)),
        1 => around().prop_map(Part::Formula),
        1 => around().prop_map(Part::Diagram),
        1 => file().prop_map(Part::Table),
        1 => file().prop_map(Part::Sentence),
    ];
    prop::collection::vec(part, 1..9)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        max_shrink_iters: 200,
        ..ProptestConfig::default()
    })]

    #[test]
    fn in_the_end_it_is_shown_as_a_viewer_opened_then_shows_it(
        parts in parts(),
        size in (20..90u16, 8..50u16),
        steps in prop::collection::vec(step(), 1..14),
    ) {
        let mut walk = Walk::new(&parts, size);
        // The premise: there is an image that has a picture, if there is one at
        // all that may have one.
        let has_one = |part: &Part| matches!(part, Part::Image(..) | Part::Images(..));
        if parts.iter().any(has_one) {
            let mut fresh = walk.fresh();
            resize(&mut fresh, 90, 200);
            settle(&mut fresh);
            let files = files_on(&mut fresh);
            prop_assert!(files.iter().any(|file| file != FORMULA), "{files:?}");
        }
        for step in &steps {
            walk.take(step);
            // Nothing is wrong with what is seen on the way, and the cursor is
            // on the screen.
            images_on(&mut walk.v.view);
            let (row, top) = rows_now(&mut walk.v.view);
            let seen = top..top + u64::from(walk.size.1.max(3)) - 2;
            prop_assert!(seen.contains(&row), "after {step:?}: {row} is not in {seen:?}");
        }
        walk.settle();
        walk.end()?;
    }
}
