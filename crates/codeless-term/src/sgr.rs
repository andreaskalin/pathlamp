//! Styled text as a line of SGR escape sequences, for output that is
//! not a screen: `codeless render` with colour. The screen
//! ([`crate::frame`]) sets its styles with the same parameters.
//!
//! [`line`] writes each run in its theme style degraded to `Caps` by
//! [`degrade`], the one place styles meet the terminal: a run whose
//! degraded style is plain is written as bare text; any other run is
//! one SGR sequence that sets its style, the text, and a reset
//! (`ESC [ 0 m`). Nothing else is written: no cursor movement, no
//! newline. Colours are written as the depth they degraded to: a named
//! colour as `30`–`37` or `90`–`97`, an indexed one as `38;5;N`, an RGB
//! one as `38;2;R;G;B`. Attributes: bold `1`, italic `3`, underline `4`,
//! curly underline `4:3`, reverse `7`, strikethrough `9`, in that
//! order, then the colour.
//!
//! The text is meant to arrive sanitised; every control character in it
//! is still written as U+FFFD, so the escape sequences in the output are
//! only ever the ones the styles make. Without strikethrough a struck
//! run is wrapped in `~...~`, as on the screen.
//!
//! [`line_linked`] also makes a run a hyperlink (OSC 8), through
//! [`crate::hyperlink`], the one place a URI is checked and encoded.

use codeless_theme::{Color, Style, Underline};

use crate::{Caps, Decoration, degrade, hyperlink};

/// `runs`, each in its style degraded to `caps`, as one line of text
/// with SGR sequences; see the module documentation.
pub fn line(runs: &[(&str, Style)], caps: &Caps) -> String {
    let mut out = String::new();
    for (text, style) in runs {
        push_run(&mut out, text, style, None, caps);
    }
    out
}

/// As [`line`], each run optionally a hyperlink to a URI: a run with a
/// URI that may be a hyperlink, on a terminal that has them
/// ([`crate::hyperlink`]), has its text between an OSC 8 opener and its
/// closer, inside the run's SGR sequences. Every hyperlink is closed
/// where its run ends, so none reaches the end of the line. Any other
/// run is written as [`line`] writes it.
pub fn line_linked(runs: &[(&str, Style, Option<&str>)], caps: &Caps) -> String {
    let mut out = String::new();
    for (text, style, uri) in runs {
        push_run(&mut out, text, style, *uri, caps);
    }
    out
}

fn push_run(out: &mut String, text: &str, style: &Style, uri: Option<&str>, caps: &Caps) {
    let degraded = degrade(style, caps);
    let parameters = parameters(&degraded.style);
    if !parameters.is_empty() {
        out.push_str(&format!("\x1b[{}m", parameters.join(";")));
    }
    let text = printable_run(text, degraded.decoration);
    out.push_str(&hyperlink::enclose(&text, uri, caps));
    if !parameters.is_empty() {
        out.push_str("\x1b[0m");
    }
}

/// `text` as it is written to the terminal: every control character
/// is replaced by U+FFFD, the last sanitising step, and the tilde
/// decoration is added. Both renderers print runs through it.
pub(crate) fn printable_run(text: &str, decoration: Decoration) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    match decoration {
        Decoration::None => text,
        Decoration::Tilde => format!("~{text}~"),
    }
}

/// The SGR parameters that set `style`; empty for the plain style.
/// The screen ([`crate::frame`]) sets its styles with them too.
pub(crate) fn parameters(style: &Style) -> Vec<String> {
    let mut parameters: Vec<String> = [
        (style.bold, "1"),
        (style.italic, "3"),
        (style.underline == Underline::Single, "4"),
        (style.underline == Underline::Curly, "4:3"),
        (style.reverse, "7"),
        (style.strikethrough, "9"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, code)| code.to_owned())
    .collect();
    if let Some(color) = style.fg {
        parameters.push(foreground(color));
    }
    parameters
}

/// The SGR parameter for a foreground colour.
fn foreground(color: Color) -> String {
    let named = |n: u8| if n < 8 { 30 + n } else { 90 + n - 8 }.to_string();
    match color {
        Color::Black => named(0),
        Color::Red => named(1),
        Color::Green => named(2),
        Color::Yellow => named(3),
        Color::Blue => named(4),
        Color::Magenta => named(5),
        Color::Cyan => named(6),
        Color::White => named(7),
        Color::BrightBlack => named(8),
        Color::BrightRed => named(9),
        Color::BrightGreen => named(10),
        Color::BrightYellow => named(11),
        Color::BrightBlue => named(12),
        Color::BrightMagenta => named(13),
        Color::BrightCyan => named(14),
        Color::BrightWhite => named(15),
        Color::Indexed(n) => format!("38;5;{n}"),
        Color::Rgb(r, g, b) => format!("38;2;{r};{g};{b}"),
    }
}
