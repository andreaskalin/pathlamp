//! Whatever a reader does, every part of a picture on the terminal lies in the
//! room of its formula, is of a formula that the document has now, and is in
//! the ink and for the cells of now; and once all is drawn no formula that is
//! seen is without its own.
//!
//! Where a room is say the paragraphs before and after each formula, by their
//! numbers. The first of them has a formula within its line too, whose cells are
//! right after the words before it. A step is first looked at with the workers held, so what is on the
//! screen then is what was there before, and then with all drawn. What is
//! drawn over a room is `pictures/property.rs`'s to look at.

use std::ops::Range;

use pathlamp_term::Background;
use pathlamp_term::query::Rgb;
use pathlamp_theme::Theme;
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::terminal::{Shown, fingerprint};
use crate::viewer::{
    DARK_GREY, LARGE, LIGHT_GREY, SIZE, SMALL, Setup, TOLD, Viewer, caps, in_line, look, right,
};

/// None wider than a dozen cells, so each fits its room in every step. Some
/// have one size and some are taller than their source.
const FORMULAS: [&str; 7] = [
    "a",
    "b^2",
    "\\frac{a}{b}",
    "\\sqrt{x}",
    "\\sum_{i=0}^n i",
    "\\begin{matrix}a\\\\b\\\\c\\\\d\\end{matrix}",
    "\\frac{\\frac{a}{b}}{c}",
];

/// Those within a line, some of them also in [`FORMULAS`], none wider than
/// five cells.
const IN_LINES: [&str; 5] = ["a", "b^2", "\\sqrt{x}", "x_1", "f(x)"];

/// The words before such a formula, after the number of its paragraph.
const BEFORE: &str = " so ";

/// Fewer columns than each room needs beside line numbers, in a quote.
const NARROW: usize = 30;

const CELLS: [(u16, u16); 4] = [SMALL, LARGE, (10, 20), (9, 18)];

const FOREGROUNDS: [Option<Rgb>; 3] = [
    None,
    Some(TOLD),
    Some(Rgb {
        r: 90,
        g: 10,
        b: 170,
    }),
];

/// The colour of a formula in a theme, and what that is as an ink.
const CLASSES: [(&str, Option<Rgb>); 3] = [
    ("green", None),
    (
        "#405060",
        Some(Rgb {
            r: 0x40,
            g: 0x50,
            b: 0x60,
        }),
    ),
    ("white", None),
];

/// A formula of the document: its place in [`FORMULAS`], how it stands in the
/// text, and the place in [`IN_LINES`] of the one in the line above it.
#[derive(Debug, Clone, Copy)]
struct Part {
    formula: usize,
    form: usize,
    within: usize,
}

/// What the lines of a part begin with, the first and the others, and what is
/// around the formula.
const FORMS: [(&str, &str, &str, &str); 4] = [
    ("", "", "$$\n", "\n$$"),
    ("", "", "```math\n", "\n```"),
    ("> ", "> ", "$$", "$$"),
    ("- ", "  ", "$$\n", "\n$$"),
];

/// The part `n` of a document whose name is `name`.
fn text_of(name: &str, parts: &[Part]) -> String {
    let part = |(n, part): (usize, &Part)| -> String {
        let (first, others, before, after) = FORMS[part.form];
        let tex = FORMULAS[part.formula];
        let within = IN_LINES[part.within];
        let lines =
            format!("Above{name}{n}.{BEFORE}${within}$\n\n{before}{tex}{after}\n\nBelow{name}{n}.");
        let lines = lines.lines().enumerate();
        let lines = lines.map(|(at, line)| {
            let line = format!("{}{line}", if at == 0 { first } else { others });
            format!("{}\n", line.trim_end())
        });
        lines.chain(["\n".to_owned()]).collect()
    };
    let parts: String = parts.iter().enumerate().map(part).collect();
    format!("# Heading {name}\n\n[a link](other.md)\n\n{parts}# End\n")
}

