//! One way to draw a pane's rows: the toc and the history pane list
//! their entries through [`draw`], so that their look, their clipping
//! and their sanitising cannot drift apart.
//!
//! A row is a marker column, two columns of indent a level, the fold
//! glyph of the glyph tier (in a list with a fold column), and the
//! row's runs, sanitised, each in its own style. The cursor's row has
//! the list's overlay over the whole row: `cursor.line`, or
//! `cursor.entry` in the directory pane with the focus.

use pathlamp_layout::Glyphs;
use pathlamp_text::sanitise;
use pathlamp_theme::Style as ThemeStyle;
use ratatui::buffer::Buffer;
use ratatui::text::Span;

use crate::style::{cell_style, overlaid};

/// What a row shows in the fold column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fold {
    /// Nothing folds here: two blank columns.
    None,
    /// The row's children are shown.
    Open,
    /// The row's children are hidden.
    Closed,
}

/// One row of a pane's list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    /// The character in the marker column, the row's first.
    pub(crate) marker: char,
    /// How deep the row is: two columns of indent a level.
    pub(crate) depth: usize,
    /// The fold glyph, in a list with a fold column ([`Look::folds`]).
    pub(crate) fold: Fold,
    /// The text, in runs of one style each. File content: sanitised
    /// when drawn.
    pub(crate) runs: Vec<(String, ThemeStyle)>,
    /// Whether the cursor is on the row.
    pub(crate) on: bool,
}

/// How a list is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) glyphs: Glyphs,
    /// Whether the list has a fold column, between the indent and the
    /// text. The history pane has none.
    pub(crate) folds: bool,
    /// The style of the marker, the indent, the fold glyph and the
    /// blank rest of a row.
    pub(crate) plain: ThemeStyle,
    /// The cursor row's overlay (`cursor.line` or `cursor.entry`).
    pub(crate) overlay: ThemeStyle,
    /// Whether a text cut at the pane's edge ends in an ellipsis (`…`,
    /// `...` in the Ascii tier), so that the cut can be seen.
    pub(crate) ellipsis: bool,
}

/// Draws `list` into the body of a pane `width` columns wide (the last
/// is the divider, never written) starting at column `x`, on the rows
/// `1..rows` (row 0 is the pane's title): `list[0]` on row 1, and as
/// many as fit. Each row drawn is blanked over the pane's room first,
/// and nothing of it is written past the room. Rows of the buffer
/// below the list are left as they are.
pub(crate) fn draw(buffer: &mut Buffer, x: u16, width: u16, rows: u16, list: &[Row], look: &Look) {
    let room = width.saturating_sub(1);
    if room == 0 || rows < 2 {
        return;
    }
    let end = x.saturating_add(room);
    let styled = |style: ThemeStyle, on: bool| {
        cell_style(&if on {
            overlaid(style, &look.overlay)
        } else {
            style
        })
    };
    for (y, row) in (1..rows).zip(list) {
        let plain = styled(look.plain, row.on);
        buffer.set_string(x, y, " ".repeat(usize::from(room)), plain);
        let indent = " ".repeat(2 * row.depth);
        let fold = match (look.folds, row.fold) {
            (false, _) => "",
            (true, Fold::None) => "  ",
            (true, Fold::Open) => open_glyph(look.glyphs),
            (true, Fold::Closed) => closed_glyph(look.glyphs),
        };
        let mut at = x;
        for lead in [row.marker.to_string(), indent, fold.to_owned()] {
            at = put(buffer, at, y, end, &lead, plain);
        }
        let text_from = at;
        let mut cut = None;
        for (text, style) in &row.runs {
            let text = sanitise(text);
            let style = styled(*style, row.on);
            if usize::from(end.saturating_sub(at)) < Span::raw(&text[..]).width() {
                cut = Some(style);
            }
            at = put(buffer, at, y, end, &text, style);
        }
        if let Some(style) = cut.filter(|_| look.ellipsis) {
            mark_cut(buffer, y, text_from, end, look.glyphs, style);
        }
    }
}

/// Writes `text` from column `at` on row `y`, clipped before column
/// `end`; returns the column after it.
fn put(
    buffer: &mut Buffer,
    at: u16,
    y: u16,
    end: u16,
    text: &str,
    style: ratatui::style::Style,
) -> u16 {
    let room = usize::from(end.saturating_sub(at));
    if room == 0 {
        return at;
    }
    buffer.set_stringn(at, y, text, room, style).0
}

