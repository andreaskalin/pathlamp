//! The motions of the column cursor over runs of table records without text,
//! longer than a piece: a view with a window lands where one of the whole
//! document does (release 5, large-tables-open). What such a motion lays out
//! is counted in `runs_counted`.
//!
//! `property` draws such a run now and then, and its cursor seldom comes near
//! it. Here every file has some, and every cursor is put beside the edge of
//! one and then moved by characters, words, ends of words and rows, both ways
//! and with counts. The view of the whole document goes by the same code as
//! the one with a window, so where a motion lands is asked of the frozen view
//! as well (`oracle`), which steps from line to line.

use proptest::prelude::*;
use proptest::sample::Index;
use proptest::strategy::ValueTree;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use serde_json::{Value, json};
use std::collections::BTreeMap;

use super::super::oracle;
use super::super::property::{oracle_dispatch, oracle_viewing};
use super::{Action, PIECE_CELLS, Pair, Size};
use crate::front_end::Viewing;

/// A record with text.
#[derive(Debug, Clone, Copy)]
enum Text {
    /// Two words in each cell.
    Words,
    /// One letter in one of the cells: a word with a run on both sides.
    Lone(usize),
    /// Every other cell is empty.
    Gaps,
}

/// What some of the records of a run are instead of empty ones.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Among {
    Nothing,
    /// Every so many has spaces in its cells.
    Spaces(usize),
    /// Every so many has a blank line after it, in a CSV file.
    Blanks(usize),
}

#[derive(Debug, Clone)]
struct Run {
    records: usize,
    among: Among,
    /// The records with text after it.
    then: Vec<Text>,
}

/// A table of runs, with some records before the first, maybe none, and in
/// markdown a paragraph above it and one below, maybe.
#[derive(Debug, Clone)]
struct RunsFile {
    csv: bool,
    columns: usize,
    before: Vec<Text>,
    runs: Vec<Run>,
    around: (bool, bool),
}

impl RunsFile {
    fn name(&self) -> &'static str {
        if self.csv { "runs.csv" } else { "runs.md" }
    }

    fn line(&self, cells: &[String]) -> String {
        match (self.csv, cells) {
            // A blank line is no record.
            (true, [one]) if one.is_empty() => "\"\"\n".to_owned(),
            (true, _) => cells.join(",") + "\n",
            (false, _) => format!("| {} |\n", cells.join(" | ")),
        }
    }

    fn cells(&self, of: impl Fn(usize) -> String) -> String {
        self.line(&(0..self.columns).map(of).collect::<Vec<_>>())
    }

    fn record(&self, text: Text, number: usize) -> String {
        let words = |c| format!("r{number}c{c} oak");
        self.cells(|c| match text {
            Text::Words => words(c),
            Text::Lone(at) if c == at % self.columns => "x".to_owned(),
            Text::Gaps if c % 2 == 0 => words(c),
            Text::Lone(_) | Text::Gaps => String::new(),
        })
    }

    /// The text, and the lines (from 1) of the first and the last record of
    /// each run.
    fn made(&self) -> (String, Vec<(usize, usize)>) {
        let mut text = String::new();
        if !self.csv && self.around.0 {
            text.push_str("Some words above.\n\n");
        }
        text.push_str(&self.cells(|c| format!("head{c}")));
        if !self.csv {
            text.push_str(&format!("|{}\n", "---|".repeat(self.columns)));
        }
        let mut number = 0;
        let mut add = |text: &mut String, records: &[Text]| {
            for &record in records {
                text.push_str(&self.record(record, number));
                number += 1;
            }
        };
        add(&mut text, &self.before);
        let mut edges = Vec::new();
        for run in &self.runs {
            let first = text.lines().count() + 1;
            for i in 1..=run.records {
                let spaces = matches!(run.among, Among::Spaces(every) if i % every == 0);
                let cell = if spaces { "  " } else { "" };
                text.push_str(&self.cells(|_| cell.to_owned()));
                if self.csv && matches!(run.among, Among::Blanks(every) if i % every == 0) {
                    text.push('\n');
                }
            }
            edges.push((first, text.lines().count()));
            add(&mut text, &run.then);
        }
        if !self.csv && self.around.1 {
            text.push_str("\nMore words below.\n");
        }
        (text, edges)
    }

    fn has_run_longer_than_a_piece(&self) -> bool {
        let cells = |run: &Run| run.records * self.columns;
        self.runs.iter().any(|run| cells(run) > PIECE_CELLS)
    }

    /// Whether the table is not cut, by its number of cells.
    fn is_short(&self) -> bool {
        let of_run = |run: &Run| run.records + run.then.len();
        let runs: usize = self.runs.iter().map(of_run).sum();
        (1 + self.before.len() + runs) * self.columns <= PIECE_CELLS
    }
}

