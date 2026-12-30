//! The status line: the last row of the screen.
//!
//! From left to right it shows the path the document was opened with,
//! the keys pending (`2`, `g`), and the message slot, and right-aligned
//! the cursor's position, `line/total percent%`: the cursor's source
//! line and the number of source lines, and the percent `view.info`
//! reports (see [`crate::motion::percent_of_line`]: what
//! `view.goto target=percent` goes back to). It is a function of the
//! view state and nothing else.
//!
//! While the directory pane has focus the path is that of the entry under
//! its cursor, relative to the project root.
//!
//! The row is drawn in the `status` class, reversed by the built-in
//! themes; the pending keys in `status.pending`, the message in
//! `status.message` and the position in `status.position`. One blank
//! column is kept at each end of the row.
//!
//! When the row is too narrow for everything, the position is kept whole
//! and the pending keys next; the path loses its beginning to an
//! ellipsis (`…`, `...` with the ASCII glyph set) and the message its
//! end, the message keeping at least two thirds of the room: it says
//! what just happened (`copied: <url>`), the path is there all along.
//! The mouse state sits left of the position: `mouse` when reporting is
//! on, `mouse off` when released, `no mouse` when the session cannot
//! use it; it is dropped first, when the rest of the line would keep
//! fewer than `MIN_LEFT` columns.
//! The cursor mode is a word left of that: `cursor` while the mode
//! lasts, `select` once a selection is anchored in it by characters,
//! `lines` by lines. It goes when the line is too narrow for it without
//! the mouse state.
//! Between the two is `indexing…` while a `sym.index` job runs
//! ([`crate::indexing`]), `indexing...` with the ASCII glyph set; it
//! goes after the mouse state and before the mode's word.
//! After `indexing…` comes `reading…` while the document area shows the
//! text of a large file that a job still parses ([`crate::reading`]), and
//! then `formatting…` while it waits for the rows of a large file of data,
//! which a job makes too ([`crate::format`]); either goes before
//! `indexing…`.
//! `follow` (`follow paused` while paused) comes after them,
//! when `user.follow` is on ([`crate::following`]), and goes before it.
//! `formatted` comes after `follow` while the document area shows a
//! document as the rows of formatted data (`view.format`), and goes
//! before the mouse state's turn comes; in its place `source` while the
//! area shows markdown as it is written.
//! The path and the message come from outside: control characters and
//! the like are replaced before they are drawn.

use pathlamp_layout::Glyphs;
use pathlamp_term::mouse::Reporting;
use ratatui::buffer::Buffer;
use ratatui::style::Style;
use ratatui::text::Span;

use crate::selection::Mode;
use crate::style::cell_style;
use crate::view::{DocView, ViewState};

/// Two blank columns between the parts.
const SEPARATOR: &str = "  ";

/// The columns the left part must keep for the mouse indicator to be
/// drawn.
const MIN_LEFT: usize = 16;

/// The mouse state as a word: short, and the three states differ.
fn indicator(mouse: Reporting) -> &'static str {
    match mouse {
        Reporting::On => "mouse",
        Reporting::Off => "mouse off",
        Reporting::Unavailable => "no mouse",
    }
}

/// The cursor mode as a word, while it is in effect: what its keys
/// are doing.
fn mode(view: &ViewState) -> Option<&'static str> {
    view.cursor_applied.then(|| match view.area().selecting() {
        None => "cursor",
        Some(Mode::Char) => "select",
        Some(Mode::Line) => "lines",
    })
}

/// How the document is shown, as a word, when it is not as it opens: the
/// rows of formatted data, or markdown as it is written.
fn format_word(area: &DocView) -> Option<&'static str> {
    if area.written {
        return Some("source");
    }
    area.options.format.is_some().then_some("formatted")
}