/// Ends the text of row `y`, which runs from column `from` and was cut
/// before column `end`, in an ellipsis; a wide character it cuts in two
/// is blanked.
fn mark_cut(
    buffer: &mut Buffer,
    y: u16,
    from: u16,
    end: u16,
    glyphs: Glyphs,
    style: ratatui::style::Style,
) {
    let mark = match glyphs {
        Glyphs::Unicode | Glyphs::Basic => "…",
        Glyphs::Ascii => "...",
    };
    let start = end
        .saturating_sub(u16::try_from(mark.chars().count()).unwrap_or(1))
        .max(from);
    if start > from && Span::raw(buffer[(start - 1, y)].symbol()).width() > 1 {
        buffer[(start - 1, y)].set_symbol(" ");
    }
    buffer.set_stringn(start, y, mark, usize::from(end - start), style);
}

fn open_glyph(glyphs: Glyphs) -> &'static str {
    match glyphs {
        Glyphs::Unicode => "▼ ",
        Glyphs::Basic | Glyphs::Ascii => "- ",
    }
}

fn closed_glyph(glyphs: Glyphs) -> &'static str {
    match glyphs {
        Glyphs::Unicode => "▶ ",
        Glyphs::Basic | Glyphs::Ascii => "+ ",
    }
}

#[cfg(test)]
mod tests {
    use pathlamp_theme::{Color as ThemeColor, Underline};
    use proptest::prelude::*;
    use ratatui::layout::Rect;

    use super::*;
    use crate::style::{overlaid, theme_style};

    /// The buffer's size: the pane is drawn at column [`X`], so that
    /// columns on both sides of it can be checked untouched.
    const WIDTH: u16 = 40;
    const HEIGHT: u16 = 6;
    const X: u16 = 3;
    /// What every cell holds before a draw.
    const BEFORE: &str = "·";
    /// What the divider column holds before a draw.
    const DIVIDER: &str = "│";

    fn plain() -> ThemeStyle {
        ThemeStyle {
            fg: Some(ThemeColor::White),
            ..ThemeStyle::default()
        }
    }

    fn overlay() -> ThemeStyle {
        ThemeStyle {
            underline: Underline::Single,
            bold: true,
            ..ThemeStyle::default()
        }
    }

    fn look(glyphs: Glyphs, folds: bool) -> Look {
        Look {
            glyphs,
            folds,
            plain: plain(),
            overlay: overlay(),
            ellipsis: false,
        }
    }

    fn row(marker: char, depth: usize, fold: Fold, text: &str) -> Row {
        Row {
            marker,
            depth,
            fold,
            runs: vec![(text.to_owned(), plain())],
            on: false,
        }
    }

