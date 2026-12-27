//! Rendering: `pathlamp render FILE`, and `pathlamp FILE` when there
//! is no terminal to draw on; plain, or in colour with `--color`.
//!
//! **Colour and highlighting.** The coloured rendering opens the file in
//! the session (`doc.open`), starts its lazy highlighting unless it is a
//! delimited file (`Session::highlight`) and, being a transient core with nothing else
//! to do, waits for the job to finish before it lays anything out. The
//! token spans arrive as `doc.progressed` events, collected from a
//! subscription made before the job starts; layout puts their classes
//! on the runs of code and formulas, the theme the viewer would use (dark or light by
//! `caps.background`) turns classes into styles, and `pathlamp-term`
//! writes them as SGR.
//!
//! **Diagrams.** The drawings of a markdown document's diagrams are
//! waited for, plain and in colour. There is no scrolling on paper: one
//! wider than the width is printed whole, in a frame as wide as it needs.
//!
//! **In parts.** The lines are made from one part of the layout at a time
//! ([`layout_in_parts`]), which is then dropped: the layout of a large
//! table takes many times the memory of its document. In colour each part
//! gets its own tokens only. The document is the session's, or parsed for
//! the caller; it is not copied, but for the drawings of a markdown one.
//!
//! **Hyperlinks.** In the coloured rendering a link's runs are
//! hyperlinks (OSC 8) when `caps.osc8` is set. This module only names a
//! candidate URI for each link ([`link_uris`]); whether it may be a
//! hyperlink, its encoding and the escape sequence are `pathlamp-term`'s.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, IsTerminal};
use std::path::Path;

use crate::opening;

use pathlamp_command::Error;
use pathlamp_core::Session;
use pathlamp_layout::{
    Glyphs, Layout, LayoutOptions, Line, Run, TokenSpan, apply_tokens, layout_in_parts,
    render_plain, tokens_in,
};
use pathlamp_model::{Document, DocumentKind, LinkKind};
use pathlamp_platform::tty::{self, OutputSequences};
use pathlamp_term::{Background, Caps, ColorDepth, ColorMode, GlyphSet, hyperlink, sgr};
use pathlamp_theme::Theme;
use pathlamp_tui::with_span_style;
use serde_json::{Value, json};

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

/// What a document is rendered to.
pub struct Rendered {
    pub lines: Vec<String>,
    /// The document is markdown the parser failed on, and the lines are its
    /// text.
    pub parse_failed: bool,
}

/// The plain-text lines of the file or directory at `path`, laid out
/// at `width` columns: a file is parsed as by `doc.parse` (so kind
/// detection is the core's), a directory listed by `dir.open`; then
/// laid out, with the session's `view.join_lines` and the tab width of
/// [`layout_options`], and flattened. The lines carry no colour or
/// escape sequences, have no trailing whitespace and no newline. The
/// errors are `doc.parse`'s: `1001 doc.not_found`, `1003 doc.unreadable`.
///
/// This is the one call behind `pathlamp render`; the virtual client
/// makes the same one.
pub fn render_file(
    session: &mut Session,
    path: &str,
    width: usize,
    glyphs: Glyphs,
) -> Result<Rendered, Error> {
    if path != opening::STDIN && Path::new(path).is_dir() {
        session.dispatch("dir.open", json!({ "path": path }))?;
        return render_current(session, width, glyphs);
    }
    let document = session.parse(path)?;
    let mut options = layout_options(session, document.tab_width)?;
    options.drawings = session.all_drawings(&document, width, options.width, glyphs);
    Ok(Rendered {
        lines: render_plain(&document, width, &options, glyphs),
        parse_failed: document.parse_failed,
    })
}

/// The plain-text lines of the current document, laid out as
/// [`render_file`] lays a document out: the document the session holds,
/// not read again (standard input, once a stream of it is open, cannot
/// be). The error is `doc.no_current`'s.
pub fn render_current(
    session: &mut Session,
    width: usize,
    glyphs: Glyphs,
) -> Result<Rendered, Error> {
    let options = current_options(session, width, glyphs)?;
    let document = current(session)?;
    Ok(Rendered {
        lines: render_plain(&document, width, &options, glyphs),
        parse_failed: document.parse_failed,
    })
}