fn texts(least: usize) -> impl Strategy<Value = Vec<Text>> {
    let text = prop_oneof![
        2 => Just(Text::Words),
        2 => (0usize..6).prop_map(Text::Lone),
        1 => Just(Text::Gaps),
    ];
    prop::collection::vec(text, least..4)
}

fn runs_file() -> impl Strategy<Value = RunsFile> {
    let among = prop_oneof![
        3 => Just(Among::Nothing),
        2 => prop::sample::select(vec![1, 2, 7, 200]).prop_map(Among::Spaces),
        2 => prop::sample::select(vec![1, 2, 7, 200]).prop_map(Among::Blanks),
    ];
    let run = |records: BoxedStrategy<usize>| {
        // Often none: the run is the last of the table, or goes on.
        let then = prop_oneof![Just(Vec::new()), texts(1)];
        (records, among.clone(), then).prop_map(|(records, among, then)| Run {
            records,
            among,
            then,
        })
    };
    let any_length = prop_oneof![1 => 1usize..30, 3 => 520usize..900].boxed();
    let runs = prop_oneof![
        4 => prop::collection::vec(run(any_length), 1..4),
        1 => prop::collection::vec(run((1usize..25).boxed()), 1..4),
    ];
    let around = (any::<bool>(), any::<bool>());
    (any::<bool>(), 1usize..=6, texts(0), runs, around).prop_map(
        |(csv, columns, before, runs, around)| RunsFile {
            csv,
            columns,
            before,
            runs,
            around,
        },
    )
}

