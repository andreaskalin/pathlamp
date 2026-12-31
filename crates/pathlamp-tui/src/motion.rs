//! The motions: `view.scroll` and `view.goto`.
//!
//! Both are client-side commands on the [`ViewState`]: they change the
//! top layout line and the cursor line, and are error `1006` without a
//! client. Both answer `{ top, line }`: the new top, counted from 0 in
//! layout lines, and the source line (from 1) that top line shows. The
//! document rows are all but the first row of the screen, which is the
//! breadcrumbs bar, and the last, which is the status line.
//!
//! * **The cursor.** A scroll moves the viewport and the cursor rides
//!   along on its screen row; when that puts it inside the scroll margin
//!   it is pushed out to the margin (the margin does not apply at the
//!   ends of the document, where the viewport cannot move). What the
//!   viewport could not scroll, because it is at the end, the cursor
//!   moves instead, so holding `j` walks it to the last line. In a list
//!   a scroll by line steps whole entries ([`crate::entries`]). A goto
//!   puts the cursor on the line it goes to: the top of the screen, as
//!   the top line always was, for `top`, `line`, `percent`, `block` and
//!   `heading`, and the document's last row for `bottom`; `line` with no
//!   value puts it on the last row of the last source line. Block and
//!   heading motion start from the cursor.
//! * **Clamping.** Motions never fail at the ends of the document: the
//!   top stays between 0 and the last position that still fills the
//!   screen, as in `less` (the last line ends up on the last row). A
//!   document shorter than the screen does not move. Block and heading
//!   motion may put the top below that last position (a heading near
//!   the end goes to the top of the screen), and a later scroll never
//!   moves the view back up because of the clamp.
//! * **Lines and percent** are source lines, as `pathlamp-text` counts
//!   them (`TextStore::line_count`), so they do not depend on the wrap
//!   width. Source line N shows at the first layout line whose source
//!   range holds the start of N; a percent P is source line
//!   `1 + (lines - 1) * P / 100` ([`line_of_percent`]). A typed count
//!   replaces `value`. The status line and `view.info` give the
//!   percent of the cursor's source line L as the smallest P that goes
//!   to L, and when L is skipped (a document of more than 101 lines has
//!   fewer percents than lines) the largest P that goes before it
//!   ([`percent_of_line`]): `N%` goes back to the cursor's line, or to
//!   the line just before it, and 0 is the first line, 100 the last.
//! * **Blocks** are the top-level blocks: the first segment of a layout
//!   line's block id. A block starts at its first line with text, not
//!   at the blank lines the layout puts above it, so a code block with
//!   a blank line inside is one block.
//! * **Headings** are found in the layout: the first line of a block
//!   whose runs have a `heading.N…` class. The view holds no outline
//!   data (`pathlamp-markdown` is not a dependency of this crate). In a
//!   `source` document there are none in the layout: the motion steps
//!   the entries of the contents pane's outline ([`crate::toc::Toc`]),
//!   by their source lines.
//! * **Results** (`result`) are no motion in the document shown: the
//!   step to the next match of a project search is a jump to its file,
//!   which [`crate::results`] makes.

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_layout::{Cell, Layout, Line};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::column_motion::{ColumnMotion, Steps};
use crate::ends::Moved;
use crate::toc;
use crate::view::{DocView, ViewState};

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
    /// With something selected the text only scrolls: the selection stays
    /// as it is, and the next motion goes on from its end. The choice of a
    /// link stays too. Default false.
    #[serde(default)]
    keep_selection: bool,
}

/// What `view.goto` moves to.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Target {
    /// The first line.
    Top,
    /// The last page: the last line on the last row.
    Bottom,
    /// The first row of source line `value`; without one, the last row
    /// of the last line.
    Line,
    /// The position `value`, 0 to 100 percent of the source lines.
    Percent,
    /// The next or previous top-level block.
    Block,
    /// The next or previous heading.
    Heading,
    /// The next or previous hunk of a `diff` document.
    Hunk,
    /// The next or previous link of the rows on the screen, scrolled to
    /// sideways when nothing of it is seen.
    Link,
    /// The next or previous character drawn, with the column cursor.
    Char,
    /// The start of the next or previous word, with the column cursor.
    Word,
    /// The end of this or the next word, or of the previous one, with
    /// the column cursor.
    WordEnd,
    /// The row drawn below or above, with the column cursor, which
    /// keeps its column.
    Row,
    /// The first character of the row the column cursor is drawn on.
    LineStart,
    /// The last character of the row the column cursor is drawn on.
    LineEnd,
    /// The next or previous occurrence of the character `value` on the
    /// column cursor's row.
    Find,
    /// The character next to that occurrence, on the cursor's side.
    Till,
    /// The next or previous match of the last project search: its file
    /// opened at its line and column.
    Result,
}

