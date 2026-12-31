//! A long paragraph is laid out a few times while the pictures of its formulas
//! come, not once for each hundred of them (markdown 6,
//! long-paragraph-few-layouts): the view holds back those that are not on the
//! screen, where a top-level block has more than [`FEW`] formulas in it.
//!
//! **What is held back** is known (`DocView::drawings`) and not laid out
//! (`DocView::options`), and is shown as its source. [`Long::check`] says when
//! that may be, after any turn: only a formula that is not on the screen, in a
//! long block, while more is under way for the document, and while fewer wait
//! than the block has laid out, or than [`FEW`]. A picture that was laid out
//! and is another now, or is gone, is never waited with.
//!
//! **The pictures are the test's.** The session is told which formulas have one
//! ([`Long::know`]), so that any number comes in a turn, and a diagram at the
//! end, whose worker stands at a [`Door`], is what is under way. In `jobs` the
//! core draws them. `walk` does what a reader may do, in any order, and `holds`
//! has what is as it was.
//!
//! **"In a block"** is in all of a top-level block, as the layout is made for
//! one: in every item of a list, every cell of a table and every paragraph of a
//! quote, whatever pieces the window cuts it into.

mod holds;
#[cfg(feature = "pictures")]
mod jobs;
mod walk;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use pathlamp_core::jobs::State;
use pathlamp_core::{Document, Drawable, Session};
use pathlamp_layout::{Drawing, Drawings, DrawnId, Glyphs, PictureSize};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{caps, dispatch, rows, temp_file};
use crate::front_end::Viewing;
use crate::view::DocView;
use crate::{Client, EventLoop, Size};

/// So many formulas in a block are not held back, and fewer than so many that
/// wait are no reason for a layout.
const FEW: usize = 200;

const SIZE: Size = Size {
    width: 60,
    height: 24,
};

/// The columns of a picture, unless a test says otherwise. The source of a
/// formula takes more.
const COLS: u16 = 3;

/// Its worker is what is under way.
const DIAGRAM: &str = "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n";

/// Where the workers stand before they draw: it lets in as many as it is told.
#[derive(Clone, Default)]
struct Door {
    places: Arc<(Mutex<usize>, Condvar)>,
    /// Whether a worker that is let in fails.
    fails: Arc<AtomicBool>,
}

impl Door {
    fn set(&self, count: usize) {
        *self.places.0.lock().unwrap() = count;
        self.places.1.notify_all();
    }

    fn open(&self) {
        self.set(usize::MAX);
    }

    fn shut(&self) {
        self.set(0);
    }

    fn enter(&self) {
        let (count, changed) = &*self.places;
        let mut count = count.lock().unwrap();
        while *count == 0 {
            count = changed.wait(count).unwrap();
        }
        if *count != usize::MAX {
            *count -= 1;
        }
        drop(count);
        let fails = self.fails.load(Ordering::Relaxed);
        assert!(!fails, "a worker of a test fails");
    }
}

/// The runs of pieces that were laid out or measured, one for each time.
#[derive(Clone, Default)]
struct Layouts(Arc<Mutex<Vec<Range<usize>>>>);

/// The formulas that have a picture, by their number, with its columns.
type Known = BTreeMap<usize, u16>;

/// The number of the formula in `tex`, as [`formula`] writes it.
fn number(tex: &str) -> Option<usize> {
    let digits = tex.trim().strip_prefix("x_{")?.split('}').next()?;
    digits.parse().ok()
}

fn formula(n: usize) -> String {
    format!("$x_{{{n}}}$")
}

/// The formulas `numbers`, each on a line of its own among words.
fn lines(numbers: Range<usize>) -> String {
    let line = |n| format!("so {} is\n", formula(n));
    numbers.map(line).collect()
}

/// `count` paragraphs of a word.
fn words(count: usize) -> String {
    (0..count).map(|n| format!("word {n}\n\n")).collect()
}

/// More rows than a screen has, of a paragraph that goes on after them, and
/// whose lines end where they are written: nothing below or above changes them.
fn plain_rows() -> String {
    (0..40).map(|n| format!("plain {n}\\\n")).collect()
}

/// A paragraph with the formulas `numbers`, off the screen at its beginning.
fn below(numbers: Range<usize>) -> String {
    format!("{}{}\n", plain_rows(), lines(numbers))
}

