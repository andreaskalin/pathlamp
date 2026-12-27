//! Property: over any table longer than some windows, in a CSV file or in
//! markdown between other blocks, a view with a window answers and shows the
//! same as one of the whole document, whatever is done (release 5,
//! large-tables-open, criterion 1). The steps are drawn in four mixes, one a
//! property, so that each gets far: motions, searches, the cursor mode with
//! selections and the mouse, and what lays the document out again.
//!
//! [`the_random_tables_and_steps_reach_what_they_are_for`] says what they
//! come to.

use proptest::prelude::*;
use proptest::sample::Index;
use proptest::strategy::ValueTree;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use serde_json::json;
use std::collections::BTreeMap;

use pathlamp_layout::{TableStage, layout_pieces, pieces_with_tables};

use super::files::{TableFile, any_file};
use super::{Action, Pair, Size};

/// One thing done; what it is for a file comes from [`Step::actions`].
#[derive(Debug, Clone)]
enum Step {
    Scroll(&'static str, i64),
    /// `view.goto target=line`, by an index over the lines and two more.
    Line(Index),
    /// The same as a jump, to a character of the line.
    Goto(Index, usize),
    Percent(u8),
    /// `top`, `bottom`.
    End(&'static str),
    /// `block`, `heading`; the count is negative for the previous.
    Next(&'static str, i64),
    Sideways(i64),
    /// `search.start` for what one record has, or many.
    Search(Pattern, bool),
    /// The same typed after `/`: accepted, or given up.
    Type(Pattern, bool),
    Keys(&'static str),
    Column(bool),
    /// `view.cursor` on a line and a column.
    Cursor(Index, usize),
    /// At a cell of the screen, by indices over its columns and rows.
    Click(Index, Index),
    Drag((Index, Index), (Index, Index)),
    Select(&'static str),
    Copy,
    ClearSelection,
    Mark,
    Jump,
    Back(bool),
    Record,
    RecordRow(i64),
    Wrap(bool),
    Resize(u16, u16),
    /// `=`: markdown as it is written and back.
    Format,
    /// A reload with records removed and added at an index over them.
    Reload(Index, usize, usize),
    Weave,
}

#[derive(Debug, Clone)]
enum Pattern {
    /// What one record has alone, which may be of any place.
    Record(Index),
    Text(&'static str),
}

impl Pattern {
    fn text(&self, file: &TableFile) -> String {
        match self {
            Pattern::Record(index) => format!("r{}x", index.index(file.records() + 1)),
            Pattern::Text(text) => (*text).to_owned(),
        }
    }
}

impl Step {
    /// What is done, for the file shown and the size of the screen; a reload
    /// has the file made anew in `file`.
    fn actions(&self, file: &mut TableFile, size: Size) -> Vec<Action> {
        let line = |index: &Index| index.index(file.lines() + 2) + 1;
        let cell = |(col, row): &(Index, Index)| {
            // From the row under the breadcrumbs to the last above the status
            // line.
            let pick = |index: &Index, count: u16| index.index(usize::from(count)) as u16 + 1;
            (pick(col, size.width), pick(row, size.height - 2) + 1)
        };
        let feed = |keys: String| Action::Run("keys.feed", json!({ "keys": keys }));
        let one = match self {
            Step::Scroll(unit, count) => {
                Action::Run("view.scroll", json!({"unit": unit, "count": count}))
            }
            Step::Line(index) => {
                let to = json!({"target": "line", "value": line(index)});
                Action::Run("view.goto", to)
            }
            Step::Goto(index, col) => {
                let to = json!({"path": file.name(), "line": line(index), "col": col});
                Action::Run("nav.goto", to)
            }
            Step::Percent(value) => {
                let to = json!({"target": "percent", "value": value});
                Action::Run("view.goto", to)
            }
            Step::End(target) => Action::Run("view.goto", json!({ "target": target })),
            Step::Next(target, count) => {
                let direction = if *count < 0 { "prev" } else { "next" };
                let count = count.abs();
                let to = json!({"target": target, "direction": direction, "count": count});
                Action::Run("view.goto", to)
            }
            Step::Sideways(count) => Action::Run("view.hscroll", json!({ "count": count })),
            Step::Search(pattern, forward) => {
                let direction = if *forward { "forward" } else { "backward" };
                let pattern = pattern.text(file);
                let to = json!({"pattern": pattern, "direction": direction});
                Action::Run("search.start", to)
            }
            Step::Type(pattern, accept) => {
                let text = pattern.text(file);
                let typed = text.chars().map(|c| feed(c.to_string()));
                let end = feed(if *accept { "enter" } else { "esc" }.to_owned());
                let begin = feed("/".to_owned());
                return std::iter::once(begin).chain(typed).chain([end]).collect();
            }
            Step::Keys(keys) => feed((*keys).to_owned()),
            Step::Column(on) => Action::Run("view.column", json!({ "enabled": on })),
            Step::Cursor(index, col) => {
                Action::Run("view.cursor", json!({"line": line(index), "col": col}))
            }
            Step::Click(col, row) => {
                let at = cell(&(*col, *row));
                Action::Click(at.0, at.1)
            }
            Step::Drag(from, to) => Action::Drag(cell(from), cell(to)),
            Step::Select(mode) => Action::Run("sel.start", json!({ "mode": mode })),
            Step::Copy => Action::Run("sel.yank", json!({"target": "selection"})),
            Step::ClearSelection => Action::Run("sel.clear", json!({})),
            Step::Mark => Action::Run("mark.set", json!({"name": "a"})),
            Step::Jump => Action::Run("mark.jump", json!({"name": "a"})),
            Step::Back(true) => Action::Run("nav.back", json!({})),
            Step::Back(false) => Action::Run("nav.forward", json!({})),
            Step::Record => Action::Run("view.record", json!({})),
            Step::RecordRow(count) => Action::Run("view.record_step", json!({ "count": count })),
            Step::Wrap(on) => Action::Run("view.wrap", json!({ "enabled": on })),
            Step::Resize(width, height) => {
                Action::Run("view.resize", json!({"width": width, "height": height}))
            }
            Step::Format => Action::Run("view.format", json!({})),
            Step::Reload(at, removed, added) => {
                let at = at.index(file.records() + 1);
                *file = file.edited(at, *removed, *added);
                Action::Run("doc.reload", json!({}))
            }
            Step::Weave => Action::Weave,
        };
        vec![one]
    }
}

fn count(most: i64) -> impl Strategy<Value = i64> {
    prop_oneof![1..=most, -most..=-1]
}

/// A motion of the reader that needs no mode.
fn motion() -> BoxedStrategy<Step> {
    let unit = prop::sample::select(vec!["line", "half_page", "page"]);
    let what = prop::sample::select(vec!["block", "heading"]);
    let end = prop::sample::select(vec!["top", "bottom"]);
    prop_oneof![
        3 => count(9).prop_map(|count| Step::Scroll("line", count)),
        3 => (unit, count(30)).prop_map(|(unit, count)| Step::Scroll(unit, count)),
        3 => any::<Index>().prop_map(Step::Line),
        1 => (any::<Index>(), 1usize..40).prop_map(|(line, col)| Step::Goto(line, col)),
        2 => (0u8..=100).prop_map(Step::Percent),
        2 => end.prop_map(Step::End),
        2 => (what, count(3)).prop_map(|(what, count)| Step::Next(what, count)),
        2 => count(40).prop_map(Step::Sideways),
    ]
    .boxed()
}

fn pattern() -> impl Strategy<Value = Pattern> {
    let text = prop::sample::select(vec!["seldom", "seldom", "oak elm", "larch", "nowhere"]);
    prop_oneof![
        any::<Index>().prop_map(Pattern::Record),
        text.prop_map(Pattern::Text),
    ]
}

/// What starts from the session's place, or comes back to one.
fn place() -> BoxedStrategy<Step> {
    let next = prop::sample::select(vec!["n", "N"]);
    prop_oneof![
        3 => (pattern(), any::<bool>()).prop_map(|(pattern, forward)| Step::Search(pattern, forward)),
        2 => (pattern(), any::<bool>()).prop_map(|(pattern, accept)| Step::Type(pattern, accept)),
        5 => next.prop_map(Step::Keys),
        2 => Just(Step::Mark),
        2 => Just(Step::Jump),
        2 => any::<bool>().prop_map(Step::Back),
    ]
    .boxed()
}

/// The column cursor, what is selected with it, and the mouse.
fn cursor() -> BoxedStrategy<Step> {
    let at = || any::<(Index, Index)>();
    let keys = prop::sample::select(vec!["j", "k", "w", "b", "e", "h", "l", "0", "$", "v", "V"]);
    let mode = prop::sample::select(vec!["char", "line"]);
    prop_oneof![
        2 => any::<bool>().prop_map(Step::Column),
        2 => (any::<Index>(), 1usize..60).prop_map(|(line, col)| Step::Cursor(line, col)),
        8 => keys.prop_map(Step::Keys),
        3 => at().prop_map(|(col, row)| Step::Click(col, row)),
        2 => (at(), at()).prop_map(|(from, to)| Step::Drag(from, to)),
        2 => mode.prop_map(Step::Select),
        2 => Just(Step::Copy),
        1 => Just(Step::ClearSelection),
    ]
    .boxed()
}

fn record() -> BoxedStrategy<Step> {
    prop_oneof![
        2 => Just(Step::Record),
        4 => count(5).prop_map(Step::RecordRow),
        // Past the window.
        3 => count(700).prop_map(Step::RecordRow),
    ]
    .boxed()
}

/// What lays the document out again.
fn again() -> BoxedStrategy<Step> {
    let reload = (any::<Index>(), 0usize..300, 0usize..300);
    prop_oneof![
        3 => any::<bool>().prop_map(Step::Wrap),
        3 => (20u16..100, 6u16..18).prop_map(|(width, height)| Step::Resize(width, height)),
        2 => Just(Step::Format),
        4 => reload.prop_map(|(at, removed, added)| Step::Reload(at, removed, added)),
        2 => Just(Step::Weave),
    ]
    .boxed()
}

type Steps = BoxedStrategy<Vec<Step>>;

fn steps(of: impl Strategy<Value = Step> + 'static, most: usize) -> Steps {
    prop::collection::vec(of, 1..most).boxed()
}

fn motions() -> Steps {
    steps(prop_oneof![5 => motion(), 1 => record()], 25)
}

fn searches() -> Steps {
    steps(prop_oneof![2 => place(), 1 => motion()], 20)
}

fn selections() -> Steps {
    steps(
        prop_oneof![6 => cursor(), 2 => motion(), 1 => place(), 1 => record()],
        30,
    )
}

fn layouts() -> Steps {
    steps(
        prop_oneof![3 => again(), 2 => motion(), 1 => place(), 1 => cursor(), 1 => record()],
        14,
    )
}

/// How the document is opened: the size of the screen, and whether the table
/// is made to wrap at once, however tall its rows get.
fn opened() -> impl Strategy<Value = (Size, bool)> {
    (20u16..100, 7u16..18, any::<bool>())
        .prop_map(|(width, height, wrapped)| (Size { width, height }, wrapped))
}

/// Opens `file` in two viewers and does `steps` in both.
fn alike(mut file: TableFile, opened: (Size, bool), steps: &[Step]) -> Result<(), TestCaseError> {
    let (mut size, wrapped) = opened;
    let mut pair = Pair::new(file.name(), &file.text(), size);
    let fail = |what: String, differ: String| TestCaseError::fail(format!("{what}: {differ}"));
    pair.alike()
        .map_err(|d| fail("the first frame".into(), d))?;
    if wrapped {
        // With the cursor in the table, whose header is under the others.
        let find = Action::Run("search.start", json!({"pattern": "head0"}));
        let wrap = Action::Run("view.wrap", json!({"enabled": true}));
        for step in [find, wrap] {
            pair.act(&step).map_err(|d| fail(format!("{step:?}"), d))?;
        }
    }
    for (i, step) in steps.iter().enumerate() {
        let actions = step.actions(&mut file, size);
        if let Step::Reload(..) = step {
            pair.write(&file.text());
        }
        if let Step::Resize(width, height) = *step {
            size = Size { width, height };
        }
        for mut action in actions {
            if let Action::Run("nav.goto", to) = &mut action {
                to["path"] = json!(pair.dir.path().join(file.name()));
            }
            pair.act(&action)
                .map_err(|differ| fail(format!("step {i}, {action:?}"), differ))?;
        }
    }
    Ok(())
}

/// `cases` cases, unless `PROPTEST_CASES` says otherwise.
pub(super) fn config(cases: u32) -> ProptestConfig {
    let set = std::env::var("PROPTEST_CASES").ok();
    ProptestConfig {
        max_shrink_iters: 200,
        max_shrink_time: 20_000,
        ..ProptestConfig::with_cases(set.and_then(|set| set.parse().ok()).unwrap_or(cases))
    }
}

proptest! {
    #![proptest_config(config(8))]

    #[test]
    fn a_window_of_a_table_moves_as_the_whole_document(
        file in any_file(), opened in opened(), steps in motions(),
    ) {
        alike(file, opened, &steps)?;
    }

    #[test]
    fn a_window_of_a_table_is_searched_and_come_back_to_as_the_whole_document(
        file in any_file(), opened in opened(), steps in searches(),
    ) {
        alike(file, opened, &steps)?;
    }

    #[test]
    fn a_window_of_a_table_is_selected_and_clicked_as_the_whole_document(
        file in any_file(), opened in opened(), steps in selections(),
    ) {
        alike(file, opened, &steps)?;
    }
}

proptest! {
    // The view of the whole document lays all of it out at each step.
    #![proptest_config(config(5))]

    #[test]
    fn a_window_of_a_table_is_laid_out_again_as_the_whole_document(
        file in any_file(), opened in opened(), steps in layouts(),
    ) {
        alike(file, opened, &steps)?;
    }
}

/// Over tables and steps of a fixed seed, drawn as the properties draw
/// theirs: every stage of a table comes up, rows that are taller than the
/// screen, and the rest of [`REACHED`]; and every table is longer than
/// several windows.
#[test]
fn the_random_tables_and_steps_reach_what_they_are_for() {
    const TABLES: usize = 60;
    let mut runner = TestRunner::new_with_rng(
        Config::default(),
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    );
    let mut reached: BTreeMap<&str, usize> = BTreeMap::new();
    for _ in 0..TABLES {
        let mut draw = |steps: Steps| steps.new_tree(&mut runner).unwrap().current();
        let steps = [motions(), searches(), selections(), layouts()].map(&mut draw);
        let file = any_file().new_tree(&mut runner).unwrap().current();
        let (size, _) = opened().new_tree(&mut runner).unwrap().current();
        let of_file = kinds_of(&file, size);
        for kind in of_file {
            *reached.entry(kind).or_default() += 1;
        }
        let far = |step: &&Step| matches!(step, Step::RecordRow(count) if count.abs() > 200);
        let steps = steps.concat();
        *reached.entry("a far step of the record view").or_default() +=
            steps.iter().filter(far).count();
    }
    println!("of {TABLES} tables: {reached:?}");
    for (kind, least) in REACHED {
        let times = reached.get(kind).copied().unwrap_or(0);
        assert!(times >= *least, "{kind}: {times} of {reached:?}");
    }
}

const REACHED: &[(&str, usize)] = &[
    ("three pieces or more", 60),
    ("csv", 15),
    ("markdown", 15),
    ("natural", 3),
    ("shrunk", 3),
    ("scrolled", 10),
    ("capped", 2),
    ("a row taller than the screen when wrapped", 5),
    ("a run of empty records longer than a piece", 2),
    ("blank lines", 3),
    ("a far step of the record view", 10),
];

fn kinds_of(file: &TableFile, size: Size) -> Vec<&'static str> {
    use pathlamp_layout::{BlockMode, Glyphs, LayoutOptions};
    let (_dir, path) = super::super::temp_file(file.name(), &file.text());
    let mut session = pathlamp_core::Session::new();
    let open = json!({ "path": path });
    session.dispatch("doc.open", open).unwrap();
    let document = session.current_document().unwrap().into_owned();
    let width = usize::from(size.width);
    let table = document.blocks.iter().position(|b| b.rows.len() > 1);
    let table = table.unwrap();
    let mut options = LayoutOptions::default();
    let laid = |options: &LayoutOptions| {
        let pieces = pieces_with_tables(&document, width, options, Glyphs::Unicode);
        let own = pieces.of_block(table);
        let count = own.len();
        let laid = layout_pieces(
            &document,
            &pieces,
            width,
            options,
            Glyphs::Unicode,
            own,
            None,
        );
        (count, laid)
    };
    let tallest = |laid: &pathlamp_layout::Layout| {
        let mut heights = BTreeMap::new();
        for line in &laid.lines {
            *heights.entry(line.row).or_insert(0) += 1;
        }
        heights.into_values().max().unwrap_or(0)
    };
    let (pieces, as_opened) = laid(&options);
    let id = document.blocks[table].id.clone();
    options.block_modes.insert(id, BlockMode::Wrap);
    let (_, wrapped) = laid(&options);
    let rows = &document.blocks[table].rows;
    let empty = |row: &Vec<Vec<_>>| row.iter().all(Vec::is_empty);
    let run = rows.chunk_by(|a, b| empty(a) && empty(b));
    let run = run.map(<[_]>::len).max().unwrap_or(0);
    let stage = match as_opened.tables[0].stage {
        TableStage::Natural => "natural",
        TableStage::ShrinkWrap => "shrunk",
        TableStage::Scroll if tallest(&as_opened) > 2 => "capped",
        _ => "scrolled",
    };
    let is = |holds: bool, kind| holds.then_some(kind);
    let kinds = [
        is(pieces >= 3, "three pieces or more"),
        is(file.csv, "csv"),
        is(!file.csv, "markdown"),
        Some(stage),
        is(
            tallest(&wrapped) > usize::from(size.height),
            "a row taller than the screen when wrapped",
        ),
        is(
            run * rows[0].len() > super::PIECE_CELLS,
            "a run of empty records longer than a piece",
        ),
        is(file.csv && file.text().contains("\n\n"), "blank lines"),
    ];
    kinds.into_iter().flatten().collect()
}