/// The `value` of `view.goto`: a number for a line or a percent, one
/// character for `find` and `till`.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum GotoValue {
    Number(i64),
    Text(String),
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Direction {
    Next,
    Prev,
}

#[derive(Deserialize, JsonSchema)]
struct GotoParams {
    target: Target,
    /// For `block`, `heading`, `link` and `result`, and for `char`,
    /// `word`, `word_end`, `row`, `find` and `till`.
    direction: Option<Direction>,
    /// For `line` (from 1) and `percent`, a number; a typed `count`
    /// replaces it. For `find` and `till`, one character.
    value: Option<GotoValue>,
    /// For `block`, `heading`, `result`, `char`, `word`, `word_end`,
    /// `row`, `find` and `till`, how many to move; a negative count reverses the
    /// direction. For `line` and `percent`, it is `value`. Default 1.
    count: Option<i64>,
}

impl GotoParams {
    /// The line or the percent to go to: the typed count, else `value`,
    /// which is a number.
    fn position(&self) -> Result<Option<i64>, Error> {
        match (self.count, &self.value) {
            (Some(count), _) => Ok(Some(count)),
            (None, Some(GotoValue::Number(value))) => Ok(Some(*value)),
            (None, None) => Ok(None),
            (None, Some(GotoValue::Text(text))) => Err(Error::invalid_params(
                "view.bad_value",
                format!("a line or a percent is a number, not `{text}`"),
            )),
        }
    }

    /// The character `find` and `till` look for: `value`, one character.
    /// A digit may come as a number, as a command string gives it.
    fn character(&self) -> Result<char, Error> {
        let text = match &self.value {
            Some(GotoValue::Text(text)) => text.clone(),
            Some(GotoValue::Number(number)) => number.to_string(),
            None => String::new(),
        };
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Ok(c),
            _ => Err(Error::invalid_params(
                "view.bad_character",
                "find and till need `value`, one character",
            )),
        }
    }

    /// Which way a motion of the column cursor goes, and how many times.
    fn steps(&self) -> Result<Steps, Error> {
        let Some(direction) = self.direction else {
            return Err(Error::invalid_params(
                "view.no_direction",
                "a motion of the column cursor needs `direction=next|prev`",
            ));
        };
        Ok(Steps::new(direction, self.count.unwrap_or(1)))
    }
}

#[derive(Serialize, JsonSchema)]
struct MotionResult {
    /// The first layout line on screen, counted from 0.
    top: usize,
    /// The source line, from 1, that line shows.
    line: usize,
}

/// What `view.goto` answers: where the view moved to in the document
/// it shows, or, for `result`, the location `nav.goto` went to.
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
enum GotoResult {
    Moved(MotionResult),
    /// The location of the match gone to.
    Jumped(serde_json::Value),
}