/// How the formulas of a top-level block stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Count {
    /// All that are in it, with a picture or without.
    all: usize,
    laid_out: usize,
    /// Those that are held back.
    waiting: usize,
}

struct Long {
    view: EventLoop,
    door: Door,
    known: Known,
    layouts: Layouts,
    path: PathBuf,
    dir: TempDir,
}

impl Drop for Long {
    /// Lets the workers that a failed test leaves behind end.
    fn drop(&mut self) {
        self.door.open();
    }
}

impl Long {
    /// A viewer of `text` and a diagram after it, its door shut, that knows no
    /// picture yet.
    fn new(text: &str) -> Long {
        Long::with(&format!("{text}\n{DIAGRAM}"), Known::new(), SIZE)
    }

    fn with(text: &str, known: Known, size: Size) -> Long {
        Long::on(text, Client::new_virtual(caps()), size, |session| {
            give(session, &known);
            known
        })
    }

    /// One on `client`, whose session is made ready by `prepare`, which returns
    /// the pictures it has given.
    fn on(
        text: &str,
        client: Client,
        size: Size,
        prepare: impl FnOnce(&mut Session) -> Known,
    ) -> Long {
        let (dir, path) = temp_file("long.md", text);
        let mut session = Session::with_extensions(&[crate::register]);
        session.set_cache_dir(None);
        let off = json!({"name": "nav.implicit_links", "value": false});
        session.dispatch("config.set", off).unwrap();
        let (door, layouts) = (Door::default(), Layouts::default());
        let held = door.clone();
        session.hold_drawing(move || held.enter());
        let known = prepare(&mut session);
        let mut view = EventLoop::new(session, client, size);
        let area = view.view_mut().area_mut();
        for probe in [&mut area.probe, &mut area.measure_probe] {
            let told = Arc::clone(&layouts.0);
            *probe = Some(Arc::new(move |run| told.lock().unwrap().push(run)));
        }
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        let mut long = Long {
            view,
            door,
            known,
            layouts,
            path,
            dir,
        };
        long.check();
        long
    }

