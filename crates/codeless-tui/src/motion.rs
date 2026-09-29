//! The motions: `view.scroll` and `view.goto`.
//!
//! Both are client-side commands on the [`ViewState`]: they change the
//! top layout line and nothing else, and are error `1006` without a
//! client. Both answer `{ top, line }`: the new top, counted from 0 in
//! layout lines, and the source line (from 1) that top line shows.
//!
//! * **Clamping.** Motions never fail at the ends of the document: the
//!   top stays between 0 and the last position that still fills the
//!   screen, as in `less` (the last line ends up on the last row). A
//!   document shorter than the screen does not move. Block and heading
//!   motion may put the top below that last position (a heading near
//!   the end goes to the top of the screen), and a later scroll never
//!   moves the view back up because of the clamp.
//! * **Lines and percent** are source lines, as `codeless-text` counts
//!   them (`TextStore::line_count`), so they do not depend on the wrap
//!   width. Source line N shows at the first layout line whose source
//!   range holds the start of N; a percent P is source line
//!   `1 + (lines - 1) * P / 100`. A typed count replaces `value`.
//! * **Blocks** are the top-level blocks: the first segment of a layout
//!   line's block id. A block starts at its first line with text, not
//!   at the blank lines the layout puts above it, so a code block with
//!   a blank line inside is one block.
//! * **Headings** are found in the layout: the first line of a block
//!   whose runs have a `heading.N…` class. The view holds no outline
//!   data (`codeless-markdown` is not a dependency of this crate).

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_layout::{Layout, Line};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::view::ViewState;

/// How far `view.scroll` moves for one count.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Unit {
    /// One line.
    Line,
    /// Half the height of the screen.
    HalfPage,
    /// The height of the screen.
    Page,
}

#[derive(Deserialize, JsonSchema)]
struct ScrollParams {
    /// How far one count moves.
    unit: Unit,
    /// How many, negative for up. Default 1.
    count: Option<i64>,
}

/// What `view.goto` moves to.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Target {
    /// The first line.
    Top,
    /// The last page: the last line on the last row.
    Bottom,
    /// The source line `value`; the last line without one.
    Line,
    /// The position `value`, 0 to 100 percent of the source lines.
    Percent,
    /// The next or previous top-level block.
    Block,
    /// The next or previous heading.
    Heading,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Next,
    Prev,
}

#[derive(Deserialize, JsonSchema)]
struct GotoParams {
    target: Target,
    /// For `block` and `heading`.
    direction: Option<Direction>,
    /// For `line` (from 1) and `percent`. A typed `count` replaces it.
    value: Option<i64>,
    /// For `block` and `heading`, how many to move; a negative count
    /// reverses the direction. For `line` and `percent`, it is `value`.
    /// Default 1.
    count: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
struct MotionResult {
    /// The first layout line on screen, counted from 0.
    top: usize,
    /// The source line, from 1, that line shows.
    line: usize,
}

/// Registers `view.scroll` and `view.goto`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.scroll",
            Layer::View,
            Stability::Unstable,
            "Scrolls the view by `count` (default 1, negative for up) lines, \
             half pages or pages, and stops at the ends of the document. \
             Returns the new top layout line (from 0) and its source line. \
             Error 1006 (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: ScrollParams| {
            let height = usize::from(view.client_size()?.height);
            let step = match p.unit {
                Unit::Line => 1,
                Unit::HalfPage => (height / 2).max(1),
                Unit::Page => height,
            };
            let count = p.count.unwrap_or(1);
            let delta = i128::from(count) * i128::try_from(step).expect("a step fits");
            view.top = scrolled(view.top, delta, view.layout.lines.len(), height);
            Ok::<_, Error>(result(view))
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "view.goto",
            Layer::View,
            Stability::Unstable,
            "Moves the view to `target`: `top`, `bottom`, `line` (source line \
             `value`, the last one without), `percent` (`value` 0 to 100; \
             error 1002 without one), or the next or previous `block` or \
             `heading` by `direction` (`count` times; at the last one it \
             does nothing). A typed `count` is `value` for `line` and \
             `percent`. Stops at the ends of the document. Returns the new \
             top layout line (from 0) and its source line. Error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: GotoParams| {
            let height = usize::from(view.client_size()?.height);
            let last_top = view.layout.lines.len().saturating_sub(height);
            match p.target {
                Target::Top => view.top = 0,
                Target::Bottom => view.top = last_top,
                Target::Line => {
                    let line = match p.count.or(p.value) {
                        Some(line) => clamp_to(line, 1, view.source_lines.max(1)),
                        None => view.source_lines.max(1),
                    };
                    view.top = first_layout_line(&view.layout, line).min(last_top);
                }
                Target::Percent => {
                    let Some(percent) = p.count.or(p.value) else {
                        return Err(Error::nothing_to_do(
                            "view.no_value",
                            "a percent needs a value, or a typed count",
                        ));
                    };
                    if !(0..=100).contains(&percent) {
                        return Err(Error::invalid_params(
                            "view.bad_value",
                            format!("a percent is 0 to 100, not {percent}"),
                        ));
                    }
                    let percent = usize::try_from(percent).expect("checked");
                    let line = 1 + view.source_lines.saturating_sub(1) * percent / 100;
                    view.top = first_layout_line(&view.layout, line).min(last_top);
                }
                Target::Block | Target::Heading => {
                    let Some(direction) = p.direction else {
                        return Err(Error::invalid_params(
                            "view.no_direction",
                            "block and heading motion need `direction=next|prev`",
                        ));
                    };
                    let starts = match p.target {
                        Target::Block => block_starts(&view.layout),
                        _ => heading_starts(&view.layout),
                    };
                    let mut count = p.count.unwrap_or(1);
                    if matches!(direction, Direction::Prev) {
                        count = count.saturating_neg();
                    }
                    view.top = stepped(&starts, view.top, count);
                }
            }
            Ok::<_, Error>(result(view))
        },
    )
}