/// Draws the status line of `view` on row `y` of `buffer`.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, y: u16) {
    let width = usize::from(buffer.area.width);
    let style = |class: &str| cell_style(&view.theme.resolve(class));
    let base = style("status");
    buffer.set_string(0, y, " ".repeat(width), base);

    let area = view.area();
    let position = area.cursor_source_line().map(|line| {
        let percent = area.percent();
        format!("{line}/{} {percent}%", area.source_lines)
    });
    let position_width = position.as_deref().map_or(0, text_width);
    let x = width.saturating_sub(position_width + 1);
    if let Some(position) = &position {
        put(buffer, x, y, position, style("status.position"));
    }

    let entry = view.dir_entry_path();
    let path = entry
        .as_deref()
        .or(area.path.as_deref())
        .map(clean)
        .unwrap_or_default();
    let message = view.message_shown().unwrap_or_default();
    let glyph = ellipsis(view.glyphs);
    let left = |room: usize| fit(&path, &view.pending, &message, room, glyph);
    // The cursor mode's word and the mouse indicator sit left of the
    // position. They are the first to go, the indicator before the
    // word: when the left part would keep less than `MIN_LEFT` columns,
    // or the pending keys or the message would be cut.
    let mut parts = left(x.saturating_sub(2));
    let indexing = view.indexing.running().then(|| format!("indexing{glyph}"));
    let reading = area.reading.is_some() || area.reading_again.is_some();
    let reading = reading.then(|| format!("reading{glyph}"));
    let formatting = area.format_pending.is_some();
    let formatting = formatting.then(|| format!("formatting{glyph}"));
    let words: Vec<&str> = [
        mode(view),
        indexing.as_deref(),
        reading.as_deref(),
        formatting.as_deref(),
        view.following.word(),
        format_word(area),
        view.mouse.map(indicator),
    ]
    .into_iter()
    .flatten()
    .collect();
    for kept in (1..=words.len()).rev() {
        let words = words[..kept].join(SEPARATOR);
        let word_x = x.saturating_sub(text_width(&words) + SEPARATOR.len());
        let with = left(word_x.saturating_sub(2));
        let costs_text = text_width(&with.message) < text_width(&parts.message)
            || text_width(&with.pending) < text_width(&parts.pending);
        if word_x >= MIN_LEFT + SEPARATOR.len() && !costs_text {
            put(buffer, word_x, y, &words, base);
            parts = with;
            break;
        }
    }
    let mut x = 1;
    for (text, class) in [
        (&parts.path, "status"),
        (&parts.pending, "status.pending"),
        (&parts.message, "status.message"),
    ] {
        put(buffer, x, y, text, style(class));
        x += text_width(text);
    }
}

fn put(buffer: &mut Buffer, x: usize, y: u16, text: &str, style: Style) {
    let Ok(x) = u16::try_from(x) else { return };
    let room = usize::from(buffer.area.width.saturating_sub(x));
    buffer.set_stringn(x, y, text, room, style);
}

/// What is drawn of the left part of the status line.
#[derive(Debug, PartialEq, Eq)]
struct Parts {
    path: String,
    /// With its separator, or empty.
    pending: String,
    /// With its separator, or empty.
    message: String,
}

/// Fits the path, the pending keys and the message in `room` columns.
fn fit(path: &str, pending: &str, message: &str, room: usize, ellipsis: &str) -> Parts {
    let pending = if pending.is_empty() {
        String::new()
    } else {
        truncate_right(&format!("{SEPARATOR}{pending}"), room, "")
    };
    let room = room.saturating_sub(text_width(&pending));
    let message = if message.is_empty() {
        String::new()
    } else {
        format!("{SEPARATOR}{message}")
    };
    let message_room = room
        .saturating_sub(text_width(path))
        .max(room - room / 3)
        .min(text_width(&message));
    let path_room = room - message_room;
    let message = if message_room > text_width(SEPARATOR) {
        truncate_right(&message, message_room, ellipsis)
    } else {
        String::new()
    };
    Parts {
        path: truncate_left(path, path_room, ellipsis),
        pending,
        message,
    }
}

pub(crate) fn ellipsis(glyphs: Glyphs) -> &'static str {
    match glyphs {
        Glyphs::Ascii => "...",
        Glyphs::Unicode | Glyphs::Basic => "\u{2026}",
    }
}

pub(crate) fn text_width(text: &str) -> usize {
    Span::raw(text).width()
}

fn char_width(c: char) -> usize {
    Span::raw(c.to_string()).width()
}