/// Registers `view.scroll` and `view.goto`, and the bookkeeping of
/// project searches that `view.goto target=result` steps through.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    crate::results::register(registry)?;
    registry.register_with_state(
        CommandSpec::new(
            "view.scroll",
            Layer::View,
            Stability::Unstable,
            "Scrolls the view by `count` (default 1, negative for up) lines, \
             half pages or pages, and stops at the ends of the document. In \
             a list (a results document or a directory) a step of \
             `unit=line` is an entry, however many rows it wraps to: the \
             cursor goes to the next or previous entry and the view shows \
             it whole; an entry taller than the view is scrolled through a \
             row at a time, to its end (going up, to its start), before \
             the step to the next. Elsewhere it is a row. \
             With `keep_selection` (default false) and something selected \
             the text only scrolls: the selection stays as it is, on the \
             screen or not. The place of the column cursor (`view.column`), \
             or with that off of the selection's free end, is remembered: \
             the next motion, `unit` without `keep_selection` too, or change \
             of the selection shows it first and goes on from there. \
             Meanwhile `view.cursor`, `view.info`, the status line and the \
             session tell of the column cursor at that place, and with it \
             off of the line that is current on the screen. In the record \
             view nothing scrolls then. A scroll ends the choice of a link \
             (`view.goto target=link`) unless `keep_selection` is given, \
             with a selection or without; to the rest it makes no \
             difference without one. \
             Returns the new top layout line (from 0) and its source line. \
             Error 1006 (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: ScrollParams| {
            let count = p.count.unwrap_or(1);
            scroll(view, p.unit, count, p.keep_selection)
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "view.goto",
            Layer::View,
            Stability::Unstable,
            "Moves the view to `target`: `top`, `bottom`, `line` (source line \
             `value`, the last one without), `percent` (`value` 0 to 100; \
             error 1002 without one), or the next or previous `block` or \
             `heading` by `direction` (`count` times; at the last one it \
             does nothing; in a source document the headings are its \
             definitions, as `doc.outline` gives them), or `link`: the focus moves to the next or \
             previous link of the rows on the screen and stops at the last, and the view \
             scrolls sideways to one of which nothing is seen. A typed `count` is `value` for `line` and \
             `percent`. Stops at the ends of the document. Eight targets \
             move the column cursor over the characters drawn and scroll \
             the view only when the cursor would leave it: `char`, `word` \
             (the start of the next or previous word), `word_end` and \
             `row` (the row drawn below or above, keeping the column) by \
             `direction`, `count` times or as far as there is; \
             `line_start` and `line_end` of the row the cursor is drawn \
             on; `find` (onto the `count`th next or previous occurrence \
             of the character `value` on that row) and `till` (next to \
             it); with nowhere to go they do nothing. Returns the new \
             top layout line (from 0) and its source line. Error 1002 \
             (view.no_column) for those eight while the column cursor is \
             off (`view.column`). `result` goes to the next or previous \
             match of the last project search (`search.tree`), or of the \
             list narrowed from it (`search.filter_lines`) that the \
             reader was last in, as long as that is open, by \
             `direction`, `count` times, from the match last followed or \
             gone to (with none, `next` is the first and `prev` the last): \
             a jump with `nav.goto` to its file, line and column, which it \
             returns, the results document never current in between; \
             error 1002 (view.no_result) beyond the last or first match \
             and when no results of a project search are open. `hunk` \
             goes to the `@@` line of the next or previous hunk of a diff \
             document by `direction`, `count` times, and stops at the \
             last; error 1002 (view.no_hunk) with no hunk that way, in a \
             document that is not a diff, and in a diff without hunks, \
             the position kept. Error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, p: GotoParams| {
            let view = context.state_mut();
            let height = view.active_rows()?;
            view.go_back_to_move();
            if !matches!(p.target, Target::Link) {
                view.moved_on(Moved::ByCommand);
            }
            if let Target::Result = p.target {
                let Some(direction) = p.direction else {
                    return Err(Error::invalid_params(
                        "view.no_direction",
                        "result motion needs `direction=next|prev`",
                    ));
                };
                if p.count == Some(0) {
                    // Like every motion, no step moves nothing.
                    return Ok(GotoResult::Moved(result(context.state_mut().active())));
                }
                let steps = signed(p.count, direction);
                return crate::results::step(context, steps).map(GotoResult::Jumped);
            }
            let view = context.state_mut();
            if let Target::Hunk = p.target {
                return hunk(view, &p).map(GotoResult::Moved);
            }
            if let Target::Link = p.target {
                let Some(direction) = p.direction else {
                    return Err(Error::invalid_params(
                        "view.no_direction",
                        "link motion needs `direction=next|prev`",
                    ));
                };
                crate::link::move_focus(view, direction, height);
                return Ok(GotoResult::Moved(result(view.active())));
            }
            let outlined = outline_target(view, &p);
            let view = view.active_mut();
            if matches!(
                p.target,
                Target::Top | Target::Bottom | Target::Line | Target::Percent
            ) {
                // The reader says where to be, also when it is here.
                view.held = None;
            }
            match p.target {
                Target::Top => view.place(0, 0),
                Target::Bottom => go_to_bottom(view, height),
                Target::Line => {
                    match p.position()? {
                        Some(line) => {
                            let line = clamp_to(line, 1, view.source_lines.max(1));
                            let row = view.locate_named(line);
                            go_to_line(view, line, row, height);
                            view.place_on_named(line);
                            let moved = result(view);
                            context.state_mut().tell_beside_blank(line);
                            return Ok(GotoResult::Moved(moved));
                        }
                        None => go_to_end(view, height),
                    }
                }
                Target::Percent => {
                    let Some(percent) = p.position()? else {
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
                    let line = line_of_percent(percent, view.source_lines);
                    let row = view.locate(line);
                    go_to_line(view, line, row, height);
                    view.place_on_line_of_row(line);
                }
                Target::Hunk => unreachable!("answered above"),
                Target::Link => unreachable!("answered above"),
                Target::Block | Target::Heading => {
                    let Some(direction) = p.direction else {
                        return Err(Error::invalid_params(
                            "view.no_direction",
                            "block and heading motion need `direction=next|prev`",
                        ));
                    };
                    let from = view.global_cursor();
                    let target = match outlined {
                        Some((line, Some(offset))) => {
                            view.show_place(line, Some(offset), None, height);
                            return Ok(GotoResult::Moved(result(view)));
                        }
                        // The cursor's own line: nowhere to go. Its first
                        // row may be another than the cursor's.
                        Some((line, None)) if Some(line) == view.cursor_source_line() => from,
                        Some((line, None)) => view.locate(line),
                        None => {
                            let headings = !matches!(p.target, Target::Block);
                            view.step_starts(headings, from, signed(p.count, direction))
                        }
                    };
                    if target != from {
                        view.place(target, target);
                    }
                }
                Target::Char => view.move_column(ColumnMotion::Char(p.steps()?), height)?,
                Target::Word => view.move_column(ColumnMotion::Word(p.steps()?), height)?,
                Target::WordEnd => view.move_column(ColumnMotion::WordEnd(p.steps()?), height)?,
                Target::Row => view.move_rows(p.steps()?, height)?,
                Target::LineStart => view.move_column(ColumnMotion::LineStart, height)?,
                Target::LineEnd => view.move_column(ColumnMotion::LineEnd, height)?,
                Target::Find => {
                    let motion = ColumnMotion::Find(p.character()?, p.steps()?);
                    view.move_column(motion, height)?;
                }
                Target::Till => {
                    let motion = ColumnMotion::Till(p.character()?, p.steps()?);
                    view.move_column(motion, height)?;
                }
                Target::Result => unreachable!("answered above"),
            }
            Ok::<_, Error>(GotoResult::Moved(result(view)))
        },
    )
}