/// The cursor put beside the edge of a run, and the motions from there.
#[derive(Debug, Clone)]
struct Walk {
    run: Index,
    /// Beside the last record of the run, or else the first.
    last: bool,
    /// The lines from it.
    off: isize,
    col: usize,
    motions: Vec<(&'static str, i64)>,
}

fn walk() -> impl Strategy<Value = Walk> {
    let back_or_on = |count: std::ops::RangeInclusive<i64>| {
        (count, any::<bool>()).prop_map(|(count, on)| if on { count } else { -count })
    };
    let motion = prop_oneof![
        6 => (prop::sample::select(vec!["char", "word", "word_end"]), back_or_on(1..=9)),
        2 => (Just("row"), back_or_on(1..=4)),
        1 => (Just("row"), back_or_on(300..=900)),
    ];
    let motions = prop::collection::vec(motion, 1..6);
    let at = (any::<Index>(), any::<bool>(), -3isize..=3, 1usize..40);
    (at, motions).prop_map(|((run, last, off, col), motions)| Walk {
        run,
        last,
        off,
        col,
        motions,
    })
}

/// `count` steps of `target`, back for a negative one.
pub(super) fn motion(target: &str, count: i64) -> Action {
    let direction = if count < 0 { "prev" } else { "next" };
    let to = json!({"target": target, "direction": direction, "count": count.abs()});
    Action::Run("view.goto", to)
}

/// Does the motion `step` in both views of `pair`, and in `frozen` from where
/// their cursor is; how where they land differs.
fn moved(pair: &mut Pair, frozen: &mut oracle::EventLoop, step: &Action) -> Result<(), String> {
    use oracle::Viewing as _;
    let Action::Run(method, params) = step else {
        unreachable!("a motion is a command");
    };
    let area = pair.windowed.view.view_mut().area();
    let (cursor, column) = (area.global_cursor(), area.column);
    let frozen_area = frozen.view_mut().area_mut();
    (frozen_area.cursor, frozen_area.column) = (cursor, column);
    pair.act(step)?;
    oracle_dispatch(frozen, method, params.clone()).map_err(|error| error.to_string())?;
    // The layout line, and the offset of the place if it has one.
    let area = pair.windowed.view.view_mut().area();
    let place = area.column_place().filter(|place| place.drawn);
    let got = (area.global_cursor(), place.map(|place| place.offset));
    let area = frozen.view_mut().area();
    let place = area.column_place().filter(|place| place.drawn);
    let want = (area.cursor, place.map(|place| place.offset));
    if got != want {
        return Err(format!(
            "from layout line {cursor} to (line, offset) {got:?}, in the frozen view {want:?}"
        ));
    }
    Ok(())
}

fn alike(file: &RunsFile, size: Size, walks: &[Walk]) -> Result<(), TestCaseError> {
    let (text, edges) = file.made();
    let lines = text.lines().count();
    let mut pair = Pair::new(file.name(), &text, size);
    let mut frozen = oracle_viewing(&pair.dir.path().join(file.name()), size);
    let fail = |step: &Action, differ| TestCaseError::fail(format!("{step:?}: {differ}"));
    let on = Action::Run("view.column", json!({"enabled": true}));
    pair.act(&on).map_err(|differ| fail(&on, differ))?;
    for walk in walks {
        let (first, last) = edges[walk.run.index(edges.len())];
        let edge = if walk.last { last } else { first };
        let line = edge.saturating_add_signed(walk.off).clamp(1, lines);
        let put = Action::Run("view.cursor", json!({"line": line, "col": walk.col}));
        pair.act(&put).map_err(|differ| fail(&put, differ))?;
        for &(target, count) in &walk.motions {
            let step = motion(target, count);
            moved(&mut pair, &mut frozen, &step).map_err(|differ| fail(&step, differ))?;
        }
    }
    Ok(())
}

fn size() -> impl Strategy<Value = Size> {
    (30u16..90, 7u16..18).prop_map(|(width, height)| Size { width, height })
}

fn walks() -> impl Strategy<Value = Vec<Walk>> {
    prop::collection::vec(walk(), 1..5)
}

proptest! {
    #![proptest_config(super::property::config(16))]

    #[test]
    fn the_column_cursor_crosses_runs_without_text_as_in_the_whole_document(
        file in runs_file(), size in size(), walks in walks(),
    ) {
        alike(&file, size, &walks)?;
    }
}

/// Over files and walks of a fixed seed, drawn as the property draws them.
#[test]
fn the_random_runs_and_walks_reach_what_they_are_for() {
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    let mut reached: BTreeMap<&str, usize> = BTreeMap::new();
    for _ in 0..100 {
        let file = runs_file().new_tree(&mut runner).unwrap().current();
        let long = file.has_run_longer_than_a_piece();
        let has = |of: fn(&Among) -> bool| file.runs.iter().any(|run| of(&run.among));
        let kinds = [
            ("csv, a run longer than a piece", file.csv && long),
            ("markdown, a run longer than a piece", !file.csv && long),
            ("a table that is not cut", file.is_short()),
            ("a run first in the body", long && file.before.is_empty()),
            (
                "a run last in the table",
                long && file.runs.last().unwrap().then.is_empty(),
            ),
            ("spaces", has(|among| matches!(among, Among::Spaces(_)))),
            (
                "blank lines",
                file.csv && has(|among| matches!(among, Among::Blanks(_))),
            ),
        ];
        for (kind, _) in kinds.iter().filter(|kind| kind.1) {
            *reached.entry(kind).or_default() += 1;
        }
    }
    println!("of 100 files: {reached:?}");
    assert_eq!(reached.len(), 7, "{reached:?}");
    assert!(reached.values().all(|&times| times >= 10), "{reached:?}");
}

/// A run of 1,500 records between two with text; in the CSV file with a blank
/// line after every tenth of them. `row` stops on each record of it, and on no
/// blank line, and keeps the column.
#[test]
fn a_motion_by_rows_stops_on_every_record_of_a_run_without_text() {
    for csv in [true, false] {
        let run = Run {
            records: 1_500,
            among: Among::Blanks(10),
            then: vec![Text::Words],
        };
        let file = RunsFile {
            csv,
            columns: 4,
            before: vec![Text::Words],
            runs: vec![run],
            around: (false, false),
        };
        let (text, edges) = file.made();
        let (first, last) = edges[0];
        // The line of record `of` of the run, from 1.
        let line = |of: usize| first + of - 1 + if csv { (of - 1) / 10 } else { 0 };
        let size = Size {
            width: 60,
            height: 12,
        };
        let mut pair = Pair::new(file.name(), &text, size);
        pair.both("view.column", json!({"enabled": true}));
        // On the third cell of the record above the run.
        let above = text.lines().nth(first - 2).unwrap();
        let col = above.find("r0c2").unwrap() + 1;
        pair.both("view.cursor", json!({"line": first - 1, "col": col}));
        let steps = [
            (1, line(1), 1),
            (1, line(2), 1),
            (9, line(11), 1),
            (1_300, line(1_311), 1),
            (-700, line(611), 1),
            (889, line(1_500), 1),
            (1, if csv { last + 1 } else { line(1_501) }, col),
            (-1, line(1_500), 1),
            (-1_500, first - 1, col),
        ];
        for (count, line, col) in steps {
            let step = motion("row", count);
            if let Err(differ) = pair.act(&step) {
                panic!("{step:?}: {differ}");
            }
            let at = pair.windowed.ok("view.cursor", json!({}));
            let at = ["line", "col"].map(|field: &str| at[field].clone());
            assert_eq!(at, [line, col].map(Value::from), "csv {csv}, {step:?}");
        }
    }
}
