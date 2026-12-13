//! Property: for any document of 1 to 2 000 `line` blocks, any screen
//! and any sequence of motions and jumps, the windowed view lands where
//! the view of today lands, which laid out the whole document, and its
//! window holds the cursor.
//!
//! The oracle is today's view kept whole in [`super::oracle`], a frozen
//! copy of this crate's source: the same steps are dispatched to a
//! client of it and to a client of the crate, and after each step the
//! two must agree on whether the command succeeded (and its error code
//! when it did not), on the cursor's source line and on the top line's
//! source line. The windowed view's window must hold the cursor's block,
//! be no larger than the bound, and be what its layout holds: the
//! layout's lines are those of the window's blocks, from its first block
//! to its last.

use proptest::prelude::*;
use proptest::sample::Index;
use serde_json::{Value, json};

use super::oracle;
use super::{EventLoop, Size, caps, dispatch, temp_file, viewing, window_bound};
use crate::front_end::Viewing;

/// One motion or jump, as a command and its parameters.
#[derive(Debug, Clone)]
enum Step {
    /// `view.scroll` by `count` of a unit.
    Scroll(&'static str, i64),
    /// `view.goto target=line`, to the line an index picks, or to the
    /// last line without one.
    Line(Option<Index>),
    /// `view.goto target=percent`.
    Percent(u8),
    /// `view.goto target=block`, next or previous.
    Block(bool),
    /// `view.cursor line=`, to the line an index picks.
    Cursor(Index),
    /// `search.start` for the token of the line an index picks, forward
    /// or backward.
    Search(Index, bool),
    /// `mark.set name=a` where the reader is.
    MarkSet,
    /// `mark.jump name=a`.
    MarkJump,
    /// `nav.back`.
    Back,
    /// `nav.forward`.
    Forward,
    /// `view.column enabled=`: the column cursor on or off. Only
    /// [`whole_numbers_agree_with_the_whole_document_view`] and
    /// [`cursor_and_selection_steps_land_where_the_whole_document_view_lands`]
    /// take it, and the steps below only the latter.
    Column(bool),
    /// `view.cursor line= col=`: the column cursor placed on the line an
    /// index picks, at a column from 1.
    CursorCol(Index, u16),
    /// A key, as typed (`keys.feed`): in the cursor mode a motion of the
    /// column cursor, and with a selection started one that extends it.
    Key(&'static str),
    /// `sel.start mode=char`, or `mode=line` when false.
    SelStart(bool),
    /// `sel.yank target=selection`.
    Yank,
    /// `sel.clear`.
    SelClear,
}

impl Step {
    /// The command for a document of `lines` lines. A picked line runs
    /// to two past the last, so that lines outside the document are
    /// asked for too.
    fn command(&self, lines: usize) -> (&'static str, Value) {
        let pick = |index: &Index| index.index(lines + 2) + 1;
        match self {
            Step::Scroll(unit, count) => ("view.scroll", json!({"unit": unit, "count": count})),
            Step::Line(None) => ("view.goto", json!({"target": "line"})),
            Step::Line(Some(index)) => {
                ("view.goto", json!({"target": "line", "value": pick(index)}))
            }
            Step::Percent(percent) => ("view.goto", json!({"target": "percent", "value": percent})),
            Step::Block(next) => (
                "view.goto",
                json!({"target": "block", "direction": if *next { "next" } else { "prev" }}),
            ),
            Step::Cursor(index) => ("view.cursor", json!({"line": pick(index)})),
            Step::Search(index, forward) => (
                "search.start",
                json!({
                    "pattern": format!("L{}x", pick(index)),
                    "direction": if *forward { "forward" } else { "backward" },
                }),
            ),
            Step::MarkSet => ("mark.set", json!({"name": "a"})),
            Step::MarkJump => ("mark.jump", json!({"name": "a"})),
            Step::Back => ("nav.back", json!({})),
            Step::Forward => ("nav.forward", json!({})),
            Step::Column(enabled) => ("view.column", json!({"enabled": enabled})),
            Step::CursorCol(index, col) => {
                ("view.cursor", json!({"line": pick(index), "col": col}))
            }
            Step::Key(key) => ("keys.feed", json!({"keys": key})),
            Step::SelStart(chars) => (
                "sel.start",
                json!({"mode": if *chars { "char" } else { "line" }}),
            ),
            Step::Yank => ("sel.yank", json!({"target": "selection"})),
            Step::SelClear => ("sel.clear", json!({})),
        }
    }
}

fn step() -> impl Strategy<Value = Step> {
    let unit = prop_oneof![Just("line"), Just("half_page"), Just("page")];
    let count = prop_oneof![1i64..=40, -40i64..=-1];
    prop_oneof![
        6 => (unit, count).prop_map(|(unit, count)| Step::Scroll(unit, count)),
        3 => proptest::option::of(any::<Index>()).prop_map(Step::Line),
        2 => (0u8..=100).prop_map(Step::Percent),
        1 => any::<bool>().prop_map(Step::Block),
        2 => any::<Index>().prop_map(Step::Cursor),
        2 => (any::<Index>(), any::<bool>()).prop_map(|(index, forward)| Step::Search(index, forward)),
        1 => Just(Step::MarkSet),
        1 => Just(Step::MarkJump),
        2 => Just(Step::Back),
        1 => Just(Step::Forward),
    ]
}

/// A document of 1 to 2 000 lines: each empty, or `L<line>x` and up to
/// 100 more characters of words, so that lines wrap at narrow widths.
fn document() -> impl Strategy<Value = String> {
    let line = proptest::option::weighted(0.85, 0usize..=100);
    proptest::collection::vec(line, 1..=2000).prop_map(|lines| {
        lines
            .iter()
            .enumerate()
            .map(|(i, extra)| match extra {
                None => String::new(),
                Some(extra) => {
                    let words = "lorem ipsum dolor sit amet ".repeat(4);
                    format!("L{}x {}", i + 1, &words[..*extra])
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// A client of the oracle, today's view, of `size` showing the file at
/// `path`; the first frame is drawn. Its `clip.copy` is the stand-in
/// [`super::clip_copy`], as the windowed view's is.
pub(super) fn oracle_viewing(path: &std::path::Path, size: Size) -> oracle::EventLoop {
    use oracle::Viewing as _;
    let session = pathlamp_core::Session::with_extensions(&[oracle::register, super::clip_copy]);
    let size = oracle::Size {
        width: size.width,
        height: size.height,
    };
    let mut event_loop = oracle::EventLoop::new(session, oracle::Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), pathlamp_layout::Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

/// [`dispatch`] to the oracle's client.
pub(super) fn oracle_dispatch(
    event_loop: &mut oracle::EventLoop,
    method: &str,
    params: Value,
) -> Result<Value, Value> {
    let (reply, answer) = std::sync::mpsc::channel();
    event_loop
        .sender()
        .send(oracle::Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

/// Where a view is: the cursor's source line and the top line's.
#[derive(Debug, PartialEq, Eq)]
struct Place {
    cursor: Option<usize>,
    top: Option<usize>,
}

fn place(event_loop: &mut EventLoop) -> Place {
    let position = event_loop.view_mut().area().position();
    Place {
        cursor: position.map(|p| p.line),
        top: position.map(|p| p.top_line),
    }
}

fn oracle_place(event_loop: &mut oracle::EventLoop) -> Place {
    use oracle::Viewing as _;
    let position = event_loop.view_mut().active().position();
    Place {
        cursor: position.map(|p| p.line),
        top: position.map(|p| p.top_line),
    }
}

/// Whether a command succeeded, and its error code when it did not.
fn outcome(result: &Result<Value, Value>) -> Result<(), Value> {
    result
        .as_ref()
        .map(|_| ())
        .map_err(|error| error["code"].clone())
}

/// Checks the windowed view's window after `step`: it holds the cursor's
/// block, is no larger than the bound, and is what the layout holds.
fn check_window(event_loop: &mut EventLoop, height: u16, step: &str) -> Result<(), TestCaseError> {
    let view = event_loop.view_mut().area();
    let window = view.window();
    let cursor = view.cursor_source_line();
    let lines: Vec<usize> = view
        .layout
        .lines
        .iter()
        .map(|line| line.source.start.line)
        .collect();
    prop_assert!(
        window.len() <= window_bound(height),
        "{}: the window {:?} holds at most {} blocks",
        step,
        window,
        window_bound(height)
    );
    if let Some(cursor) = cursor {
        prop_assert!(
            window.contains(&(cursor - 1)),
            "{}: the window {:?} holds the cursor's line {}",
            step,
            window,
            cursor
        );
    }
    prop_assert_eq!(
        lines.first().copied(),
        (!window.is_empty()).then_some(window.start + 1)
    );
    prop_assert_eq!(
        lines.last().copied(),
        (!window.is_empty()).then_some(window.end)
    );
    prop_assert!(
        lines
            .windows(2)
            .all(|pair| pair[0] <= pair[1] && pair[1] <= pair[0] + 1),
        "{}: the layout's lines are the window's blocks in order, none left out",
        step
    );
    Ok(())
}

/// The case count: 32 unless `PROPTEST_CASES` says otherwise.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 32;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn motions_and_jumps_land_where_the_whole_document_view_lands(
        text in document(),
        width in 20u16..=80,
        height in 8u16..=30,
        steps in proptest::collection::vec(step(), 1..=20),
    ) {
        let lines = text.split('\n').count();
        let (_tmp, path) = temp_file("property.txt", &text);
        let size = Size { width, height };
        let (mut windowed, _) = viewing(&path, size, false);
        let mut whole = oracle_viewing(&path, size);
        prop_assert_eq!(place(&mut windowed), oracle_place(&mut whole), "the first frame");
        check_window(&mut windowed, height, "the first frame")?;
        for (i, step) in steps.iter().enumerate() {
            let (method, params) = step.command(lines);
            let what = format!("step {i}: {method} {params}");
            let got = dispatch(&mut windowed, method, params.clone());
            let want = oracle_dispatch(&mut whole, method, params);
            prop_assert_eq!(outcome(&got), outcome(&want), "{}", what);
            prop_assert_eq!(place(&mut windowed), oracle_place(&mut whole), "{}", what);
            check_window(&mut windowed, height, &what)?;
        }
        let _ = std::fs::remove_file(&path);
    }
}

// ---------------------------------------------------------------------
// Criterion 7: the whole document's numbers.
// ---------------------------------------------------------------------

/// The steps of the property above, and the column cursor turned on or
/// off: the window stays within the bound either way.
fn indexed_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        9 => step(),
        1 => any::<bool>().prop_map(Step::Column),
    ]
}

/// A command's result with an error reduced to its code, so that two
/// views' results can be compared.
fn comparable(result: Result<Value, Value>) -> Result<Value, Value> {
    result.map_err(|error| error["code"].clone())
}

/// Checks the area's window after `step`: no larger than the bound,
/// whatever the view is doing. There is no wide-window rule: the column
/// cursor, a selection, the record view, hints and a focused link keep a
/// window too.
fn check_rule(windowed: &mut EventLoop, height: u16, step: &str) -> Result<(), TestCaseError> {
    let window = windowed.view_mut().area().window();
    prop_assert!(
        window.len() <= window_bound(height),
        "{}: the window {:?} holds at most {} blocks",
        step,
        window,
        window_bound(height)
    );
    Ok(())
}

proptest! {
    #![proptest_config(config())]

    /// `view.info` (its `top`, `percent` and the rest), the result of
    /// every step (`view.scroll`'s and `view.goto`'s `top`, `view.cursor`'s
    /// `index`, and every other command's) and `view.cursor`'s report
    /// after every step are the whole document's numbers: what the
    /// oracle, which lays out the whole document, answers.
    #[test]
    fn whole_numbers_agree_with_the_whole_document_view(
        text in document(),
        width in 20u16..=80,
        height in 8u16..=30,
        steps in proptest::collection::vec(indexed_step(), 1..=20),
    ) {
        let lines = text.split('\n').count();
        let (_tmp, path) = temp_file("numbers.txt", &text);
        let size = Size { width, height };
        let (mut windowed, _) = viewing(&path, size, false);
        let mut whole = oracle_viewing(&path, size);
        let info = json!({});
        prop_assert_eq!(
            comparable(dispatch(&mut windowed, "view.info", info.clone())),
            comparable(oracle_dispatch(&mut whole, "view.info", info.clone())),
            "view.info of the first frame"
        );
        check_rule(&mut windowed, height, "the first frame")?;
        for (i, step) in steps.iter().enumerate() {
            let (method, params) = step.command(lines);
            let what = format!("step {i}: {method} {params}");
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, method, params.clone())),
                comparable(oracle_dispatch(&mut whole, method, params)),
                "{}: the result",
                what
            );
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "view.info", info.clone())),
                comparable(oracle_dispatch(&mut whole, "view.info", info.clone())),
                "{}: view.info",
                what
            );
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "view.cursor", info.clone())),
                comparable(oracle_dispatch(&mut whole, "view.cursor", info.clone())),
                "{}: view.cursor",
                what
            );
            check_rule(&mut windowed, height, &what)?;
        }
        let _ = std::fs::remove_file(&path);
    }
}