/// `view.goto target=hunk`: the cursor to the `@@` line `count` hunks
/// on, as the outline the client holds lists them. Error 1002
/// (view.no_hunk) where there is none that way, in a document that is
/// not a diff, and in a diff without hunks; the position is kept.
fn hunk(view: &mut ViewState, p: &GotoParams) -> Result<MotionResult, Error> {
    let Some(direction) = p.direction else {
        return Err(Error::invalid_params(
            "view.no_direction",
            "hunk motion needs `direction=next|prev`",
        ));
    };
    let no_hunk = |message: &str| Error::nothing_to_do("view.no_hunk", message);
    if !view.active().diff {
        return Err(no_hunk("the document is not a diff: it has no hunks"));
    }
    let line = view.active().cursor_source_line().unwrap_or(1);
    let count = signed(p.count, direction);
    if count == 0 {
        return Ok(result(view.active()));
    }
    let Some(to) = view.toc.hunk_step(line, count) else {
        return Err(no_hunk(if count > 0 {
            "no hunk after this position"
        } else {
            "no hunk before this position"
        }));
    };
    let view = view.active_mut();
    let target = view.locate(to);
    view.place(target, target);
    Ok(result(view))
}

/// `count` (default 1) as a step: negative for `Prev`.
fn signed(count: Option<i64>, direction: Direction) -> i64 {
    let count = count.unwrap_or(1);
    match direction {
        Direction::Next => count,
        Direction::Prev => count.saturating_neg(),
    }
}

