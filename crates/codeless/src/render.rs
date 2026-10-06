//! Plain rendering: `codeless render FILE`, and `codeless FILE` when
//! there is no terminal to draw on.

use std::io::{self, IsTerminal};

use codeless_command::Error;
use codeless_core::Session;
use codeless_layout::{Glyphs, LayoutOptions, render_plain};
use codeless_model::Document;
use codeless_term::GlyphSet;
use serde::Deserialize;
use serde_json::json;

/// The width used when neither `--width`, `COLUMNS` nor a terminal says.
const DEFAULT_WIDTH: usize = 80;

/// The layout's glyphs for a detected or requested glyph set.
pub fn layout_glyphs(set: GlyphSet) -> Glyphs {
    match set {
        GlyphSet::Unicode => Glyphs::Unicode,
        GlyphSet::Basic => Glyphs::Basic,
        GlyphSet::Ascii => Glyphs::Ascii,
    }
}

/// The plain-text lines of the file or directory at `path`, laid out
/// at `width` columns: a file is parsed by `doc.parse` (so kind
/// detection is the core's), a directory listed by `dir.open`; then
/// laid out, with the session's `view.join_lines`, and flattened. The
/// lines carry no colour or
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
    let result = if std::path::Path::new(path).is_dir() {
        session.dispatch("dir.open", json!({ "path": path }))?
    } else {
        session.dispatch("doc.parse", json!({ "path": path }))?
    };
    let Parsed { document } =
        serde_json::from_value(result).expect("doc.parse and dir.open return a document");
    let join_lines = session
        .dispatch("config.get", json!({ "name": "view.join_lines" }))?
        .as_bool()
        .expect("view.join_lines is a boolean option");
    let options = LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    };
    Ok(render_plain(&document, width, &options, glyphs))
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