// ---------------------------------------------------------------------
// viewport-layout-cursor: the column cursor and the selection.
// ---------------------------------------------------------------------

/// The keys of the cursor mode's motions (`docs/decisions.md`, P45 and
/// P48): outside the mode they are the pager's keys, as typed.
const KEYS: [&str; 9] = ["j", "k", "w", "b", "e", "h", "l", "0", "$"];

/// The steps of the first property, and the column cursor's and the
/// selection's: `view.column`, `view.cursor col=`, the column motions by
/// key, `sel.start`, the motions that extend it, `sel.yank` and
/// `sel.clear`.
fn cursor_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => step(),
        2 => any::<bool>().prop_map(Step::Column),
        2 => (any::<Index>(), 1u16..=120).prop_map(|(index, col)| Step::CursorCol(index, col)),
        8 => proptest::sample::select(KEYS.to_vec()).prop_map(Step::Key),
        2 => any::<bool>().prop_map(Step::SelStart),
        1 => Just(Step::Yank),
        1 => Just(Step::SelClear),
    ]
}

proptest! {
    #![proptest_config(config())]

    /// With the column cursor and the selection in play, every step
    /// lands where the oracle, which lays out the whole document, lands:
    /// the step's result (a key's commands and theirs), the cursor's and
    /// the top line's source line, `view.cursor` (its `col` and `offset`
    /// with the column cursor on), the selection (`sel.get`'s range and
    /// text) and the text a yank copies agree after every step; and the
    /// window holds the cursor, is what the layout holds and is within
    /// the bound in every state.
    #[test]
    fn cursor_and_selection_steps_land_where_the_whole_document_view_lands(
        text in document(),
        width in 20u16..=80,
        height in 8u16..=30,
        steps in proptest::collection::vec(cursor_step(), 1..=30),
    ) {
        let lines = text.split('\n').count();
        let (_tmp, path) = temp_file("cursor.txt", &text);
        let size = Size { width, height };
        let (mut windowed, _) = viewing(&path, size, false);
        let mut whole = oracle_viewing(&path, size);
        let _ = super::copied();
        let none = json!({});
        check_window(&mut windowed, height, "the first frame")?;
        for (i, step) in steps.iter().enumerate() {
            let (method, params) = step.command(lines);
            let what = format!("step {i}: {method} {params}");
            let got = comparable(dispatch(&mut windowed, method, params.clone()));
            let got_copied = super::copied();
            let want = comparable(oracle_dispatch(&mut whole, method, params));
            let want_copied = super::copied();
            prop_assert_eq!(got, want, "{}: the result", what);
            prop_assert!(
                got_copied == want_copied,
                "{}: the text copied, {:?} bytes against {:?}",
                what,
                got_copied.iter().map(String::len).collect::<Vec<_>>(),
                want_copied.iter().map(String::len).collect::<Vec<_>>()
            );
            prop_assert_eq!(place(&mut windowed), oracle_place(&mut whole), "{}", what);
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "view.cursor", none.clone())),
                comparable(oracle_dispatch(&mut whole, "view.cursor", none.clone())),
                "{}: view.cursor",
                what
            );
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "sel.get", none.clone())),
                comparable(oracle_dispatch(&mut whole, "sel.get", none.clone())),
                "{}: sel.get",
                what
            );
            check_window(&mut windowed, height, &what)?;
        }
        let _ = std::fs::remove_file(&path);
    }
}