/// For heading motion in a `source` document, where the outline the
/// client holds steps to from the cursor's place: the source line, and
/// the source offset when the entry shares its line with another. The
/// cursor's own line where there is nowhere to go; `None` for any
/// other motion or document, which find their targets in the layout.
fn outline_target(view: &ViewState, p: &GotoParams) -> Option<toc::Target> {
    let direction = p.direction?;
    let outlined = view.active().source || view.active().diff;
    if !matches!(p.target, Target::Heading) || !outlined {
        return None;
    }
    let place = view.active().outline_place()?;
    Some(view.toc.step(place, signed(p.count, direction)))
}

/// Puts the view on source line `line`: the cursor on `target`, the
/// layout line it has, the top there too, but not past the last full
/// screen of `height` rows.
fn go_to_line(view: &mut DocView, line: usize, target: usize, height: usize) {
    view.place_at_start_of(line);
    let last_top = view
        .lines_upto(target.saturating_add(height))
        .saturating_sub(height);
    view.place(target.min(last_top), target);
}

/// Puts the view on the last full screen of `height` rows, the cursor on
/// the document's last row, at the last source line that row shows.
/// Every height is measured, but the window holds only the pieces near
/// the screen.
fn go_to_bottom(view: &mut DocView, height: usize) {
    let lines = view.lines_upto(usize::MAX);
    view.place(lines.saturating_sub(height), lines.saturating_sub(1));
    view.place_at_last_line_shown();
}

/// Puts the view at the end of the document: the cursor on the last row
/// of the last source line (the first row of a line of one row, the end
/// of a long wrapped line), the top at the last full screen of `height`
/// rows.
fn go_to_end(view: &mut DocView, height: usize) {
    let target = view.locate_last(view.source_lines.max(1));
    let last_top = view
        .lines_upto(target.saturating_add(height))
        .saturating_sub(height);
    view.place(target.min(last_top), target);
}

/// A line scroll walks the cursor to the scroll margin before the view
/// scrolls: the cursor at `cursor`, above `top + margin` for a step
/// down, or below the last row less the margin for a step up, moves by
/// up to `delta` rows as far as the margin, and what is left of `delta`
/// is the scroll. Without it the scroll would push the cursor into the
/// margin and skip rows. Answers the new cursor and the rest of `delta`.
/// `lines` is the document's layout lines, or any count above
/// `top + rows`.
fn walked_to_margin(
    top: usize,
    cursor: usize,
    delta: i128,
    lines: usize,
    rows: usize,
    margin: usize,
) -> (usize, i128) {
    let to = |line: usize| i128::try_from(line).expect("a line fits");
    let last_row = (top + rows.max(1) - 1).min(lines.saturating_sub(1));
    let target = if delta > 0 {
        (top + margin).min(last_row)
    } else {
        last_row.saturating_sub(margin)
    };
    let gap = to(target) - to(cursor);
    if delta == 0 || gap.signum() != delta.signum() {
        return (cursor, delta);
    }
    let step = if delta > 0 {
        gap.min(delta)
    } else {
        gap.max(delta)
    };
    let cursor = usize::try_from(to(cursor) + step).expect("between two lines");
    (cursor, delta - step)
}

/// The cursor line `cursor` put inside the scroll margin of the viewport
/// from `top`, and inside the viewport, where the viewport still has
/// somewhere to scroll to: at the top and at the end of the document the
/// cursor may reach the edge. `lines` is the document's layout lines, or
/// any count above `top + rows` and `cursor`.
fn kept_in_margin(top: usize, cursor: usize, lines: usize, rows: usize, margin: usize) -> usize {
    let low = if top == 0 { 0 } else { top + margin };
    let last_row = (top + rows.max(1) - 1).min(lines.saturating_sub(1));
    let high = if top + rows >= lines {
        last_row
    } else {
        last_row.saturating_sub(margin)
    };
    cursor
        .min(high)
        .max(low.min(high))
        .min(lines.saturating_sub(1))
}