/// The lines of the file or directory at `path` as [`render_file`]
/// lays them out, in colour: each run in its theme style (with the style
/// coloured input gave its span merged on top, P58), degraded to
/// `caps` and written as SGR by `pathlamp-term`, with the code of fenced
/// blocks highlighted. Trailing whitespace is removed as in the plain
/// lines, so with the escape sequences taken out the lines are the
/// plain ones. The file is opened with `doc.open`, so the errors are
/// its: `1001 doc.not_found`, `1003 doc.unreadable`.
///
/// With `caps.osc8` the runs of a link are hyperlinks, each closed
/// where its run ends, so a link that wraps is one hyperlink per line.
pub fn render_file_styled(
    session: &mut Session,
    path: &str,
    width: usize,
    glyphs: Glyphs,
    caps: &Caps,
) -> Result<Rendered, Error> {
    session.dispatch("doc.open", json!({ "path": path }))?;
    let tokens = highlighted(session)?;
    let options = current_options(session, width, glyphs)?;
    let document = current(session)?;
    let theme = Theme::builtin(match caps.background {
        Background::Dark => "dark",
        Background::Light => "light",
    })
    .expect("`dark` and `light` are built-in themes");
    let uris = if caps.osc8 {
        link_uris(&document)
    } else {
        HashMap::new()
    };
    let mut lines = Vec::new();
    layout_in_parts(&document, width, &options, glyphs, |mut part, bytes| {
        if document.kind == DocumentKind::Source && !tokens.is_empty() {
            code_runs(&mut part);
        }
        apply_tokens(&mut part, tokens_in(&tokens, bytes), options.width);
        let styled = part.lines.iter();
        lines.extend(styled.map(|line| styled_line(line, &theme, &uris, caps)));
    });
    Ok(Rendered {
        lines,
        parse_failed: document.parse_failed,
    })
}

/// `line` in the styles of `theme` as text for a terminal of `caps`, its
/// links to the `uris` of their ids.
fn styled_line(line: &Line, theme: &Theme, uris: &HashMap<&str, String>, caps: &Caps) -> String {
    let runs: Vec<_> = trimmed(line)
        .into_iter()
        .map(|(text, run)| {
            let link = run.link.as_deref();
            let uri = link.and_then(|id| uris.get(id)).map(String::as_str);
            let mut style = theme.resolve_run(&run.class, link.is_some());
            if let Some(span) = &run.style {
                style = with_span_style(style, span);
            }
            (text, style, uri)
        })
        .collect();
    sgr::line_linked(&runs, caps)
}

/// The token spans of the current document's code and formulas, highlighted now, sorted by
/// their start.
fn highlighted(session: &mut Session) -> Result<Vec<TokenSpan>, Error> {
    let (path, kind) = current(session).map(|document| (document.path.clone(), document.kind))?;
    // A delimited file has no code, and the job would copy the document.
    if kind == DocumentKind::Table {
        return Ok(Vec::new());
    }
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("doc.progressed");
    let job = session.highlight(None, None)?.job;
    session.wait_job(&job, None)?;
    let mut tokens: Vec<TokenSpan> = events
        .try_iter()
        .filter(|event| event.data["progress"]["path"] == path.as_str())
        .flat_map(|event| tokens(&event.data["progress"]["tokens"]))
        .collect();
    tokens.sort_by_key(|token| token.range.start);
    Ok(tokens)
}

/// Makes the text of a highlighted source document's lines code, which
/// is what [`apply_tokens`] puts token classes on: a source file is all
/// code, and the layout gives its lines the class of plain text. A file
/// with nothing highlighted keeps them.
fn code_runs(laid_out: &mut Layout) {
    for run in laid_out.lines.iter_mut().flat_map(|line| &mut line.runs) {
        if run.class == "text" {
            run.class = "code.block".to_owned();
        }
    }
}

/// The token spans of a `doc.progressed` event's `tokens`.
fn tokens(tokens: &Value) -> Vec<TokenSpan> {
    tokens
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|token| {
            let offset = |name: &str| usize::try_from(token[name].as_u64()?).ok();
            Some(TokenSpan {
                range: offset("start")?..offset("end")?,
                class: token["class"].as_str()?.to_owned(),
            })
        })
        .collect()
}