    /// A buffer of [`BEFORE`] cells, with [`DIVIDER`] in the last column
    /// of a pane `width` columns wide at [`X`].
    fn buffer(width: u16) -> Buffer {
        let mut buffer = Buffer::empty(Rect::new(0, 0, WIDTH, HEIGHT));
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                buffer[(x, y)].set_symbol(BEFORE);
            }
            if width > 0 {
                buffer[(X + width - 1, y)].set_symbol(DIVIDER);
            }
        }
        buffer
    }

    fn drawn(width: u16, rows: u16, list: &[Row], look: &Look) -> Buffer {
        let mut buffer = buffer(width);
        draw(&mut buffer, X, width, rows, list, look);
        buffer
    }

    /// The symbols of row `y` from column `from` to `to` (excluded).
    fn text(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
        (from..to).map(|x| buffer[(x, y)].symbol()).collect()
    }

    /// The symbols of row `y` in the pane's room: its `width - 1`
    /// columns from [`X`].
    fn room(buffer: &Buffer, y: u16, width: u16) -> String {
        text(buffer, y, X, X + width - 1)
    }

    /// `text` padded with blanks to `columns` columns, every character
    /// one column wide.
    fn pad(text: &str, columns: usize) -> String {
        format!("{text:<columns$}")
    }

    /// Fails unless every cell outside the room of rows `drawn` is as
    /// it was before the draw: the title row, the divider, the columns
    /// on both sides of the pane, and the rows below the list.
    fn assert_untouched_outside(buffer: &Buffer, width: u16, drawn: &[u16]) {
        let fresh = self::buffer(width);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let in_room = drawn.contains(&y) && (X..X + width - 1).contains(&x);
                if !in_room {
                    assert_eq!(
                        buffer[(x, y)].symbol(),
                        fresh[(x, y)].symbol(),
                        "cell ({x}, {y}) is outside the room drawn and was written"
                    );
                }
            }
        }
    }

    #[test]
    fn a_row_is_the_marker_two_columns_a_level_the_fold_column_and_the_text() {
        let list = [
            row('>', 0, Fold::None, "top"),
            row(' ', 1, Fold::None, "one"),
            row(' ', 3, Fold::None, "three"),
        ];
        let buffer = drawn(20, HEIGHT, &list, &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 20), pad(">  top", 19));
        assert_eq!(room(&buffer, 2, 20), pad("     one", 19));
        assert_eq!(room(&buffer, 3, 20), pad("         three", 19));
        assert_untouched_outside(&buffer, 20, &[1, 2, 3]);
    }

    #[test]
    fn each_tier_draws_its_fold_glyphs() {
        let list = [
            row(' ', 0, Fold::Open, "open"),
            row(' ', 1, Fold::Closed, "closed"),
            row(' ', 0, Fold::None, "leaf"),
        ];
        for (glyphs, open, closed) in [
            (Glyphs::Unicode, "▼ ", "▶ "),
            (Glyphs::Basic, "- ", "+ "),
            (Glyphs::Ascii, "- ", "+ "),
        ] {
            let buffer = drawn(20, HEIGHT, &list, &look(glyphs, true));
            assert_eq!(
                room(&buffer, 1, 20),
                pad(&format!(" {open}open"), 19),
                "{glyphs:?}"
            );
            assert_eq!(
                room(&buffer, 2, 20),
                pad(&format!("   {closed}closed"), 19),
                "{glyphs:?}"
            );
            assert_eq!(room(&buffer, 3, 20), pad("   leaf", 19), "{glyphs:?}");
        }
    }

    #[test]
    fn a_list_without_a_fold_column_has_the_text_right_after_the_marker() {
        let list = [
            row('*', 0, Fold::None, "f1.txt:10"),
            row(' ', 0, Fold::None, "f2.txt:20"),
        ];
        let buffer = drawn(20, HEIGHT, &list, &look(Glyphs::Unicode, false));
        assert_eq!(room(&buffer, 1, 20), pad("*f1.txt:10", 19));
        assert_eq!(room(&buffer, 2, 20), pad(" f2.txt:20", 19));
    }

    #[test]
    fn a_row_deeper_than_the_room_is_clipped_before_the_divider() {
        // Room for 7 columns; the indent alone is 10.
        let list = [row('>', 5, Fold::Closed, "deep")];
        let buffer = drawn(8, HEIGHT, &list, &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 8), ">      ");
        assert_untouched_outside(&buffer, 8, &[1]);
    }

    #[test]
    fn a_row_longer_than_the_room_is_clipped_before_the_divider() {
        let list = [
            row(' ', 0, Fold::Open, "abcdefghij"),
            // A wide character that would straddle the divider is not
            // drawn in half.
            row(' ', 0, Fold::None, "abc界界"),
        ];
        let buffer = drawn(8, HEIGHT, &list, &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 8), " ▼ abcd");
        assert_eq!(room(&buffer, 2, 8), "   abc ");
        assert_untouched_outside(&buffer, 8, &[1, 2]);
    }

    #[test]
    fn a_text_cut_at_the_edge_ends_in_an_ellipsis_when_the_look_has_one() {
        let list = [
            row(' ', 0, Fold::Open, "abcdefghij"),
            row(' ', 0, Fold::None, "abcd"),
            row(' ', 0, Fold::None, "abcde"),
        ];
        for (glyphs, cut) in [
            (Glyphs::Unicode, " ▼ abc…"),
            (Glyphs::Basic, " - abc…"),
            (Glyphs::Ascii, " - a..."),
        ] {
            let look = Look {
                ellipsis: true,
                ..look(glyphs, true)
            };
            let buffer = drawn(8, HEIGHT, &list, &look);
            assert_eq!(room(&buffer, 1, 8), cut, "{glyphs:?}");
            assert_eq!(room(&buffer, 2, 8), "   abcd", "{glyphs:?}: fits");
            assert_untouched_outside(&buffer, 8, &[1, 2, 3]);
        }
        let buffer = drawn(8, HEIGHT, &list, &look(Glyphs::Unicode, true));
        assert_eq!(
            room(&buffer, 1, 8),
            " ▼ abcd",
            "no ellipsis without the look"
        );
    }

    #[test]
    fn a_wide_character_cut_at_the_edge_is_replaced_by_the_ellipsis_whole() {
        let list = [row(' ', 0, Fold::None, "abc界界")];
        let look = Look {
            ellipsis: true,
            ..look(Glyphs::Unicode, true)
        };
        let buffer = drawn(8, HEIGHT, &list, &look);
        assert_eq!(room(&buffer, 1, 8), "   abc…");
    }

    #[test]
    fn only_the_rows_the_body_has_room_for_are_drawn() {
        let list: Vec<Row> = (0..5)
            .map(|n| row(' ', 0, Fold::None, &format!("r{n}")))
            .collect();
        let buffer = drawn(10, 3, &list, &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 10), pad("   r0", 9));
        assert_eq!(room(&buffer, 2, 10), pad("   r1", 9));
        assert_untouched_outside(&buffer, 10, &[1, 2]);
    }

    #[test]
    fn a_pane_without_room_or_body_draws_nothing() {
        let list = [row('>', 0, Fold::Open, "text")];
        for (width, rows) in [(1, HEIGHT), (0, HEIGHT), (10, 1), (10, 0)] {
            let buffer = drawn(width, rows, &list, &look(Glyphs::Unicode, true));
            assert_eq!(buffer, self::buffer(width), "width {width}, rows {rows}");
        }
    }

    #[test]
    fn the_runs_keep_their_styles_and_the_rest_of_the_row_is_plain() {
        let red = ThemeStyle {
            fg: Some(ThemeColor::Red),
            italic: true,
            ..ThemeStyle::default()
        };
        let blue = ThemeStyle {
            fg: Some(ThemeColor::Blue),
            strikethrough: true,
            ..ThemeStyle::default()
        };
        let list = [Row {
            marker: ' ',
            depth: 1,
            fold: Fold::Open,
            runs: vec![("ab".to_owned(), red), ("cd".to_owned(), blue)],
            on: false,
        }];
        let buffer = drawn(12, HEIGHT, &list, &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 12), "   ▼ abcd  ");
        let styles: Vec<ThemeStyle> = (X..X + 11).map(|x| theme_style(&buffer[(x, 1)])).collect();
        let expected: Vec<ThemeStyle> = [plain(); 5]
            .into_iter()
            .chain([red, red, blue, blue])
            .chain([plain(); 2])
            .collect();
        assert_eq!(styles, expected);
    }

    #[test]
    fn the_cursor_row_has_the_overlay_over_the_whole_row() {
        let red = ThemeStyle {
            fg: Some(ThemeColor::Red),
            italic: true,
            ..ThemeStyle::default()
        };
        let on = Row {
            marker: '>',
            depth: 1,
            fold: Fold::Closed,
            runs: vec![("ab".to_owned(), red), ("cd".to_owned(), plain())],
            on: true,
        };
        let off = Row {
            marker: ' ',
            on: false,
            ..on.clone()
        };
        let buffer = drawn(12, HEIGHT, &[off, on], &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 12), "   ▶ abcd  ");
        assert_eq!(room(&buffer, 2, 12), ">  ▶ abcd  ");
        let styles = |y: u16| -> Vec<ThemeStyle> {
            (X..X + 11).map(|x| theme_style(&buffer[(x, y)])).collect()
        };
        let row_styles = |plain: ThemeStyle, red: ThemeStyle| -> Vec<ThemeStyle> {
            [plain; 5]
                .into_iter()
                .chain([red, red, plain, plain])
                .chain([plain; 2])
                .collect()
        };
        assert_eq!(
            styles(1),
            row_styles(plain(), red),
            "the row off the cursor"
        );
        assert_eq!(
            styles(2),
            row_styles(overlaid(plain(), &overlay()), overlaid(red, &overlay())),
            "the cursor's row: the overlay over every column of the room, \
             the runs keeping their own colours"
        );
    }

    #[test]
    fn the_text_is_sanitised_and_keeps_its_run_style() {
        let red = ThemeStyle {
            fg: Some(ThemeColor::Red),
            ..ThemeStyle::default()
        };
        let list = [Row {
            marker: ' ',
            depth: 0,
            fold: Fold::None,
            runs: vec![("a\u{1b}[31mb\u{202e}c\u{e0041}d\u{7}".to_owned(), red)],
            on: false,
        }];
        let buffer = drawn(30, HEIGHT, &list, &look(Glyphs::Unicode, true));
        // As `pathlamp_text::sanitise` shows them: ESC and BEL in caret
        // form, the bidi override and the tag character as U+FFFD.
        let shown = "a^[[31mb\u{fffd}c\u{fffd}d^G";
        assert_eq!(room(&buffer, 1, 30), pad(&format!("   {shown}"), 29));
        let length = u16::try_from(shown.chars().count()).unwrap();
        let styles: Vec<ThemeStyle> = (X + 3..X + 3 + length)
            .map(|x| theme_style(&buffer[(x, 1)]))
            .collect();
        assert_eq!(
            styles,
            vec![red; usize::from(length)],
            "the replacements keep the run's style"
        );
    }

    #[test]
    fn a_sanitised_replacement_counts_its_columns_when_clipped() {
        // Room for 7 columns: the marker, the fold column, then 4 of
        // `^[^[^[`.
        let list = [row(' ', 0, Fold::None, "\u{1b}\u{1b}\u{1b}")];
        let buffer = drawn(8, HEIGHT, &list, &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 8), "   ^[^[");
        assert_untouched_outside(&buffer, 8, &[1]);
    }

    #[test]
    fn a_body_of_one_row_draws_that_row() {
        // Two rows: the title and the first entry.
        let list = [
            row('>', 0, Fold::Open, "first"),
            row(' ', 0, Fold::None, "second"),
        ];
        let buffer = drawn(12, 2, &list, &look(Glyphs::Unicode, true));
        assert_eq!(room(&buffer, 1, 12), pad(">▼ first", 11));
        assert_untouched_outside(&buffer, 12, &[1]);
    }

    #[test]
    fn a_wide_character_before_the_ellipsis_is_blanked_at_any_column() {
        let look = Look {
            ellipsis: true,
            ..look(Glyphs::Unicode, true)
        };
        // Room 9: the text runs from column 3, `ab` and two wide
        // characters fill it, a third is cut; the ellipsis goes in the
        // last column, over the second half of the second wide one.
        let list = [row(' ', 0, Fold::None, "ab界界界")];
        let buffer = drawn(10, HEIGHT, &list, &look);
        assert_eq!(room(&buffer, 1, 10), "   ab界  …");
    }

    #[test]
    fn an_ellipsis_wider_than_the_room_left_for_the_text_is_clipped_to_it() {
        let look = Look {
            ellipsis: true,
            ..look(Glyphs::Ascii, true)
        };
        // Room 4: the marker and the fold column take 3, one is left
        // for the text, and `...` is clipped to it, not into the divider.
        let list = [row(' ', 0, Fold::None, "abcdefgh")];
        let buffer = drawn(5, HEIGHT, &list, &look);
        assert_eq!(room(&buffer, 1, 5), "   .");
        assert_untouched_outside(&buffer, 5, &[1]);
    }

    /// Whether a terminal would act on `c`: what `sanitise` replaces.
    fn hostile(c: char) -> bool {
        c.is_control()
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{e0000}'..='\u{e007f}')
    }

    proptest! {
        #[test]
        fn any_row_stays_in_its_room_and_puts_no_hostile_character_in_a_cell(
            text in "(\\PC|[\\x00-\\x1f\\x7f-\\x9f\u{202a}-\u{202e}\u{2066}-\u{2069}\u{e0000}-\u{e007f}]){0,40}",
            depth in 0_usize..20,
            width in 2_u16..30,
            folds in any::<bool>(),
            on in any::<bool>(),
        ) {
            let list = [Row {
                marker: '>',
                depth,
                fold: Fold::Closed,
                runs: vec![(text, plain())],
                on,
            }];
            let buffer = drawn(width, HEIGHT, &list, &look(Glyphs::Unicode, folds));
            assert_untouched_outside(&buffer, width, &[1]);
            for x in X..X + width - 1 {
                let symbol = buffer[(x, 1)].symbol();
                prop_assert!(
                    !symbol.chars().any(hostile),
                    "cell ({}, 1) holds {:?}", x, symbol
                );
            }
        }
    }
}
