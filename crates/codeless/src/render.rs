//! Plain rendering: `codeless render FILE`, and `codeless FILE` when
//! there is no terminal to draw on.

use std::io::{self, IsTerminal};

use clap::ValueEnum;
use codeless_command::Error;
use codeless_core::Session;
use codeless_layout::{Glyphs, LayoutOptions, render_plain};
use codeless_model::Document;
use serde::Deserialize;
use serde_json::json;

/// The width used when neither `--width`, `COLUMNS` nor a terminal says.
const DEFAULT_WIDTH: usize = 80;

/// The `--glyphs` values.
#[derive(Clone, Copy, ValueEnum)]
pub enum GlyphSet {
    /// Box-drawing and typographic marks.
    Unicode,
    /// Plainer marks that most fonts have.
    Basic,
    /// ASCII only.
    Ascii,
}

impl From<GlyphSet> for Glyphs {
    fn from(set: GlyphSet) -> Self {
        match set {
            GlyphSet::Unicode => Glyphs::Unicode,
            GlyphSet::Basic => Glyphs::Basic,
            GlyphSet::Ascii => Glyphs::Ascii,
        }
    }
}

/// The plain-text lines of the file at `path`, laid out at `width`
/// columns: the file is parsed by `doc.parse` (so kind detection is the
/// core's), then laid out and flattened. The lines carry no colour or
/// escape sequences, have no trailing whitespace and no newline. The
/// errors are `doc.parse`'s: `1001 doc.not_found`, `1003 doc.unreadable`.
///
/// This is the one call behind `codeless render`; the virtual client
/// makes the same one.
pub fn render_file(
    session: &mut Session,
    path: &str,
    width: usize,
    glyphs: Glyphs,
) -> Result<Vec<String>, Error> {
    #[derive(Deserialize)]
    struct Parsed {
        document: Document,
    }
    let result = session.dispatch("doc.parse", json!({ "path": path }))?;
    let Parsed { document } = serde_json::from_value(result).expect("doc.parse returns a document");
    Ok(render_plain(
        &document,
        width,
        &LayoutOptions::default(),
        glyphs,
    ))
}

/// The width to render at: `flag`, else `COLUMNS` when it is a positive
/// integer, else the width of the terminal on standard output when that
/// is one, else 80.
///
/// The terminal is asked only through standard output, so with output
/// piped and no `COLUMNS` the answer is 80 even from a terminal.
pub fn resolve_width(flag: Option<usize>) -> usize {
    flag.or_else(columns_variable)
        .or_else(terminal_width)
        .unwrap_or(DEFAULT_WIDTH)
}

fn columns_variable() -> Option<usize> {
    let columns = std::env::var("COLUMNS")
        .ok()?
        .trim()
        .parse::<usize>()
        .ok()?;
    (columns > 0).then_some(columns)
}

fn terminal_width() -> Option<usize> {
    if !io::stdout().is_terminal() {
        return None;
    }
    let size = codeless_platform::tty::size().ok()?;
    (size.cols > 0).then_some(usize::from(size.cols))
}

/// Whether standard output can take the full-screen viewer: a terminal
/// that is not `TERM=dumb`.
pub fn stdout_is_interactive() -> bool {
    io::stdout().is_terminal() && std::env::var("TERM").map_or(true, |term| term != "dumb")
}
