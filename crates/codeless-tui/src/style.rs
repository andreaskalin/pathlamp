//! Between the theme's abstract styles and ratatui's cell styles.
//!
//! The view writes a run's theme style into its cells ([`cell_style`]);
//! a client reads it back ([`theme_style`]) and hands it to
//! `codeless_term::frame`, which degrades it to `Caps`. The two are
//! inverse for every style a theme can express, except that ratatui has
//! one underline modifier, so a curly underline comes back single.
//!
//! A run of coloured input also has the style its span was given
//! ([`with_span_style`], P58), merged over its class's.

use codeless_layout::SpanStyle;
use codeless_theme::{Color as ThemeColor, Style as ThemeStyle, Underline};
use ratatui::buffer::Cell;
use ratatui::style::{Color, Modifier, Style};

/// A theme style as a cell style. The theme has no background, so
/// neither has the cell style.
pub fn cell_style(style: &ThemeStyle) -> Style {
    let mut modifier = Modifier::empty();
    modifier.set(Modifier::BOLD, style.bold);
    modifier.set(Modifier::ITALIC, style.italic);
    modifier.set(Modifier::UNDERLINED, style.underline != Underline::None);
    modifier.set(Modifier::CROSSED_OUT, style.strikethrough);
    modifier.set(Modifier::REVERSED, style.reverse);
    Style::default()
        .fg(style.fg.map_or(Color::Reset, cell_color))
        .add_modifier(modifier)
}

/// A cell's style as the abstract style `codeless-term` degrades and
/// draws. The cell's background is not carried.
pub fn theme_style(cell: &Cell) -> ThemeStyle {
    let modifier = cell.modifier;
    ThemeStyle {
        fg: theme_color(cell.fg),
        bold: modifier.contains(Modifier::BOLD),
        italic: modifier.contains(Modifier::ITALIC),
        underline: if modifier.contains(Modifier::UNDERLINED) {
            Underline::Single
        } else {
            Underline::None
        },
        strikethrough: modifier.contains(Modifier::CROSSED_OUT),
        reverse: modifier.contains(Modifier::REVERSED),
    }
}

/// `style` with the modifiers of `overlay` merged on top: an overlay
/// adds attributes and never takes one away, and its colour, if it has
/// one, replaces the style's. An overlay without a colour (the
/// `cursor.line` class) leaves every run's own colour as it is.
pub fn overlaid(style: ThemeStyle, overlay: &ThemeStyle) -> ThemeStyle {
    ThemeStyle {
        fg: overlay.fg.or(style.fg),
        bold: style.bold || overlay.bold,
        italic: style.italic || overlay.italic,
        underline: if overlay.underline == Underline::None {
            style.underline
        } else {
            overlay.underline
        },
        strikethrough: style.strikethrough || overlay.strikethrough,
        reverse: style.reverse || overlay.reverse,
    }
}

/// `style`, a run's class style, with the style coloured input gave the
/// run's span merged on top (P58), as [`overlaid`] merges: its
/// attributes are added, its colour replaces the class's. `codeless-term`
/// degrades the result as any other style. The theme style has no
/// background and no dim, so the span's `bg` and `dim` are not drawn; a
/// colour that is not in the theme's text form is none.
pub fn with_span_style(style: ThemeStyle, span: &SpanStyle) -> ThemeStyle {
    let colour = |colour: &Option<String>| colour.as_deref().and_then(|c| c.parse().ok());
    let span = ThemeStyle {
        fg: colour(&span.fg),
        bold: span.bold,
        italic: span.italic,
        underline: if span.underline {
            Underline::Single
        } else {
            Underline::None
        },
        strikethrough: span.strike,
        reverse: span.reverse,
    };
    overlaid(style, &span)
}

/// ratatui's colour names are the ANSI ones, with the bright colours
/// called `Light*` (bright black `DarkGray`, white `Gray`, bright white
/// `White`).
const NAMED: [(ThemeColor, Color); 16] = [
    (ThemeColor::Black, Color::Black),
    (ThemeColor::Red, Color::Red),
    (ThemeColor::Green, Color::Green),
    (ThemeColor::Yellow, Color::Yellow),
    (ThemeColor::Blue, Color::Blue),
    (ThemeColor::Magenta, Color::Magenta),
    (ThemeColor::Cyan, Color::Cyan),
    (ThemeColor::White, Color::Gray),
    (ThemeColor::BrightBlack, Color::DarkGray),
    (ThemeColor::BrightRed, Color::LightRed),
    (ThemeColor::BrightGreen, Color::LightGreen),
    (ThemeColor::BrightYellow, Color::LightYellow),
    (ThemeColor::BrightBlue, Color::LightBlue),
    (ThemeColor::BrightMagenta, Color::LightMagenta),
    (ThemeColor::BrightCyan, Color::LightCyan),
    (ThemeColor::BrightWhite, Color::White),
];

fn cell_color(color: ThemeColor) -> Color {
    match color {
        ThemeColor::Indexed(n) => Color::Indexed(n),
        ThemeColor::Rgb(r, g, b) => Color::Rgb(r, g, b),
        named => NAMED
            .iter()
            .find(|(theme, _)| *theme == named)
            .map_or(Color::Reset, |(_, cell)| *cell),
    }
}

fn theme_color(color: Color) -> Option<ThemeColor> {
    match color {
        Color::Reset => None,
        Color::Indexed(n) => Some(ThemeColor::Indexed(n)),
        Color::Rgb(r, g, b) => Some(ThemeColor::Rgb(r, g, b)),
        named => NAMED
            .iter()
            .find(|(_, cell)| *cell == named)
            .map(|(theme, _)| *theme),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_overlay_adds_attributes_and_keeps_the_colour_of_the_style() {
        let style = ThemeStyle {
            fg: Some(ThemeColor::Red),
            italic: true,
            underline: Underline::Single,
            ..ThemeStyle::default()
        };
        let overlay = ThemeStyle {
            bold: true,
            ..ThemeStyle::default()
        };
        let merged = overlaid(style, &overlay);
        assert_eq!(
            merged,
            ThemeStyle {
                bold: true,
                ..style
            }
        );
        assert_eq!(overlaid(ThemeStyle::default(), &overlay), overlay);
        let coloured = ThemeStyle {
            fg: Some(ThemeColor::Blue),
            ..ThemeStyle::default()
        };
        assert_eq!(overlaid(style, &coloured).fg, Some(ThemeColor::Blue));
    }

    #[test]
    fn every_theme_colour_and_modifier_survives_a_round_trip_through_a_cell() {
        let colors = NAMED.iter().map(|(theme, _)| Some(*theme)).chain([
            None,
            Some(ThemeColor::Indexed(208)),
            Some(ThemeColor::Rgb(250, 130, 10)),
        ]);
        for fg in colors {
            for bits in 0..32u8 {
                let style = ThemeStyle {
                    fg,
                    bold: bits & 1 != 0,
                    italic: bits & 2 != 0,
                    underline: if bits & 4 != 0 {
                        Underline::Single
                    } else {
                        Underline::None
                    },
                    strikethrough: bits & 8 != 0,
                    reverse: bits & 16 != 0,
                };
                let mut cell = Cell::default();
                cell.set_style(cell_style(&style));
                assert_eq!(theme_style(&cell), style);
            }
        }
    }
}