/// `text` cut to `room` columns, its end replaced by `ellipsis`.
pub(crate) fn truncate_right(text: &str, room: usize, ellipsis: &str) -> String {
    if text_width(text) <= room {
        return text.to_owned();
    }
    let keep = room.saturating_sub(text_width(ellipsis));
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let width = char_width(c);
        if used + width > keep {
            break;
        }
        used += width;
        out.push(c);
    }
    if room >= text_width(ellipsis) {
        out.push_str(ellipsis);
    }
    out
}

/// `text` cut to `room` columns, its beginning replaced by `ellipsis`.
pub(crate) fn truncate_left(text: &str, room: usize, ellipsis: &str) -> String {
    if text_width(text) <= room {
        return text.to_owned();
    }
    if room < text_width(ellipsis) {
        return String::new();
    }
    let keep = room - text_width(ellipsis);
    let mut tail: Vec<char> = Vec::new();
    let mut used = 0;
    for c in text.chars().rev() {
        let width = char_width(c);
        if used + width > keep {
            break;
        }
        used += width;
        tail.push(c);
    }
    // A combining mark cut from its base would start the tail.
    while tail.last().is_some_and(|&c| char_width(c) == 0) {
        tail.pop();
    }
    format!("{ellipsis}{}", tail.iter().rev().collect::<String>())
}

/// `text` with every control and bidirectional-control character
/// replaced by U+FFFD: it is drawn on the screen, and it must not be
/// able to write to the terminal.
pub(crate) fn clean(text: &str) -> String {
    pathlamp_text::sanitise_line(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_cut_from_the_left_and_never_past_its_room() {
        assert_eq!(
            truncate_left("docs/architecture.md", 12, "…"),
            "…itecture.md"
        );
        assert_eq!(
            truncate_left("docs/architecture.md", 13, "..."),
            "...tecture.md"
        );
        assert_eq!(truncate_left("a.md", 12, "…"), "a.md");
        assert_eq!(truncate_left("docs/architecture.md", 0, "…"), "");
        for room in 0..25 {
            assert!(text_width(&truncate_left("docs/日本語/architecture.md", room, "…")) <= room);
        }
    }

    #[test]
    fn the_message_is_cut_at_the_end() {
        assert_eq!(truncate_right("  file not found", 9, "…"), "  file n…");
    }

    #[test]
    fn everything_fits_when_there_is_room() {
        let parts = fit("a.md", "2", "saved", 40, "…");
        assert_eq!(
            parts,
            Parts {
                path: "a.md".into(),
                pending: "  2".into(),
                message: "  saved".into(),
            }
        );
    }

    #[test]
    fn the_path_gives_way_before_the_pending_keys_and_the_message() {
        let parts = fit("very/long/path/to/file.md", "2g", "oops", 20, "…");
        assert_eq!(text_width(&parts.pending), 4);
        assert_eq!(parts.message, "  oops");
        assert!(text_width(&parts.path) <= 10, "{parts:?}");
        assert!(parts.path.starts_with('…'));
    }

    #[test]
    fn a_long_message_leaves_the_path_a_third_of_the_room() {
        let parts = fit("dir/file.md", "", &"x".repeat(100), 33, "…");
        assert_eq!(parts.path, "dir/file.md");
        assert!(parts.message.ends_with('…'));
        assert_eq!(text_width(&parts.message), 22);
        let parts = fit("a/long/dir/file.md", "", &"x".repeat(100), 33, "…");
        assert_eq!(parts.path, "…ir/file.md");
        assert_eq!(text_width(&parts.message), 22);
    }

    #[test]
    fn a_message_that_fits_in_two_thirds_is_whole_beside_a_long_path() {
        let message = "copied: https://example.org/page?q=1#top";
        let parts = fit(&"p/".repeat(40), "", message, 70, "…");
        assert_eq!(parts.message, format!("  {message}"));
        assert_eq!(text_width(&parts.path), 70 - 42);
    }

    #[test]
    fn control_characters_are_replaced() {
        assert_eq!(
            clean("a\u{1b}[31mb\u{202e}c\u{9b}"),
            "a\u{fffd}[31mb\u{fffd}c\u{fffd}"
        );
    }
}