/// The candidate URI of each link of `document`, by the link's id: the
/// target itself when it has a scheme, the `file://` URI of the path it
/// names otherwise, a relative one taken from the document's directory
/// (`hyperlink::candidate`). A footnote's target is an id, not a place,
/// and has none. Only a markdown document's links have one: in the
/// other kinds a target is not written that way (a search hit is
/// `path:line`).
fn link_uris(document: &Document) -> HashMap<&str, String> {
    if document.kind != DocumentKind::Markdown {
        return HashMap::new();
    }
    let directory = std::path::absolute(pathlamp_core::place_of(Path::new(&document.path)))
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let host = hyperlink::hostname();
    document
        .links()
        .filter(|link| {
            matches!(
                link.kind,
                LinkKind::Explicit | LinkKind::Reference | LinkKind::Autolink
            )
        })
        .filter_map(|link| {
            let uri = hyperlink::candidate(&link.target, &directory, host)?;
            Some((link.id.as_str(), uri))
        })
        .collect()
}

/// The runs of `line`, each with its text, without the line's trailing
/// whitespace.
fn trimmed(line: &Line) -> Vec<(&str, &Run)> {
    let mut runs: Vec<_> = line
        .runs
        .iter()
        .map(|run| (run.text.as_str(), run))
        .collect();
    while let Some((text, run)) = runs.pop() {
        let text = text.trim_end();
        if !text.is_empty() {
            runs.push((text, run));
            break;
        }
    }
    runs
}

/// The current document, borrowed from the session but where links that were
/// found are woven into it.
fn current(session: &Session) -> Result<Cow<'_, Document>, Error> {
    session
        .current_document()
        .ok_or_else(|| Error::internal("doc.no_current", "no document is open"))
}

/// The options that the current document is laid out with at `width` with
/// `glyphs`: [`layout_options`], and the drawings of its diagrams, waited
/// for (none while `view.draw` is false).
fn current_options(
    session: &mut Session,
    width: usize,
    glyphs: Glyphs,
) -> Result<LayoutOptions, Error> {
    let document = current(session)?;
    let tab_width = document.tab_width;
    // Drawing needs the session: a document that may have diagrams is
    // copied for as long as it takes.
    let copy = (document.kind == DocumentKind::Markdown).then(|| document.into_owned());
    let mut options = layout_options(session, tab_width)?;
    if let Some(document) = copy {
        options.drawings = session.all_drawings(&document, width, options.width, glyphs);
    }
    Ok(options)
}

/// The layout options the session's configuration asks for, for a document
/// of `tab_width`, which its `.editorconfig` may give it; else it is the
/// option `tabs.width`.
fn layout_options(session: &mut Session, tab_width: Option<u8>) -> Result<LayoutOptions, Error> {
    let join_lines = session
        .dispatch("config.get", json!({ "name": "view.join_lines" }))?
        .as_bool()
        .expect("view.join_lines is a boolean option");
    let tab_width = match tab_width {
        Some(width) => usize::from(width),
        None => session
            .dispatch("config.get", json!({ "name": "tabs.width" }))?
            .as_u64()
            .and_then(|width| usize::try_from(width).ok())
            .expect("tabs.width is an integer option"),
    };
    Ok(LayoutOptions {
        join_lines,
        tab_width,
        ..LayoutOptions::default()
    })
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
    let size = tty::size().ok()?;
    (size.cols > 0).then_some(usize::from(size.cols))
}

/// The depth standard output is coloured at when `color` is asked for
/// and `detected` is what the terminal shows, `None` for plain text; and
/// what lets the terminal be written the escape sequences, to be held
/// until they are. A console that processes none gets plain text,
/// whatever was asked for.
pub fn output_depth(
    color: ColorMode,
    detected: ColorDepth,
) -> (Option<ColorDepth>, Option<OutputSequences>) {
    let depth = color.output_depth(detected, stdout_is_interactive());
    match depth.map(|_| tty::output_sequences()) {
        Some(Ok(sequences)) => (depth, Some(sequences)),
        Some(Err(_)) | None => (None, None),
    }
}

/// Whether standard output can take the full-screen viewer: a terminal
/// that is not `TERM=dumb`.
pub fn stdout_is_interactive() -> bool {
    io::stdout().is_terminal() && std::env::var("TERM").map_or(true, |term| term != "dumb")
}