    /// Runs a command, whose frame is drawn, and looks at what is laid out.
    #[track_caller]
    fn run(&mut self, method: &str, params: Value) -> Value {
        let result = self.try_run(method, params);
        result.unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    #[track_caller]
    fn try_run(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let result = dispatch(&mut self.view, method, params);
        self.check();
        result
    }

    /// A turn that asks for nothing.
    #[track_caller]
    fn turn(&mut self) {
        self.run("view.info", json!({}));
    }

    /// The formulas `numbers` have their pictures from now on, and a turn
    /// follows.
    #[track_caller]
    fn know(&mut self, numbers: Range<usize>) {
        self.known.extend(numbers.map(|n| (n, COLS)));
        self.tell();
    }

    /// The session is told of the pictures that are known, and a turn follows.
    #[track_caller]
    fn tell(&mut self) {
        give(self.view.session_mut(), &self.known);
        self.turn();
    }

    /// The document has become `text`, and is read again.
    #[track_caller]
    fn reload(&mut self, text: &str) {
        std::fs::write(&self.path, text).unwrap();
        self.run("doc.reload", json!({}));
    }

    /// The workers draw, and nothing is under way in the end. A job of a
    /// document that is not shown is waited for too: should it end later, the
    /// document shown when it was begun may still have pictures to come.
    #[track_caller]
    fn finish(&mut self) {
        self.door.open();
        while self.is_under_way() || self.is_busy() {
            self.go_on();
        }
        self.turn();
    }

    /// The next turn: that of the end of a job, if one runs. If none does the
    /// next one is started, which a turn has left.
    #[track_caller]
    fn go_on(&mut self) {
        if self.is_busy() {
            self.view.turn().unwrap();
            self.check();
        } else {
            self.turn();
        }
    }

    /// Whether a drawing job runs.
    fn is_busy(&mut self) -> bool {
        let jobs = self.view.session_mut().jobs_as_known();
        jobs.iter()
            .any(|(_, command, state)| command == "doc.draw" && *state == State::Running)
    }

    fn area(&mut self) -> &DocView {
        self.view.view_mut().area()
    }

    fn document(&mut self) -> Arc<Document> {
        self.area().shown.clone().expect("a document is shown")
    }

    fn is_under_way(&mut self) -> bool {
        let document = self.document();
        self.view.session_mut().drawings_under_way(&document)
    }

    /// What may be laid out: the drawings known, but of those a search has
    /// opened.
    fn shown_closed(&mut self) -> Drawings {
        let area = self.area();
        area.opened.closed(&area.drawings)
    }

    /// The formulas of each top-level block that has any.
    fn counts(&mut self) -> BTreeMap<String, Count> {
        let (document, known) = (self.document(), self.shown_closed());
        let laid_out = self.area().options.drawings.clone();
        let mut counts: BTreeMap<String, Count> = BTreeMap::new();
        for id in formulas(&document) {
            let count = counts.entry(top(&id).to_owned()).or_default();
            count.all += 1;
            if laid_out.contains_key(&id) {
                count.laid_out += 1;
            } else if known.contains_key(&id) {
                count.waiting += 1;
            }
        }
        counts
    }

    /// The formulas laid out and those that wait, in all blocks.
    fn count(&mut self) -> (usize, usize) {
        let counts = self.counts();
        let laid_out = counts.values().map(|count| count.laid_out).sum();
        (laid_out, counts.values().map(|count| count.waiting).sum())
    }

    fn waiting(&mut self) -> usize {
        self.count().1
    }

    /// The formulas with a cell on the screen.
    fn on_screen(&mut self) -> HashSet<DrawnId> {
        let rows = self.view.view_mut().doc_rows().unwrap();
        let (document, area) = (self.document(), self.area());
        let end = area.layout.lines.len().min(area.top + rows);
        let of_row = |row: usize| {
            let at = area.layout.map.units(row).map(|unit| unit.offset);
            let range = at.fold(None, |all: Option<Range<usize>>, at| {
                Some(all.map_or(at..at + 1, |all| all.start.min(at)..all.end.max(at + 1)))
            });
            let there = range.map(|range| pathlamp_core::drawables(&document, range));
            there.into_iter().flatten().map(|(id, _)| id)
        };
        (area.top..end).flat_map(of_row).collect()
    }

    /// The numbers of the formulas on the screen that have a picture.
    fn numbers_on_screen(&mut self) -> BTreeSet<usize> {
        let (document, known) = (self.document(), self.shown_closed());
        let there = self.on_screen().into_iter();
        let there = there.filter(|id| known.contains_key(id));
        there.filter_map(|id| number_of(&document, &id)).collect()
    }

    /// Whether what waits may do so, and what is laid out is as it is known.
    #[track_caller]
    fn check(&mut self) {
        if let Err(why) = self.checked() {
            panic!("{why}\n{:#?}", rows(&mut self.view));
        }
    }

    fn checked(&mut self) -> Result<(), String> {
        if self.area().shown.is_none() || self.area().written {
            return Ok(());
        }
        let known = self.shown_closed();
        let laid_out = self.area().options.drawings.clone();
        for (id, drawing) in &laid_out {
            if known.get(id) != Some(drawing) {
                let now = known.get(id);
                return Err(format!("{id:?} is laid out as {drawing:?} and is {now:?}"));
            }
        }
        if known.len() == laid_out.len() {
            return Ok(());
        }
        let (counts, on_screen) = (self.counts(), self.on_screen());
        let is_under_way = self.is_under_way();
        for (id, drawing) in &known {
            if laid_out.contains_key(id) {
                continue;
            }
            let what = format!("{id:?} is held back");
            if !matches!(drawing, Drawing::Picture(_)) {
                return Err(format!("{what}, which is no formula"));
            }
            if on_screen.contains(id) {
                return Err(format!("{what} on the screen"));
            }
            if !is_under_way {
                return Err(format!("{what} with nothing under way"));
            }
            let count = counts[top(id)];
            if count.all <= FEW || count.waiting >= count.laid_out.max(FEW) {
                return Err(format!("{what} in a block with {count:?}"));
            }
        }
        Ok(())
    }

    /// How often the top-level block `block` was laid out or measured since it
    /// was asked last, of any.
    fn layouts_of(&mut self, block: usize) -> usize {
        let pieces = self.area().pieces.of_block(block);
        let runs = std::mem::take(&mut *self.layouts.0.lock().unwrap());
        let is_of = |run: &&Range<usize>| run.start < pieces.end && pieces.start < run.end;
        runs.iter().filter(is_of).count()
    }

    /// The rows of the document on the screen.
    fn body(&mut self) -> Vec<String> {
        let rows = rows(&mut self.view);
        rows[1..rows.len() - 1].to_vec()
    }

    /// Whether the screen shows the source of the formula `n`.
    fn has_source(&mut self, n: usize) -> bool {
        self.body().iter().any(|row| row.contains(&formula(n)))
    }

    /// The source of the formula `n`.
    fn source_of(&mut self, n: usize) -> Range<usize> {
        let document = self.document();
        let start = document.text.text().find(&formula(n)).unwrap();
        start..start + formula(n).len()
    }

    fn goto(&mut self, n: usize) {
        let at = self.source_of(n).start;
        let document = self.document();
        let line = 1 + document.text.text()[..at].matches('\n').count();
        self.run("view.goto", json!({"target": "line", "value": line}));
    }
}

/// Has `session` know the pictures `known`. What a function gives later it
/// cannot see, so each time it is another one.
fn give(session: &mut Session, known: &Known) {
    for in_lines in [false, true] {
        let known = known.clone();
        let size = move |tex: &str| {
            let cols = *known.get(&number(tex)?)?;
            Some(PictureSize { cols, rows: 1 })
        };
        if in_lines {
            session.set_pictures_in_lines(size);
        } else {
            session.set_pictures(size);
        }
    }
}

/// The top-level block that `id` is in.
fn top(id: &DrawnId) -> &str {
    id.block.split('.').next().unwrap()
}

/// All formulas of `document`.
fn formulas(document: &Document) -> impl Iterator<Item = DrawnId> {
    let all = pathlamp_core::drawables(document, 0..usize::MAX).into_iter();
    let is_formula = |id: &DrawnId| {
        id.span.is_some()
            || pathlamp_core::drawable(document, id.clone()) == Some(Drawable::Formula)
    };
    all.map(|(id, _)| id).filter(is_formula)
}

/// The number of the formula `id`, which is in a text.
fn number_of(document: &Document, id: &DrawnId) -> Option<usize> {
    let block = pathlamp_core::drawables(document, 0..usize::MAX);
    let (_, source) = block.into_iter().find(|(of, _)| of == id)?;
    let text = &document.text.text()[source];
    number(text.trim_matches(|c: char| c == '$' || c.is_whitespace()))
}

// ---- A few layouts ----

/// How many formulas the long paragraph has here. The rule is the same for ten
/// thousand, which have two layouts more.
const MANY: usize = 2_400;

/// As the core does it: those on the screen, then a hundred at a time from there
/// on.
#[test]
fn a_long_paragraph_is_laid_out_a_few_times_until_all_are_drawn() {
    let mut long = Long::new(&lines(0..MANY));
    long.layouts_of(0);
    // As pictures: their sources take more.
    let on_screen = 140;
    let mut most = 1;
    long.know(0..on_screen);
    let (mut laid_out, mut waiting) = (on_screen, 0);
    for from in (on_screen..MANY).step_by(100) {
        let to = MANY.min(from + 100);
        long.know(from..to);
        waiting += to - from;
        if waiting >= laid_out.max(FEW) {
            most += 1;
            (laid_out, waiting) = (laid_out + waiting, 0);
        }
        assert_eq!(long.count(), (laid_out, waiting), "up to {to}");
    }
    long.finish();
    assert_eq!(long.count(), (MANY, 0));
    most += usize::from(waiting > 0);
    let times = long.layouts_of(0);
    assert!(
        times <= most && most <= 7,
        "{times} layouts, and not {most}"
    );
}

/// The next layout has as many as those there are, and never fewer than two
/// hundred.
#[test]
fn those_off_the_screen_wait_until_they_are_as_many_as_those_laid_out() {
    let mut long = Long::new(&below(0..1_000));
    long.layouts_of(0);
    let mut before = 0;
    for enough in [200, 400, 800] {
        long.know(0..enough - 1);
        assert_eq!(long.count(), (before, enough - 1 - before), "{enough}");
        assert_eq!(long.layouts_of(0), 0, "{enough}");
        long.know(0..enough);
        assert_eq!(long.count(), (enough, 0), "{enough}");
        assert_eq!(long.layouts_of(0), 1, "{enough}");
        before = enough;
    }
    long.know(0..1_000);
    assert_eq!(long.count(), (800, 200));
    assert_eq!(long.layouts_of(0), 0);
    long.finish();
    assert_eq!(long.count(), (1_000, 0));
    assert_eq!(long.layouts_of(0), 1);
}

// ---- Which blocks, and which are not ----

/// A diagram is no formula: it is laid out when it comes, and those that wait
/// with it, as their block is laid out.
#[test]
fn in_a_list_with_more_than_two_hundred_they_wait_and_a_diagram_does_not() {
    let items: String = (0..FEW + 1)
        .map(|n| format!("- so {}\n", formula(n)))
        .collect();
    let diagram = DIAGRAM.replace("Alpha", "Gamma");
    let diagram: String = diagram.lines().map(|line| format!("  {line}\n")).collect();
    let mut long = Long::new(&format!("{}{items}\n{diagram}\n", words(30)));
    long.know(0..150);
    assert_eq!(long.count(), (0, 150));
    // Two jobs draw the diagrams: the one that is let in may be either.
    long.door.set(1);
    while long.shown_closed().len() == 150 {
        long.view.turn().unwrap();
        long.check();
    }
    let drawings = long.area().options.drawings.clone();
    let in_the_list = drawings
        .iter()
        .any(|(id, _)| top(id) == "b31" && id.span.is_none());
    assert_eq!(long.waiting(), if in_the_list { 0 } else { 150 });
    long.finish();
    assert_eq!(long.count(), (150, 0));
}

#[test]
fn in_a_table_and_a_quote_with_more_than_two_hundred_they_wait() {
    let rows: String = (0..FEW + 1)
        .map(|n| format!("| so | {} |\n", formula(n)))
        .collect();
    let table = format!("| a | b |\n|---|---|\n{rows}\n");
    let quoted: String = (0..FEW + 1)
        .map(|n| format!("> {}\n>\n", formula(n)))
        .collect();
    let paragraph = below(0..FEW + 1);
    for text in [table, format!("{quoted}\n"), paragraph] {
        let mut long = Long::new(&format!("{}{text}", words(30)));
        long.know(0..FEW - 1);
        assert_eq!(long.count(), (0, FEW - 1), "{}", &text[..40]);
        long.know(0..FEW);
        assert_eq!(long.count(), (FEW, 0), "{}", &text[..40]);
        long.know(0..FEW + 1);
        assert_eq!(long.count(), (FEW, 1), "{}", &text[..40]);
        long.finish();
        assert_eq!(long.count(), (FEW + 1, 0), "{}", &text[..40]);
    }
}

#[test]
fn each_of_two_long_paragraphs_goes_by_its_own_count() {
    let text = format!("{}{}\n", below(0..500), lines(500..1_000));
    let mut long = Long::new(&text);
    long.know(0..150);
    long.know(500..650);
    let count = |all, laid_out, waiting| Count {
        all,
        laid_out,
        waiting,
    };
    let both = |long: &mut Long| long.counts().into_values().collect::<Vec<_>>();
    assert_eq!(both(&mut long), [count(500, 0, 150), count(500, 0, 150)]);
    long.know(500..700);
    assert_eq!(both(&mut long), [count(500, 0, 150), count(500, 200, 0)]);
    long.know(150..220);
    assert_eq!(both(&mut long), [count(500, 220, 0), count(500, 200, 0)]);
    long.know(700..890);
    // One on the screen brings those of its own block.
    long.know(220..230);
    long.goto(225);
    assert_eq!(both(&mut long), [count(500, 230, 0), count(500, 200, 190)]);
}

// ---- On the screen ----

/// A viewer at the beginning of a paragraph with the formulas 0 to 599, none of
/// them on the screen, of which the last 150 are known and wait.
fn waiting() -> Long {
    let text = format!("{}{}", below(0..600), words(60));
    let mut long = Long::new(&text);
    long.know(450..600);
    assert_eq!(long.count(), (0, 150));
    long
}

#[test]
fn one_that_comes_on_the_screen_brings_all_of_its_block() {
    let mut long = waiting();
    long.goto(100);
    assert_eq!(long.count(), (0, 150), "none of them is on the screen");
    assert!(long.has_source(100));
    long.know(100..101);
    assert!(!long.has_source(100));
    assert_eq!(long.count(), (151, 0));
}

/// In the frame of the command that brings one on the screen.
#[test]
fn one_that_a_motion_brings_on_the_screen_is_laid_out_in_that_frame() {
    let command = |method: &'static str, params| (method, params);
    let motions = [
        command("view.goto", json!({"target": "line", "value": 545})),
        command("view.cursor", json!({"line": 560, "col": 5})),
        command("view.goto", json!({"target": "percent", "value": 60})),
        command(
            "search.start",
            json!({"pattern": "x_{500}", "mode": "plain"}),
        ),
        command("view.resize", json!({"width": 60, "height": 300})),
    ];
    for (method, params) in motions {
        let mut long = waiting();
        long.run(method, params.clone());
        let there = long.numbers_on_screen();
        let is_new = |n: &usize| *n >= 450;
        assert!(there.iter().any(is_new), "{method} {params}: {there:?}");
        assert_eq!(long.waiting(), 0, "{method} {params}");
    }
    for (unit, count) in [("line", 1), ("half_page", 1), ("page", 1)] {
        let mut long = waiting();
        long.goto(300);
        let mut turns = 0;
        while long.numbers_on_screen().is_empty() {
            assert_eq!(long.waiting(), 150, "{unit}");
            long.run("view.scroll", json!({"unit": unit, "count": count}));
            turns += 1;
            assert!(turns < 100, "{unit}");
        }
        assert_eq!(long.waiting(), 0, "{unit}");
    }
}

/// The formula a search leads into is its source, which is seen, and the others
/// come: also those that `n` and a jump to a mark lead to.
#[test]
fn a_search_into_one_that_waits_shows_its_source_and_lays_the_others_out() {
    let mut long = waiting();
    let find = |n: usize| json!({"pattern": format!("x_{{{n}}}"), "mode": "plain"});
    long.run("search.start", find(500));
    assert!(long.has_source(500));
    assert!(!long.has_source(501));
    assert_eq!(long.count(), (149, 0));
    long.run("search.clear", json!({}));
    assert!(!long.has_source(500));
    assert_eq!(long.count(), (150, 0));

    // The block is laid out when the formula closes, also far from the screen.
    long.run("search.start", find(500));
    long.run("search.accept", json!({}));
    long.run("view.goto", json!({"target": "top"}));
    long.know(300..310);
    assert_eq!(long.count(), (149, 10));
    long.run("search.clear", json!({}));
    assert_eq!(long.count(), (160, 0));

    let mut long = waiting();
    let both = json!({"pattern": r"plain 3\b|x_.4[67]0", "mode": "regex"});
    long.run("search.start", both);
    long.run("search.accept", json!({}));
    assert_eq!(long.count(), (0, 150), "the first is no formula");
    for n in [460, 470] {
        long.run("search.next", json!({}));
        assert!(long.has_source(n), "{n}");
        assert!(!long.has_source(n + 1), "{n}");
    }
    assert_eq!(long.count(), (148, 0));

    let mut long = waiting();
    long.goto(300);
    long.run("mark.set", json!({"name": "a"}));
    long.run("view.goto", json!({"target": "top"}));
    long.know(280..310);
    assert_eq!(long.count(), (0, 180));
    long.run("mark.jump", json!({"name": "a"}));
    assert!(!long.has_source(300));
    assert_eq!(long.count(), (180, 0));
}

/// A long source has a short picture: with those of the one laid out, more of
/// the text is on the screen, and there is one of the other.
#[test]
fn one_that_the_pictures_of_another_block_bring_on_the_screen_comes_too() {
    let more = "+a".repeat(20);
    let line = |n: usize| format!("so $x_{{{n}}}{more}$ is\n");
    let lines = |numbers: Range<usize>| numbers.map(line).collect::<String>();
    let text = format!("{}{}\n{}\n", plain_rows(), lines(0..250), lines(250..500));
    let mut long = Long::new(&text);
    long.know(150..250);
    long.know(250..350);
    assert_eq!(long.count(), (0, 200));
    // More rows are left of the first than a screen has, but as pictures.
    let there = json!({"target": "line", "value": 40 + 180});
    long.run("view.goto", there);
    let there = long.on_screen();
    let of = |block: &str| there.iter().any(|id| id.block == block);
    assert!(of("b1") && of("b2"), "the premise");
    assert_eq!(long.count(), (200, 0));
}

// ---- Laid out for another reason ----

/// The block is laid out anyway, and has all that are known.
#[test]
fn a_layout_for_another_reason_has_all_that_wait() {
    let set = |name: &str, value: Value| ("config.set", json!({"name": name, "value": value}));
    let resize = |width| ("view.resize", json!({"width": width, "height": 24}));
    for (method, params) in [
        set("view.join_lines", json!(false)),
        set("view.code_line_numbers", json!(true)),
        set("tabs.width", json!(3)),
        resize(50),
        resize(90),
        ("pane.toggle", json!({"name": "toc"})),
    ] {
        let mut long = waiting();
        long.run(method, params.clone());
        assert_eq!(long.count(), (150, 0), "{method} {params}");
        assert!(long.is_under_way(), "the premise");
    }
    let mut long = waiting();
    for enabled in [false, true] {
        long.run("view.format", json!({ "enabled": enabled }));
    }
    assert_eq!(long.count(), (150, 0), "shown as it is written, and back");
    let mut long = waiting();
    let text = long.document().text.text().to_owned();
    long.reload(&format!("one more\n\n{text}"));
    assert_eq!(long.count(), (150, 0), "reloaded");
    assert!(long.is_under_way(), "the premise");
}

/// One that a search opens has its block laid out, and no other.
#[test]
fn what_is_opened_elsewhere_brings_none() {
    let mut long = Long::new(&format!("${{y}}$ and $x_{{9999}}$\n\n{}", below(0..300)));
    long.know(9_999..10_000);
    long.know(0..150);
    assert_eq!(long.count(), (1, 150));
    let find = json!({"pattern": "x_{9999}", "mode": "plain"});
    long.run("search.start", find);
    assert_eq!(long.count(), (0, 150));
    long.run("search.clear", json!({}));
    assert_eq!(long.count(), (1, 150));
}

// ---- Another picture, and none ----

#[test]
fn a_picture_that_is_another_or_goes_is_laid_out_in_that_turn() {
    for cols in [Some(5), None] {
        let mut long = waiting();
        long.know(0..FEW + 50);
        assert_eq!(long.count(), (400, 0), "the premise");
        long.know(300..340);
        assert_eq!(long.count(), (400, 40), "{cols:?}");
        match cols {
            Some(cols) => long.known.insert(7, cols),
            None => long.known.remove(&7),
        };
        long.tell();
        let all = long.known.len();
        assert_eq!(long.count(), (all, 0), "{cols:?}");
        // What was held back may change as it likes.
        long.know(340..350);
        long.known.insert(341, 9);
        long.known.remove(&342);
        long.layouts_of(0);
        long.tell();
        assert_eq!(long.count(), (all, 9), "{cols:?}");
        assert_eq!(long.layouts_of(0), 0, "{cols:?}");
    }
}

/// All of them at once, as for cells of another size.
#[test]
fn pictures_that_all_go_are_laid_out_as_their_source_in_that_turn() {
    let mut long = waiting();
    long.know(0..450);
    assert_eq!(long.count(), (600, 0), "the premise");
    long.known.clear();
    long.tell();
    assert_eq!(long.count(), (0, 0));
    long.know(0..150);
    assert_eq!(long.count(), (0, 150));
}

// ---- What is held back is its source ----

/// A selection has all of a picture or nothing, but of a source any part. The
/// same is asked by a click and a copy (`DocView::with_drawings`).
#[test]
fn a_part_of_one_that_waits_is_selected_as_a_part_of_its_source() {
    let mut long = waiting();
    let of = long.source_of(500);
    let start = json!({"offset": of.start - 3});
    let range = json!({"start": start, "end": {"offset": of.start + 3}});
    long.run("sel.set", json!({ "range": range }));
    assert_eq!(long.waiting(), 150, "the premise");
    let whole = |range: Range<usize>, _| range;
    let part = of.start - 3..of.start + 3;
    let text = |long: &mut Long| long.run("sel.get", json!({}))["text"].clone();
    assert_eq!(text(&mut long), "so $x_");
    assert_eq!(long.area().with_drawings(part.clone(), whole), part);
    long.finish();
    assert_eq!(text(&mut long), format!("so {}", formula(500)));
    let all = part.start..of.end;
    assert_eq!(long.area().with_drawings(part, whole), all);
}
