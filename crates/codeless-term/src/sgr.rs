//! Styled text as a line of SGR escape sequences, for output that is
//! not a screen: `codeless render` with colour.
//!
//! [`line`] writes each run in its theme style degraded to `Caps` by
//! [`degrade`](crate::degrade), the one place styles meet the terminal:
//! a run whose degraded style is plain is written as bare text; any
//! other run is one SGR sequence that sets its style, the text, and a
//! reset (`ESC [ 0 m`). Nothing else is written: no cursor movement, no
//! newline. Colours are written as the depth they degraded to: a named
//! colour as `30`–`37` or `90`–`97`, an indexed one as `38;5;N`, an RGB
//! one as `38;2;R;G;B`. Attributes: bold `1`, italic `3`, underline `4`,
//! curly underline `4:3`, reverse `7`, strikethrough `9`.
//!
//! The text is meant to arrive sanitised; every control character in it
//! is still written as U+FFFD, so the escape sequences in the output are
//! only ever the ones the styles make. Without strikethrough a struck
//! run is wrapped in `~...~`, as on the screen.

use codeless_theme::Style;

use crate::Caps;

/// `runs`, each in its style degraded to `caps`, as one line of text
/// with SGR sequences; see the module documentation.
pub fn line(_runs: &[(&str, Style)], _caps: &Caps) -> String {
    String::new()
}