#[derive(Debug, Clone)]
enum Step {
    /// One that leaves the document in sight, if it does anything.
    Command(&'static str, Value),
    Key(&'static str),
    /// Something is drawn over the document, or not any more.
    Over(&'static str, Value),
    Bare,
    Written(bool),
    Draw(bool),
    Search(&'static str),
    Clear,
    Reload(Vec<Part>),
    Other,
    Cell(usize),
    Foreground(usize),
    Background(bool),
    Class(usize),
}

fn any_parts(count: Range<usize>) -> impl Strategy<Value = Vec<Part>> {
    let part = (0..FORMULAS.len(), 0..FORMS.len(), 0..IN_LINES.len());
    let part = part.prop_map(|(formula, form, within)| Part {
        formula,
        form,
        within,
    });
    prop::collection::vec(part, count)
}

fn any_step() -> impl Strategy<Value = Step> {
    let command = |method, params| Just(Step::Command(method, params));
    let scroll = (
        prop::sample::select(vec!["line", "half_page", "page"]),
        -9..12i32,
    )
        .prop_map(|(unit, count)| {
            let count = if unit == "line" {
                count
            } else {
                count.signum()
            };
            Step::Command("view.scroll", json!({"unit": unit, "count": count}))
        });
    let goto = (1..90usize).prop_map(|line| {
        let params = json!({"target": "line", "value": line});
        Step::Command("view.goto", params)
    });
    let cursor = (1..90usize).prop_map(|line| Step::Command("view.cursor", json!({"line": line})));
    let resize = (62..=80u16, 5..=24u16).prop_map(|(width, height)| {
        let size = json!({"width": width, "height": height});
        Step::Command("view.resize", size)
    });
    let pane = prop::sample::select(vec!["dir", "toc", "history"])
        .prop_map(|name| Step::Command("pane.toggle", json!({"name": name})));
    let kinds = vec!["command", "files", "headings", "lines", "search"];
    let prompt = prop::sample::select(kinds)
        .prop_map(|kind| Step::Over("prompt.open", json!({"kind": kind})));
    let typed = prop::sample::select(vec!["a", "frac", "view.s"])
        .prop_map(|text| Step::Over("prompt.edit", json!({"action": "insert", "text": text})));
    let numbers = any::<bool>().prop_map(|on| {
        let params = json!({"name": "view.line_numbers", "value": on});
        Step::Command("config.set", params)
    });
    let find = prop::sample::select(vec!["a", "frac", "Below", "matrix", "nowhere"]);
    prop_oneof![
        8 => scroll,
        3 => goto,
        2 => cursor,
        4 => resize,
        3 => pane,
        1 => numbers,
        1 => prop::sample::select(vec!["j", "k", "v", "esc"]).prop_map(Step::Key),
        3 => prompt,
        2 => typed,
        1 => Just(Step::Over("hints.show", json!({}))),
        4 => Just(Step::Bare),
        2 => any::<bool>().prop_map(Step::Written),
        1 => any::<bool>().prop_map(Step::Draw),
        2 => find.prop_map(Step::Search),
        2 => Just(Step::Clear),
        4 => any_parts(1..9).prop_map(Step::Reload),
        2 => Just(Step::Other),
        1 => command("help.open", json!({})),
        1 => command("search.filter_lines", json!({"pattern": "Above"})),
        3 => command("nav.back", json!({})),
        1 => command("nav.forward", json!({})),
        1 => command("view.redraw", json!({})),
        3 => (0..CELLS.len()).prop_map(Step::Cell),
        2 => (0..FOREGROUNDS.len()).prop_map(Step::Foreground),
        1 => any::<bool>().prop_map(Step::Background),
        2 => (0..CLASSES.len()).prop_map(Step::Class),
    ]
}

/// A cell of the screen, which may be above it, if it is known.
type Place = Option<(i64, i64)>;

/// The viewer, and what the steps have made of it.
struct Walk {
    viewer: Viewer,
    /// The formulas of `doc.md`, and of `other.md`.
    parts: [Vec<Part>; 2],
    cell: usize,
    foreground: usize,
    light: bool,
    class: usize,
    /// Whether something may be drawn over the document.
    covered: bool,
    /// Whether formulas may be shown as their source.
    opened: bool,
    draw: bool,
    written: [bool; 2],
    /// The document shown when it was last looked at.
    shown: Option<usize>,
}

impl Walk {
    fn new(parts: Vec<Part>, other: Vec<Part>) -> Walk {
        let viewer = Viewer::drawn(&text_of("", &parts), Setup::default());
        viewer.write("other.md", &text_of("x", &other));
        Walk {
            viewer,
            parts: [parts, other],
            cell: 0,
            foreground: 1,
            light: false,
            class: 2,
            covered: false,
            opened: false,
            draw: true,
            written: [false; 2],
            shown: Some(0),
        }
    }

    /// The ink there is now.
    fn ink(&self) -> Rgb {
        let grey = if self.light { DARK_GREY } else { LIGHT_GREY };
        let told = FOREGROUNDS[self.foreground].unwrap_or(grey);
        CLASSES[self.class].1.unwrap_or(told)
    }

    /// The document shown, 0 or 1, or `None` for one without formulas.
    fn document(&mut self) -> Option<usize> {
        // The current one is the directory while its pane has the focus.
        let panes = self.viewer.run("pane.list", json!({}));
        if panes["focus"] != "dir" {
            self.shown = self.current();
        }
        self.shown
    }

    /// Gives the focus to the document, of which the next command is to be.
    fn focus(&mut self) {
        let _ = self
            .viewer
            .try_run("pane.focus", json!({"name": "document"}));
    }

    fn current(&mut self) -> Option<usize> {
        let info = self.viewer.run("doc.info", json!({}));
        if info["kind"] != "markdown" {
            return None;
        }
        let path = info["path"].as_str().unwrap().to_owned();
        let is = |name: &str| path.ends_with(&format!("/{name}"));
        ["doc.md", "other.md"].iter().position(|name| is(name))
    }

    /// The terminal is told of, with the theme for its background.
    fn answer(&mut self) {
        let base = if self.light { "light" } else { "dark" };
        let class = CLASSES[self.class].0;
        let theme = format!("base = \"{base}\"\n[classes.\"math.block\"]\nfg = \"{class}\"\n");
        let mut caps = caps(CELLS[self.cell]);
        if self.light {
            caps.background = Background::Light;
        }
        let theme = Theme::from_toml(&theme).unwrap();
        self.viewer.set_theme(theme);
        self.viewer.answer(&caps, FOREGROUNDS[self.foreground]);
    }

    /// Takes away whatever is drawn over the document.
    fn bare(&mut self) {
        for method in ["prompt.abort", "hints.cancel"] {
            let _ = self.viewer.try_run(method, json!({}));
        }
        self.covered = false;
    }

    fn play(&mut self, step: &Step) {
        match step {
            Step::Command(method, params) => {
                if !method.starts_with("view.") && !method.starts_with("pane.") {
                    self.focus();
                }
                // Refused where there is nothing to go to, or for a prompt.
                let _ = self.viewer.try_run(method, params.clone());
            }
            Step::Key(key) => {
                if !self.covered {
                    self.viewer.run("keys.feed", json!({"keys": key}));
                }
            }
            Step::Over(method, params) => {
                self.covered = true;
                // A search prompt opens what it finds.
                self.opened = true;
                let _ = self.viewer.try_run(method, params.clone());
            }
            Step::Bare => self.bare(),
            Step::Written(on) => {
                self.focus();
                if let Some(shown) = self.document() {
                    let params = json!({"enabled": !on});
                    if self.viewer.try_run("view.format", params).is_ok() {
                        self.written[shown] = *on;
                    }
                }
            }
            Step::Draw(on) => {
                let params = json!({"name": "view.draw", "value": on});
                self.viewer.run("config.set", params);
                self.draw = *on;
            }
            Step::Search(pattern) => {
                self.bare();
                self.focus();
                self.opened = true;
                let params = json!({"pattern": pattern, "mode": "plain"});
                let _ = self.viewer.try_run("search.start", params);
                let _ = self.viewer.try_run("search.accept", json!({}));
            }
            Step::Clear => {
                self.bare();
                self.focus();
                let _ = self.viewer.try_run("search.abort", json!({}));
                // It clears those of the document shown.
                if self.viewer.try_run("search.clear", json!({})).is_ok() {
                    self.opened = self.document().is_none();
                }
            }
            Step::Reload(parts) => {
                // Beside a directory that has it the old text stays.
                self.focus();
                self.viewer.write("doc.md", &text_of("", parts));
                self.parts[0].clone_from(parts);
                let path = self.viewer.path.clone();
                self.viewer.run("doc.reload", json!({"path": path}));
            }
            Step::Other => {
                self.focus();
                let path = self.viewer.path.with_file_name("other.md");
                let _ = self.viewer.try_run("doc.open", json!({"path": path}));
            }
            Step::Cell(cell) => {
                self.cell = *cell;
                self.answer();
            }
            Step::Foreground(foreground) => {
                self.foreground = *foreground;
                self.answer();
            }
            Step::Background(light) => {
                self.light = *light;
                self.answer();
            }
            Step::Class(class) => {
                self.class = *class;
                self.answer();
            }
        }
    }

    /// Looks at the terminal's screen as it is, and when all is `drawn` for
    /// what is missing too.
    fn check(&mut self, drawn: bool) -> Result<(), TestCaseError> {
        // Before anything is asked of the viewer, which would be a turn.
        let shown = self.viewer.shown();
        let rows = self.viewer.rows();
        let Some(document) = self.document() else {
            prop_assert_eq!(shown, [], "in a document without formulas");
            return Ok(());
        };
        let look = look(CELLS[self.cell], self.ink());
        let name = ["", "x"][document];
        let height = rows.len();
        // What the panes at the left say of the text is not the text.
        let info = self.viewer.run("view.info", json!({}));
        let cols = |of: &str| info[of]["cols"].as_u64().unwrap() as usize;
        let left = cols("size") - cols("document");
        if cols("document") < NARROW {
            // The words of the paragraphs are broken, and so may no room be
            // as wide as its formula.
            return Ok(());
        }
        let label = |word: &str, n: usize| -> Place {
            let text = format!("{word}{name}{n}.");
            let (y, x) = (1..height - 1)
                .map(|y| (y, &rows[y]))
                .find_map(|(y, row)| {
                    let before = &row[..row.rfind(&text)?];
                    let x = pathlamp_text::width_of(before, Default::default());
                    (x >= left).then_some((y, x))
                })?;
            Some((x as i64, y as i64))
        };
        let parts = self.parts[document].clone();
        let mut rooms = Vec::new();
        for (n, part) in parts.iter().enumerate() {
            let bitmap = right(FORMULAS[part.formula], look);
            let rows = i64::from(bitmap.rows);
            // Where its first cell is, by either paragraph.
            let above = label("Above", n).map(|(x, y)| (x + 1, y + 2));
            let below = label("Below", n).map(|(x, y)| (x + 1, y - 1 - rows));
            rooms.push((n, bitmap, above, below));
            let bitmap = in_line(IN_LINES[part.within], look);
            let words = format!("Above{name}{n}.{BEFORE}").len() as i64;
            let there = label("Above", n).map(|(x, y)| (x + words, y));
            rooms.push((n, bitmap.into(), there, None));
        }
        let begins = |one: &Shown| {
            let [left, top, ..] = one.part.map(i64::from);
            (i64::from(one.x) - left, i64::from(one.y) - top)
        };
        for one in &shown {
            let rows = 1..height as u32 - 1;
            prop_assert!(
                rows.contains(&one.y) && one.y + one.part[3] <= rows.end,
                "outside the document: {:?}",
                one
            );
            let of = |(_, bitmap, ..): &&(usize, std::sync::Arc<pathlamp_core::Bitmap>, _, _)| {
                fingerprint(&bitmap.png) == one.picture
            };
            let mut its = rooms.iter().filter(of).peekable();
            prop_assert!(its.peek().is_some(), "not of now: {:?}", one);
            // Over a text drawn over it nothing says where the room is.
            let fits = |(_, _, above, below): &(_, _, Place, Place)| {
                let at = |place: &Option<_>| place.is_none_or(|place| place == begins(one));
                at(above) && at(below)
            };
            prop_assert!(
                self.covered || its.any(fits),
                "in no room of its own: {:?}\n{:#?}",
                one,
                self.viewer.rows()
            );
        }
        let is_whole = drawn && self.draw && !self.covered && !self.opened;
        if !is_whole || self.written[document] {
            return Ok(());
        }
        for (n, bitmap, above, below) in rooms {
            let Some((x, y)) = above.or(below) else {
                continue;
            };
            let top = y.max(1);
            let end = (y + i64::from(bitmap.rows)).min(height as i64 - 1);
            if top >= end {
                continue;
            }
            let expected = Shown {
                picture: fingerprint(&bitmap.png),
                x: x as u32,
                y: top as u32,
                part: [0, (top - y) as u32, bitmap.cols.into(), (end - top) as u32],
            };
            prop_assert!(
                shown.contains(&expected),
                "formula {} is not at {:?}: {:?}\n{:#?}",
                n,
                expected,
                shown,
                self.viewer.rows()
            );
        }
        Ok(())
    }

    fn take(&mut self, step: &Step) -> Result<(), TestCaseError> {
        self.viewer.gate.shut();
        self.play(step);
        self.check(false)?;
        self.viewer.gate.open();
        self.viewer.settle();
        self.check(true)
    }
}

/// 24 cases, unless `PROPTEST_CASES` says otherwise.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        max_shrink_iters: 300,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 24;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn every_part_of_a_picture_is_in_the_room_of_its_formula_as_it_is_now(
        parts in any_parts(2..9),
        other in any_parts(1..4),
        steps in prop::collection::vec(any_step(), 1..16),
    ) {
        let mut walk = Walk::new(parts, other);
        walk.check(true)?;
        for step in &steps {
            walk.take(step)?;
        }
    }
}

/// What the walk goes by: it has seen every formula in every form, in rooms
/// that are no larger than it says.
#[test]
fn every_formula_of_the_walk_is_drawn_and_fits() {
    let parts: Vec<Part> = (0..FORMS.len())
        .flat_map(|form| (0..FORMULAS.len()).map(move |formula| (formula, form)))
        .map(|(formula, form)| Part {
            formula,
            form,
            within: (formula + form) % IN_LINES.len(),
        })
        .collect();
    for cell in CELLS {
        for tex in FORMULAS {
            assert!(right(tex, look(cell, TOLD)).cols <= 14, "{tex} in {cell:?}");
        }
        for tex in IN_LINES {
            let cols = in_line(tex, look(cell, TOLD)).cols;
            assert!(cols <= 5, "${tex}$ in {cell:?}");
        }
    }
    let mut walk = Walk::new(parts, Vec::new());
    walk.check(true).unwrap();
    let mut seen = walk.viewer.shown().len();
    let height = u32::from(SIZE.height);
    for _ in 0..40 {
        let down = json!({"unit": "line", "count": height / 2});
        walk.take(&Step::Command("view.scroll", down)).unwrap();
        seen += walk.viewer.shown().len();
    }
    assert!(seen > 56, "{seen}");
}
