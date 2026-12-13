//! The line-number gutter of a source document (`view.line_numbers`).
//!
//! The numbers are a column of the client, outside the text: the layout
//! is made `width` columns narrower and the text drawn after the gutter,
//! so a wrapped line wraps inside the text column and its continuation
//! rows have a blank gutter. The numbers are the source lines of the
//! document (`Line::source`), right-aligned in as many digits as the
//! highest line number, with one space after them. A markdown document
//! has none.

use pathlamp_layout::Line;
use pathlamp_theme::Theme;
use ratatui::buffer::Buffer;

use crate::window_tests::oracle::style::cell_style;

/// The class whose style the numbers are drawn in.
const CLASS: &str = "rule";

/// The columns the gutter takes for a document of `source_lines` lines:
/// the digits of the highest number and a space.
pub(crate) fn width(source_lines: usize) -> usize {
    source_lines.max(1).to_string().len() + 1
}

/// Whether `layout_line` is the first row of its source line, the one
/// that gets the number; `previous` is the layout line above it.
pub(crate) fn numbered(line: &Line, previous: Option<&Line>) -> bool {
    previous.is_none_or(|before| before.source.start.line != line.source.start.line)
}

/// Draws the gutter of row `y` in the `width` columns from `x`: the
/// number of `line` when it is [`numbered`], else blanks.
pub(crate) fn draw(
    buffer: &mut Buffer,
    theme: &Theme,
    (x, y, width): (u16, u16, usize),
    line: &Line,
    previous: Option<&Line>,
) {
    if !numbered(line, previous) {
        return;
    }
    let digits = width.saturating_sub(1);
    let text = format!("{:>digits$}", line.source.start.line);
    buffer.set_stringn(x, y, text, digits, cell_style(&theme.resolve(CLASS)));
}