/// The source line P percent of a document of `lines` source lines goes
/// to: `1 + (lines - 1) * P / 100`.
pub(crate) fn line_of_percent(percent: usize, lines: usize) -> usize {
    1 + lines.saturating_sub(1) * percent / 100
}

/// The percent of the position of source line `line` in a document of
/// `lines` source lines: the smallest P for which [`line_of_percent`]
/// is at least `line`; or, when that skips over `line`, the P before.
/// So `line_of_percent(percent_of_line(L))` is L, or the last line
/// before L that a percent goes to, and percent 0 is line 1 and 100 the
/// last line. A document of one line is at 100.
pub(crate) fn percent_of_line(line: usize, lines: usize) -> u8 {
    let steps = lines.saturating_sub(1);
    if steps == 0 {
        return 100;
    }
    let line = line.clamp(1, lines);
    let mut percent = (100 * (line - 1)).div_ceil(steps);
    if line_of_percent(percent, lines) > line {
        percent -= 1;
    }
    u8::try_from(percent).expect("at most 100")
}

/// Scrolls the view by `count` of `unit`: what `view.scroll` does.
fn scroll(
    view: &mut ViewState,
    unit: Unit,
    count: i64,
    keep_selection: bool,
) -> Result<MotionResult, Error> {
    let height = view.active_rows()?;
    view.moved_on(if keep_selection {
        Moved::ByWheel
    } else {
        Moved::ByCommand
    });
    let step = match unit {
        Unit::Line => 1,
        Unit::HalfPage => (height / 2).max(1),
        Unit::Page => height,
    };
    let delta = i128::from(count) * i128::try_from(step).expect("a step fits");
    let leaves = keep_selection && !view.dir_shown() && view.area().wheel_leaves();
    if leaves {
        // The record shown is the cursor's: there is nothing to scroll.
        if view.area().record_view().is_some() {
            return Ok(result(view.area()));
        }
        view.remember();
    } else {
        view.go_back_to_move();
    }
    if matches!(unit, Unit::Line) && view.active().list && !leaves {
        let margin = view.effective_margin(height);
        let view = view.active_mut();
        view.step_entries(count, height, margin);
        return Ok(result(view));
    }
    let margin = view.effective_margin(height);
    let view = view.active_mut();
    let (old_top, old_cursor) = (view.global_top(), view.global_cursor());
    let (old_cursor, delta) = if matches!(unit, Unit::Line) && !leaves {
        let lines = view.lines_upto(old_top.saturating_add(height));
        walked_to_margin(old_top, old_cursor, delta, lines, height, margin)
    } else {
        (old_cursor, delta)
    };
    let reach = usize::try_from(delta.max(0)).unwrap_or(usize::MAX);
    let total = view.lines_upto(old_top.saturating_add(reach).saturating_add(height));
    let top = scrolled(old_top, delta, total, height);
    let moved =
        i128::try_from(top).expect("a line fits") - i128::try_from(old_top).expect("a line fits");
    let row = old_cursor.saturating_sub(old_top);
    let cursor = i128::try_from(top + row).expect("a line fits") + (delta - moved);
    let cursor = usize::try_from(cursor.max(0)).unwrap_or(usize::MAX);
    let total = view.lines_upto(cursor.max(top.saturating_add(height)));
    let cursor = kept_in_margin(top, cursor, total, height, margin);
    view.place(top, cursor);
    Ok(result(view))
}

/// Scrolls the view by `count` lines, or entries in a list:
/// `view.scroll unit=line`.
pub(crate) fn scroll_lines(view: &mut ViewState, count: i64) -> Result<(), Error> {
    scroll(view, Unit::Line, count, false).map(drop)
}