fn result(view: &ViewState) -> MotionResult {
    MotionResult {
        top: view.top,
        line: view
            .layout
            .lines
            .get(view.top)
            .map_or(1, |line| line.source.start.line),
    }
}

fn clamp_to(value: i64, low: usize, high: usize) -> usize {
    usize::try_from(value.max(0)).map_or(high, |value| value.clamp(low, high))
}

/// `top` moved by `delta` lines in a document of `total` lines on a
/// screen of `height` rows. Down stops at the last full screen, but
/// never moves up to get there; up stops at 0.
fn scrolled(top: usize, delta: i128, total: usize, height: usize) -> usize {
    let last_top = total.saturating_sub(height).max(top);
    let moved = i128::try_from(top).expect("a line fits") + delta;
    usize::try_from(moved.clamp(0, i128::try_from(last_top).expect("a line fits")))
        .expect("clamped")
}

/// The first layout line that shows source line `line` (from 1): the
/// first with text whose source range holds the line's start, or else
/// the last line that starts at or before it. Blank spacing lines do
/// not count: their source is the point where the next block starts.
fn first_layout_line(layout: &Layout, line: usize) -> usize {
    let shows = |l: &Line| {
        let (start, end) = (l.source.start, l.source.end);
        // An end at column 1 is the start of the next line, not on it.
        let end_line = if end.col == 1 && end.offset > start.offset {
            end.line - 1
        } else {
            end.line
        };
        start.line <= line && line <= end_line
    };
    layout
        .lines
        .iter()
        .position(|l| !is_blank(l) && shows(l))
        .or_else(|| {
            layout
                .lines
                .iter()
                .rposition(|l| l.source.start.line <= line)
        })
        .unwrap_or(0)
}

fn is_blank(line: &Line) -> bool {
    line.runs.iter().all(|run| run.text.is_empty())
}

/// The layout lines where a block starts: the first line with text of
/// each run of lines of one block, blank spacing lines skipped. `key`
/// names the block a line belongs to.
fn starts_by<'a>(layout: &'a Layout, key: impl Fn(&'a Line) -> &'a str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut previous = None;
    for (index, line) in layout.lines.iter().enumerate() {
        if is_blank(line) {
            continue;
        }
        let id = key(line);
        if previous != Some(id) {
            starts.push(index);
        }
        previous = Some(id);
    }
    starts
}

/// Where each top-level block starts: `b3.1.1` belongs to `b3`.
fn block_starts(layout: &Layout) -> Vec<usize> {
    starts_by(layout, |line| line.block.split('.').next().unwrap_or(""))
}

/// Where each heading starts.
fn heading_starts(layout: &Layout) -> Vec<usize> {
    starts_by(layout, |line| line.block.as_str())
        .into_iter()
        .filter(|&index| {
            layout.lines[index]
                .runs
                .iter()
                .any(|run| run.class.starts_with("heading."))
        })
        .collect()
}

/// `top` moved `count` starts on (back if negative), or where it is
/// when there is none that far: a motion stops at the last or the first
/// start, and at none it is a no-op.
fn stepped(starts: &[usize], top: usize, count: i64) -> usize {
    let mut top = top;
    for _ in 0..count.unsigned_abs() {
        let next = if count > 0 {
            starts.iter().copied().find(|&start| start > top)
        } else {
            starts.iter().copied().rev().find(|&start| start < top)
        };
        match next {
            Some(start) => top = start,
            None => break,
        }
    }
    top
}