fn result(view: &DocView) -> MotionResult {
    MotionResult {
        top: view.global_top(),
        line: view.top_source_line(),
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
/// first that shows text of the source and whose source range holds the
/// line's start; or else the last line that starts at or before it,
/// which for a blank source line is the blank spacing line that stands
/// for it, and for a line drawn as a frame or a divider (a fence, a
/// table's delimiter line) is that frame or divider.
///
/// A line that shows nothing of the source is not asked whether its
/// range holds the line: a table's divider reaches to the first cell of
/// the first row, and that row's source line is the row, not the
/// divider.
///
/// This goes by the ranges of the layout, in which a table row that wraps is
/// on its first line: [`Lines::first_showing`](crate::line_source::Lines)
/// says which of its lines shows the source line.
pub(crate) fn first_layout_line(layout: &Layout, line: usize) -> usize {
    let shows = |l: &Line| shows_line(l, line);
    layout
        .lines
        .iter()
        .enumerate()
        .position(|(index, l)| shows(l) && shows_source(layout, index, l))
        .or_else(|| {
            layout
                .lines
                .iter()
                .rposition(|l| l.source.start.line <= line)
        })
        .unwrap_or(0)
}

/// Whether the source range of layout line `l` holds source line `line`.
pub(crate) fn shows_line(l: &Line, line: usize) -> bool {
    let (start, end) = (l.source.start, l.source.end);
    // An end at column 1 is the start of the next line, not on it.
    let end_line = if end.col == 1 && end.offset > start.offset {
        end.line - 1
    } else {
        end.line
    };
    start.line <= line && line <= end_line
}

/// The last layout line of the run that shows source line `line`: from
/// [`first_layout_line`] on, as long as the next layout line shows text
/// of the same source line (a wrapped line has a row for each piece).
pub(crate) fn last_layout_line(layout: &Layout, line: usize) -> usize {
    let first = first_layout_line(layout, line);
    let mut last = first;
    while let Some(next) = layout.lines.get(last + 1) {
        if !(shows_line(next, line) && shows_source(layout, last + 1, next)) {
            break;
        }
        last += 1;
    }
    last
}

/// Whether a cell of layout line `index` shows something of the source.
pub(crate) fn shows_source(layout: &Layout, index: usize, line: &Line) -> bool {
    (0..crate::view::line_width(line))
        .any(|col| layout.map.to_source(Cell { line: index, col }).is_some())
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
pub(crate) fn block_starts(layout: &Layout) -> Vec<usize> {
    starts_by(layout, |line| line.block.split('.').next().unwrap_or(""))
}

/// Where each heading starts.
pub(crate) fn heading_starts(layout: &Layout) -> Vec<usize> {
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
pub(crate) fn stepped(starts: &[usize], top: usize, count: i64) -> usize {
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

#[cfg(test)]
mod tests {
    use super::{line_of_percent, percent_of_line};

    #[test]
    fn a_percent_goes_back_to_the_line_it_was_read_from() {
        for lines in 1..=400 {
            for line in 1..=lines {
                let percent = usize::from(percent_of_line(line, lines));
                let back = line_of_percent(percent, lines);
                assert!(percent <= 100);
                assert!(back <= line, "{percent}% of {lines} from {line}: {back}");
                if lines <= 101 {
                    assert_eq!(back, line, "{percent}% of {lines}: every line is reachable");
                }
                // Reading it again gives the same percent: a fixed point.
                assert_eq!(usize::from(percent_of_line(back, lines)), percent);
            }
        }
    }

    #[test]
    fn a_skipped_line_reads_as_the_percent_that_goes_to_the_line_before_it() {
        // 1001 lines: 10 lines per percent, so 1% is line 11.
        assert_eq!(percent_of_line(11, 1001), 1);
        assert_eq!(percent_of_line(12, 1001), 1);
        assert_eq!(percent_of_line(20, 1001), 1);
        assert_eq!(percent_of_line(21, 1001), 2);
        assert_eq!(percent_of_line(2, 1001), 0);
    }

    #[test]
    fn the_ends_are_0_and_100_and_the_percent_never_goes_down() {
        for lines in 2..=300 {
            assert_eq!(percent_of_line(1, lines), 0, "{lines}");
            assert_eq!(percent_of_line(lines, lines), 100, "{lines}");
            let percents: Vec<u8> = (1..=lines).map(|l| percent_of_line(l, lines)).collect();
            assert!(percents.windows(2).all(|w| w[0] <= w[1]), "{lines}");
        }
        assert_eq!(percent_of_line(1, 1), 100, "a one-line document");
        assert_eq!(percent_of_line(1, 0), 100, "no lines");
    }
}
