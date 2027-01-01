//! `nav.*`: moving the session's current location, and the history of
//! those moves. The history itself is `pathlamp_nav::HistoryStack`,
//! held in the session's [`Open`] state next to the location it records.

use std::sync::Arc;

use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_fs::Ask;
use pathlamp_model::{Document, DocumentKind, Link, LinkKind, Location};
use pathlamp_platform::fs::special_at;
use pathlamp_platform::paths;
use pathlamp_platform::sight::Sight;
use pathlamp_text::{Pos, PosSpec, TextStore};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc::{
    Loaded, STDIN, as_markdown, current_with_links, load_noted, load_opened, load_typed,
    long_line_threshold, opens_by_name, parse_file, refuse_special, stored_links,
};
use super::fs::{
    named_file, project_root_in, resolve_path, resolve_target, resolve_written, target_in,
};
use super::open::{Open, Resolution, Written};
use super::search::{Entry, flat, results_document};
use crate::reading;
use crate::stream::leads_to_pipe;

#[derive(Deserialize, JsonSchema)]
struct GotoParams {
    /// The file to go to; opened if it is not open. `-` is standard
    /// input.
    path: String,
    /// 1-based line. Omitted, with `offset` omitted too: the start.
    #[serde(default)]
    line: Option<usize>,
    /// 1-based column in Unicode scalar values; needs `line`. Default 1.
    #[serde(default)]
    col: Option<usize>,
    /// Byte offset; must agree with `line` and `col` when both are given.
    #[serde(default)]
    offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct StepParams {
    /// How many entries to move; a negative count goes the other way.
    /// Default 1.
    #[serde(default)]
    count: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
struct UpdateParams {
    /// The cursor's 1-based line.
    #[serde(default)]
    line: Option<usize>,
    /// The cursor's 1-based column; needs `line`. Default 1.
    #[serde(default)]
    col: Option<usize>,
    /// The cursor's byte offset, exact on a wrapped row; must agree with
    /// `line` and `col` when both are given.
    #[serde(default)]
    offset: Option<usize>,
    /// The 1-based source line at the top of the view.
    #[serde(default)]
    top_line: Option<usize>,
    /// The view's horizontal scroll, in columns.
    #[serde(default)]
    hscroll: Option<usize>,
    /// The rows of `top_line` above the screen, 0 when left out; ignored
    /// without `top_line`.
    #[serde(default)]
    top_row: Option<usize>,
    /// The cursor's row on the screen, from 0; ignored without `top_line`.
    #[serde(default)]
    cursor_row: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct JumpParams {
    /// The history entry to move to, from `nav.history`.
    index: usize,
}

/// One history entry, as `nav.history` lists it.
#[derive(Serialize, JsonSchema)]
struct HistoryEntry {
    index: usize,
    location: Location,
}

/// `nav.history` returns the whole stack, oldest first.
#[derive(Serialize, JsonSchema)]
struct HistoryList {
    entries: Vec<HistoryEntry>,
    /// The entry the session is at; 0 when the history is empty.
    index: usize,
}

#[derive(Deserialize, JsonSchema)]
struct FollowParams {
    /// The link to follow, by id (`l1`), from `doc.links` of the current
    /// document.
    link: String,
}

/// What `nav.follow` did, by `kind` (P14).
#[derive(Serialize, JsonSchema)]
struct FollowResult {
    /// `location`: the target was opened; `directory`: the target is a
    /// directory, opened as a directory document; `image`: the target is
    /// an image, reported and not opened; `external`: the target is a URL,
    /// returned and not opened.
    kind: &'static str,
    /// The new current location, for `kind = location` and `directory`.
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<Location>,
    /// The URL, for `kind = external`.
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    /// The image file, for `kind = image`.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// The image's pixel width, for `kind = image`, when its header says.
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    /// The image's pixel height, for `kind = image`, when its header says.
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
}

impl FollowResult {
    fn new(kind: &'static str) -> Self {
        FollowResult {
            kind,
            location: None,
            url: None,
            path: None,
            width: None,
            height: None,
        }
    }
}

/// One step of the path from the project root, as `nav.breadcrumbs`
/// lists it.
#[derive(Serialize, JsonSchema)]
struct PathSegment {
    name: String,
    path: String,
}

/// One enclosing heading, as `nav.breadcrumbs` lists it.
#[derive(Serialize, JsonSchema)]
pub(crate) struct TrailHeading {
    /// 1 to 6.
    level: u8,
    pub(crate) text: String,
    slug: String,
}

#[derive(Serialize, JsonSchema)]
struct Breadcrumbs {
    /// The project root first, the current document or directory last.
    segments: Vec<PathSegment>,
    /// The headings enclosing the cursor, outermost first.
    heading_trail: Vec<TrailHeading>,
}

/// Looks at the paths written in documents and indexes in `sight`, the
/// link resolver included.
pub(crate) fn see_with(registry: &mut Registry, sight: Sight) {
    let open = registry
        .state_mut::<Open>()
        .expect("doc registers the Open slot before nav");
    open.set_sight(sight.clone());
    open.set_link_resolver(Box::new(move |link, written| {
        resolve_link(&sight, link, written)
    }));
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    see_with(registry, Sight::default());
    registry.register_with_context(
        CommandSpec::new(
            "nav.goto",
            Layer::Session,
            Stability::Unstable,
            "Jumps to a position in a file: opens the file if it is not open, \
             makes it the current document at that position, and records the \
             jump in the history. The location left keeps the cursor and view \
             last reported with `nav.update`. A jump made after `nav.back` \
             discards the entries ahead; a jump to the place the history is \
             at (same path and line) adds no entry. When the location left is \
             in another file than the entry the history is at, as after \
             `doc.close`, it is recorded as an entry of its own first. `-` \
             is standard input, opened as `doc.open` opens it: a position \
             beyond what has arrived is error -32602 \
             `nav.invalid_position`. A pipe is opened so too. The path of an open document that is \
             no file (a results list, the help, what a git command made) \
             is that document, as to `doc.open`. A large file is parsed by a \
             job there too, for which a socket's connection waits. Returns \
             the location.",
        ),
        |context: &mut Context<'_, Open>, p: GotoParams| {
            let threshold = long_line_threshold(context);
            let open = context.state_mut();
            let path = if opens_by_name(open, &p.path) {
                p.path
            } else {
                resolve_path(open, &p.path).to_string_lossy().into_owned()
            };
            let Loaded { document, unparsed } = load_opened(open, threshold, &path)?;
            let pos = position(&document.text, p.offset, p.line, p.col)?.unwrap_or(START);
            let location = open.jump(document, pos).clone();
            if unparsed {
                reading::start(context.registry_mut(), &location.path, threshold);
            }
            Ok::<Location, Error>(location)
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "nav.follow",
            Layer::Session,
            Stability::Unstable,
            "Follows the link `link` (an id from `doc.links`) of the current \
             document: resolves its target as `fs.resolve` does, opens the \
             file if it is not open, and jumps there as `nav.goto` does, \
             recording the jump in the history. A `#slug` becomes the \
             heading's position, `#L10` or `:12:5` a line and column; a \
             target in the current document moves within it without \
             reloading. An id not in the current document, a target that \
             does not exist, or a slug with no such heading: error 1001 \
             (`nav.no_anchor` for the slug). A target that is a named pipe, \
             a socket or a device is not opened: error 1003 \
             `doc.unreadable`, saying which, unless the reader typed it, as \
             the files on the command line, or it is open. By what the target is: a \
             directory is opened as a directory document (as `dir.enter` \
             does) and returns `kind` `directory` and the `location`; an \
             image (by extension) is not opened and returns `kind` `image`, \
             its `path`, and `width` and `height` in pixels when its \
             header (PNG, JPEG, GIF or WebP, with the turn of EXIF; no more than 64 kB of it is read) \
             gives them, else omitted; a binary file is refused, error \
             1003 `fs.binary_file`, with `path`, `text` and \
             `document_kind` in the error data; any other file returns \
             `kind` `location` and the `location`. A hit in standard input, \
             a link `-:LINE` of a `results` document, goes to that line of \
             `-` as `nav.goto path=-` does, opening it if it is closed, \
             whatever the working directory holds under that name. An \
             `implicit-path` link whose \
             name matches several files of the project opens the `results` \
             document `results:nav.follow:<name>` of them as a jump (one \
             line per file, each a link to it) and returns `kind` \
             `location`. An `implicit-symbol` link is `sym.definition` of the \
             last segment of its identifier, from the current document: one \
             definition is followed, several open the `results` document \
             `results:sym.definition:<name>` as a jump, and the result is \
             `kind` `location` either way; a definition gone since the link \
             was made is error 1001 `sym.not_found`.",
        ),
        |context: &mut Context<'_, Open>, p: FollowParams| {
            let threshold = long_line_threshold(context);
            let found = stored_links(context);
            let current = as_markdown(&current_with_links(context)?);
            if let Some(name) = symbol_named(&current, &p.link) {
                super::sym::definition_of_name(context, &name)?;
                let location = context.state_mut().location().cloned();
                return Ok(FollowResult {
                    location,
                    ..FollowResult::new("location")
                });
            }
            follow(context.state_mut(), threshold, &p.link, &current, &found)
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "nav.back",
            Layer::Session,
            Stability::Unstable,
            "Goes back `count` entries in the history, restoring the cursor \
             and view recorded there; the location left is recorded first, \
             so `nav.forward` returns to it (not when it is in another file \
             than the entry left, as after `doc.close`: the entry is kept \
             then). In a directory that is filtered, or has a folder \
             collapsed, an entry it does not show now goes to the nearest \
             line it has, and is kept as it was unless the cursor is moved \
             there. Fewer than `count` entries back: \
             nothing moves, error 1002. Returns the location.",
        ),
        |context: &mut Context<'_, Open>, p: StepParams| {
            let threshold = long_line_threshold(context);
            step(
                context.state_mut(),
                threshold,
                p.count.unwrap_or(1).saturating_neg(),
            )
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "nav.forward",
            Layer::Session,
            Stability::Unstable,
            "Goes forward `count` entries in the history, undoing `nav.back`. \
             Fewer than `count` entries ahead: nothing moves, error 1002. \
             Returns the location.",
        ),
        |context: &mut Context<'_, Open>, p: StepParams| {
            let threshold = long_line_threshold(context);
            step(context.state_mut(), threshold, p.count.unwrap_or(1))
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "nav.history",
            Layer::Session,
            Stability::Unstable,
            "Lists the whole history, the oldest entry first, the current \
             entry included: `entries`, each with its `index` and \
             `location`, and `index`, the entry the session is at. The \
             `pos` of that entry is where the cursor is now; all else is as \
             it was recorded when the entry was made or last left. When a \
             file that changed while it was closed is opened again, its \
             entries are kept within its text: a line past the end becomes \
             the last line. An entry in a directory stays as it was \
             recorded, also when a filter or a collapsed folder leaves the \
             listing without that line, the current one until the cursor \
             is moved.",
        ),
        |open: &mut Open, _: NoParams| {
            let history = open.history();
            let entry = |(index, location): (usize, &Location)| HistoryEntry {
                index,
                location: location.clone(),
            };
            let mut entries: Vec<_> = history.entries().iter().enumerate().map(entry).collect();
            let index = history.index().unwrap_or(0);
            if let Some((entry, pos)) = entries.get_mut(index).zip(open.current_entry_pos()) {
                entry.location.pos = pos;
            }
            Ok::<HistoryList, Error>(HistoryList { entries, index })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "nav.jump",
            Layer::Session,
            Stability::Unstable,
            "Moves to the history entry at `index` (see `nav.history`), \
             restoring the cursor and view recorded there. Adds and removes \
             no entry; the location left is recorded first, as by \
             `nav.back`. An `index` \
             outside the history: error 1001, nothing moves. Returns the \
             location.",
        ),
        |context: &mut Context<'_, Open>, p: JumpParams| {
            let threshold = long_line_threshold(context);
            let open = context.state_mut();
            let Some(entry) = open.history().entries().get(p.index) else {
                return Err(Error::not_found(
                    "nav.no_such_index",
                    format!("the history has no entry {}", p.index),
                ));
            };
            let path = entry.path.clone();
            let document = entry_document(open, threshold, &path)?;
            Ok(open
                .jump_to(p.index, document)
                .expect("the entry was there a moment ago")
                .clone())
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "nav.breadcrumbs",
            Layer::Session,
            Stability::Unstable,
            "Where the cursor is, as a path and a heading trail. `segments` \
             runs from the project root (as `fs.resolve` defines it) down to \
             the current document or directory, one per path component, each \
             with its `name` and `path`; a document outside the project \
             root runs from the filesystem root instead. `heading_trail` is \
             the chain of headings enclosing the cursor as last reported \
             with `nav.update`, outermost first, each with `level`, `text` \
             and `slug`; it is empty for a directory, a source document, or \
             a cursor above the first heading. With no document open, error \
             1001.",
        ),
        |context: &mut Context<'_, Open>, _: NoParams| breadcrumbs(context.registry_mut()),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "nav.update",
            Layer::Session,
            Stability::Unstable,
            "The client reports where its cursor and view are in the current \
             document. Stores them in the current location, keeping what is \
             not given; adds no history entry and does not change the \
             generation. `top_row` and `cursor_row` belong to the `top_line` \
             they are given with, and go when another is given without \
             them. With no document open, error 1001.",
        ),
        |open: &mut Open, p: UpdateParams| {
            let document = open
                .current()
                .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?;
            let pos = position(&document.text, p.offset, p.line, p.col)?;
            if p.top_line == Some(0) {
                return Err(Error::invalid_params(
                    "nav.invalid_view",
                    "top_line is 1-based",
                ));
            }
            open.update(pos, p.top_line, p.hscroll);
            if p.top_line.is_some() {
                open.update_rows(p.top_row, p.cursor_row);
            }
            Ok(Empty {})
        },
    )
}

/// The link resolver navigation registers (`doc.links check=true`): a
/// target exists when `fs.resolve` finds it and, for a `#slug`, when
/// the target markdown document has such a heading. External URLs are
/// never looked up, and a footnote's target is an id, not a path. A
/// target on another server than the document is not looked at. A named
/// pipe, a socket or a device cannot be followed, so it does not exist
/// unless the reader named it or the session has its document, and it is
/// not opened.
fn resolve_link(sight: &Sight, link: &Link, written: Written<'_>) -> Resolution {
    let document = written.document;
    // An implicit link was verified when it was made, but for what kind of
    // file a path leads to, and a hit in standard input was found there.
    if matches!(link.kind, LinkKind::Footnote | LinkKind::ImplicitSymbol)
        || pathlamp_nav::is_external_url(&link.target)
        || hit_in_stdin(document, link)
    {
        return Resolution {
            exists: true,
            unchecked: false,
        };
    }
    let implicit = link.kind == LinkKind::ImplicitPath;
    let resolved = resolve_written(sight, &target_in(document, link), written);
    if resolved.unchecked {
        return Resolution {
            exists: implicit,
            unchecked: !implicit,
        };
    }
    let here = in_document(&resolved, &document.path);
    let refused = !here
        && resolved.exists
        && !written.by_reader()
        && special_at(&resolved.path).is_some()
        && !written.holds(&resolved.path.to_string_lossy());
    let exists = !refused
        && (implicit
            || (resolved.exists || here)
                && resolved
                    .anchor
                    .as_ref()
                    .is_none_or(|slug| has_heading(&resolved.path, document, slug)));
    Resolution {
        exists,
        unchecked: false,
    }
}

/// Whether `resolved` is the document at `path` itself: such a target
/// exists whatever the document is, a file or not.
fn in_document(resolved: &pathlamp_fs::Resolved, path: &str) -> bool {
    resolved.path == std::path::Path::new(path)
}

/// Whether the markdown document at `path` has a heading with `slug`.
/// `current` stands for itself, as parsed as markdown; any other target
/// that is not markdown (or cannot be read) has no headings to miss.
fn has_heading(path: &std::path::Path, current: &Document, slug: &str) -> bool {
    let headings_of = |document: &Document| {
        pathlamp_markdown::outline(document)
            .iter()
            .any(|h| h.slug == slug)
    };
    if path == std::path::Path::new(&current.path) {
        return headings_of(current);
    }
    // Only the kind and the headings matter here, so no line is guarded.
    match parse_file(&path.to_string_lossy(), usize::MAX) {
        Ok(target) if target.kind == DocumentKind::Markdown => headings_of(&target),
        _ => true,
    }
}

/// `nav.breadcrumbs`: the path to the current document and the headings
/// enclosing the cursor.
fn breadcrumbs(registry: &Registry) -> Result<Breadcrumbs, Error> {
    let (open, document) = registry
        .state::<Open>()
        .and_then(|open| Some((open, open.current()?)))
        .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?;
    let path = std::path::absolute(&document.path).unwrap_or_else(|_| document.path.clone().into());
    let root = project_root_in(open.sight(), &path);
    // The root in the form the path has: on Windows they may differ.
    let root = paths::below(&path, &root)
        .and_then(|rest| path.ancestors().nth(rest.components().count()))
        .unwrap_or(&root);
    let segments = pathlamp_nav::segments(root, &path)
        .into_iter()
        .map(|s| PathSegment {
            name: s.name,
            path: s.path.to_string_lossy().into_owned(),
        })
        .collect();
    Ok(Breadcrumbs {
        segments,
        heading_trail: heading_trail(registry),
    })
}

/// The headings enclosing the cursor in the current document, outermost
/// first: the part of `nav.breadcrumbs` that changes as the cursor moves
/// in it.
pub(crate) fn heading_trail(registry: &Registry) -> Vec<TrailHeading> {
    let Some(open) = registry.state::<Open>() else {
        return Vec::new();
    };
    // A markdown or help document is held as parsed, so its headings
    // are read from it, not from the text parsed again: that took a
    // long document most of a second at every cursor line.
    let Some(document) = open
        .current()
        .filter(|d| matches!(d.kind, DocumentKind::Markdown | DocumentKind::Help))
    else {
        return Vec::new();
    };
    let headings = reading::headings(registry, &document.path)
        .unwrap_or_else(|| Arc::new(pathlamp_markdown::outline(document)));
    let cursor = open.location().map_or(0, |l| l.pos.offset);
    let mut trail: Vec<&pathlamp_markdown::Heading> = Vec::new();
    for heading in headings.iter().take_while(|h| h.pos.offset <= cursor) {
        while trail.last().is_some_and(|t| t.level >= heading.level) {
            trail.pop();
        }
        trail.push(heading);
    }
    let trail = trail.into_iter().map(|heading| TrailHeading {
        level: heading.level,
        text: heading.text.clone(),
        slug: heading.slug.clone(),
    });
    trail.collect()
}

/// The name to look up when the link `id` of the document `current` is
/// an `implicit-symbol` link: the last segment of its target, which is
/// `sym:` and the identifier as written.
fn symbol_named(current: &Document, id: &str) -> Option<String> {
    current
        .links()
        .find(|l| l.id == id && l.kind == LinkKind::ImplicitSymbol)
        .and_then(|l| l.target.strip_prefix("sym:"))
        .and_then(|text| text.rsplit(['.', ':']).next())
        .map(str::to_owned)
}

/// `nav.follow`: opens the target of the link `id` of `current`, the
/// document with the links `found` woven in.
fn follow(
    open: &mut Open,
    threshold: usize,
    id: &str,
    current: &Document,
    found: &[pathlamp_nav::Found],
) -> Result<FollowResult, Error> {
    let link = current.links().find(|l| l.id == id).ok_or_else(|| {
        Error::not_found(
            "nav.no_link",
            format!("the current document has no link `{id}`"),
        )
    })?;
    if pathlamp_nav::is_external_url(&link.target) {
        return Ok(FollowResult {
            url: Some(link.target.clone()),
            ..FollowResult::new("external")
        });
    }
    if let Some(listed) = several(open, current, link, found) {
        return Ok(listed);
    }
    let resolved = resolve_target(
        open.sight(),
        Ask::Reader,
        &target_in(current, link),
        std::path::Path::new(&current.path),
    );
    let path = resolved.path.to_string_lossy().into_owned();
    let document = if hit_in_stdin(current, link) {
        load_noted(open, threshold, STDIN)?
    } else if in_document(&resolved, &current.path) {
        let current = open.current();
        Arc::clone(current.expect("the link was found in the current document"))
    } else {
        if !resolved.exists {
            // A list's target is encoded, so its path is what is named.
            let named = match current.kind {
                DocumentKind::Results => flat(&path),
                _ => link.target.clone(),
            };
            return Err(Error::not_found(
                "nav.no_target",
                format!("the target `{named}` does not exist"),
            ));
        }
        if resolved.path.is_dir() {
            let directory = paths::canonicalize(&resolved.path)
                .map_or(path, |p| p.to_string_lossy().into_owned());
            return Ok(FollowResult {
                location: Some(super::dir::go(open, &directory, None)?),
                ..FollowResult::new("directory")
            });
        }
        let read = if open.written(current).by_reader() && leads_to_pipe(&resolved.path) {
            load_typed(open, threshold, &path).map(Readable::Document)
        } else {
            readable_file(open, threshold, &resolved.path, &path)
        };
        match read? {
            Readable::Image { width, height } => {
                return Ok(FollowResult {
                    path: Some(path),
                    width,
                    height,
                    ..FollowResult::new("image")
                });
            }
            Readable::Document(document) => document,
        }
    };
    let pos = match (&resolved.anchor, resolved.pos) {
        (Some(slug), _) => {
            let headings = pathlamp_markdown::outline(&pathlamp_markdown::parse(
                &document.path,
                document.text.clone(),
            ));
            let heading = headings.into_iter().find(|h| &h.slug == slug);
            heading.map(|h| h.pos).ok_or_else(|| {
                Error::not_found(
                    "nav.no_anchor",
                    format!("`{}` has no heading `#{slug}`", document.path),
                )
            })?
        }
        (None, Some(p)) => {
            position(&document.text, None, Some(p.line), Some(p.col))?.expect("a line was given")
        }
        (None, None) => START,
    };
    Ok(FollowResult {
        location: Some(open.jump(document, pos).clone()),
        ..FollowResult::new("location")
    })
}

/// Whether `link`, in `current`, is a hit in standard input: `-:LINE`,
/// with or without `:COL`, in a `results` document. Its links are all
/// generated, and name a file, also one called `-`, by its absolute
/// path, so nothing a file holds can be taken for one. In any other
/// document `-` is a file's name, as written.
fn hit_in_stdin(current: &Document, link: &Link) -> bool {
    let (name, position) = pathlamp_nav::split_position(&link.target);
    current.kind == DocumentKind::Results && name == STDIN && !position.is_empty()
}

/// An implicit link whose name matches several files of the project
/// (`basename-resolution`) opens a `results` document of them as a
/// jump, one line per file with a link to it: the path relative to the
/// root, the file's name never trusted. `None` for any other link.
fn several(
    open: &mut Open,
    current: &Document,
    link: &Link,
    found: &[pathlamp_nav::Found],
) -> Option<FollowResult> {
    if link.kind != LinkKind::ImplicitPath {
        return None;
    }
    let candidates = &found
        .iter()
        .find(|f| f.target == link.target && !f.candidates.is_empty())?
        .candidates;
    let (name, position) = pathlamp_nav::split_position(&link.target);
    let root = project_root_in(open.sight(), &std::path::absolute(&current.path).ok()?);
    let entries: Vec<Entry> = candidates
        .iter()
        .map(|relative| {
            let file = paths::join(&root, relative);
            Entry {
                text: relative.clone(),
                target: Some(format!(
                    "{}{position}",
                    pathlamp_nav::encode_path(&file.to_string_lossy())
                )),
            }
        })
        .collect();
    let id = format!("results:nav.follow:{}", flat(name));
    let location = open
        .jump_derived_for(results_document(id, &entries), &root)
        .clone();
    Some(FollowResult {
        location: Some(location),
        ..FollowResult::new("location")
    })
}

/// `typed`, a path as the reader gave it, as a link target: the file of
/// that name, whole or before its `:LINE`. One that is not there keeps
/// the position written after it, and a `#` with no separator after it
/// begins a fragment.
fn list_target(typed: &str) -> String {
    if let Some((file, position)) = named_file(typed) {
        return format!("{}{position}", pathlamp_nav::encode_path(file));
    }
    let (path, position) = pathlamp_nav::split_position(typed);
    let name = path.rfind(std::path::is_separator).map_or(0, |at| at + 1);
    let cut = path[name..].find('#').map_or(path.len(), |at| name + at);
    let (path, fragment) = path.split_at(cut);
    format!("{}{fragment}{position}", pathlamp_nav::encode_path(path))
}

/// Makes the `results` document `id` current as a jump: one line per
/// `(text, target)` entry, each a link to its target, a path as
/// `nav.follow` reads it (`:LINE[:COL]` allowed). For a client that has
/// a list of names the reader gave, the files on the command line, which
/// are looked at as such ([`Origin::Reader`]); not a command.
///
/// [`Origin::Reader`]: super::open::Origin::Reader
pub(crate) fn jump_list(open: &mut Open, id: &str, entries: &[(String, String)]) {
    let entries: Vec<Entry> = entries
        .iter()
        .map(|(text, target)| Entry {
            text: text.clone(),
            target: Some(list_target(target)),
        })
        .collect();
    open.jump_named(results_document(id.to_owned(), &entries));
}

/// What a local file is, for opening it.
pub(super) enum Readable {
    /// An image (by extension), not opened; its size when the header says.
    Image {
        width: Option<u32>,
        height: Option<u32>,
    },
    /// A text file, loaded.
    Document(Arc<Document>),
}

/// The file at `file` (shown as `path`), which nobody typed now, ready to
/// open: a named pipe, a socket and a device are refused without a look
/// into them, unless the session has the document, an image is reported, a binary file refused (error 1003
/// `fs.binary_file`), any other file loaded. Shared by `nav.follow`, the
/// `dir.*` commands and `bookmark.jump`.
pub(super) fn readable_file(
    open: &mut Open,
    threshold: usize,
    file: &std::path::Path,
    path: &str,
) -> Result<Readable, Error> {
    if special_at(file).is_some() && open.held(path).is_some() {
        return load_noted(open, threshold, path).map(Readable::Document);
    }
    refuse_special(file, path)?;
    if pathlamp_fs::is_image(file) {
        let size = pathlamp_fs::image_size_of(file).ok().flatten();
        return Ok(Readable::Image {
            width: size.map(|s| s.0),
            height: size.map(|s| s.1),
        });
    }
    refuse_binary(file, path)?;
    load_noted(open, threshold, path).map(Readable::Document)
}

/// Error 1003 `fs.binary_file` when the file at `path` classifies as
/// binary; its classification, as `fs.classify` reports it, is in `data`.
fn refuse_binary(file: &std::path::Path, path: &str) -> Result<(), Error> {
    match pathlamp_fs::classify(file) {
        Ok(class) if class.is_text() => Ok(()),
        Ok(_) => Err(
            Error::not_permitted("fs.binary_file", format!("`{path}` is a binary file"))
                .with_data("path", path.into())
                .with_data("text", false.into())
                .with_data("document_kind", "binary".into()),
        ),
        // Unreadable: loading the file reports it as the document would.
        Err(_) => Ok(()),
    }
}

/// `nav.back` and `nav.forward`: move `delta` entries (negative: back),
/// reading the document of the entry reached again if it was closed.
fn step(open: &mut Open, threshold: usize, delta: i64) -> Result<Location, Error> {
    let Some(entry) = open.history_entry(delta) else {
        let count = delta.unsigned_abs();
        let direction = if delta < 0 { "back" } else { "forward" };
        let message = if count == 1 {
            format!("nothing to go {direction} to")
        } else {
            format!("the history has fewer than {count} entries {direction}")
        };
        return Err(Error::nothing_to_do("nav.no_history", message));
    };
    let path = entry.path.clone();
    let document = entry_document(open, threshold, &path)?;
    Ok(open
        .step(delta, document)
        .expect("the entry was there a moment ago")
        .clone())
}

/// The document of the history entry at `path`, for going to it: the open
/// one, or the file read, or the directory listed, again.
fn entry_document(open: &mut Open, threshold: usize, path: &str) -> Result<Arc<Document>, Error> {
    if open.get(path).is_none() && std::path::Path::new(path).is_dir() {
        super::dir::reopen(open, path).map(Arc::new)
    } else {
        load_noted(open, threshold, path)
    }
}

/// The start of a document.
pub(super) const START: Pos = Pos {
    offset: 0,
    line: 1,
    col: 1,
};

/// The position the parameters give in `text`, as `PosSpec` resolves
/// it; `None` when none is given. One that does not resolve (out of
/// range, or `offset` and `line` disagreeing) is `-32602`.
pub(super) fn position(
    text: &TextStore,
    offset: Option<usize>,
    line: Option<usize>,
    col: Option<usize>,
) -> Result<Option<Pos>, Error> {
    if offset.is_none() && line.is_none() && col.is_none() {
        return Ok(None);
    }
    text.resolve(&PosSpec { offset, line, col })
        .map(Some)
        .map_err(|e| {
            Error::invalid_params("nav.invalid_position", format!("invalid position: {e}"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A generated document of `kind` whose first line links to `target`
    /// and which has three lines, open and current.
    fn generated(kind: DocumentKind, target: &str) -> Open {
        let path = "generated:test";
        let text = TextStore::from_bytes(b"first\nsecond\nthird");
        let mut blocks = Document::from_text(path, text.clone()).blocks;
        let source = blocks[0].source;
        blocks[0].spans.push(
            pathlamp_model::Span::new(pathlamp_model::SpanKind::Link, source, "first")
                .with_link(Link::new(target, LinkKind::Explicit)),
        );
        let document = Document::new(
            path,
            kind,
            path,
            pathlamp_model::INITIAL_REVISION,
            text,
            blocks,
        );
        let mut open = Open::default();
        open.open(document);
        open
    }

    fn follow_first(open: &mut Open) -> FollowResult {
        let current = as_markdown(open.current().unwrap());
        follow(open, usize::MAX, "l1", &current, &[]).unwrap()
    }

    #[test]
    fn a_hit_in_standard_input_goes_to_the_open_dash_document() {
        let mut open = generated(DocumentKind::Results, "-:2:3");
        open.open(Document::from_text(
            "-",
            TextStore::from_bytes(b"first\nsecond"),
        ));
        let results = open.get("generated:test").expect("still open").clone();
        open.open(results);

        let followed = follow_first(&mut open);

        let location = followed.location.expect("a location");
        assert_eq!(
            (location.path.as_str(), location.pos.line, location.pos.col),
            ("-", 2, 3)
        );
    }

    #[test]
    fn a_line_link_in_a_generated_document_moves_within_it_and_back_returns() {
        for kind in [DocumentKind::Directory, DocumentKind::Results] {
            let mut open = generated(kind, "#L3");
            let followed = follow_first(&mut open);
            let location = followed.location.expect("a location");
            assert_eq!(
                (location.path.as_str(), location.pos.line),
                ("generated:test", 3)
            );
            let left = open
                .history_entry(-1)
                .expect("the place left is in the history");
            assert_eq!((left.path.as_str(), left.pos.line), ("generated:test", 1));
        }
    }

    #[test]
    fn a_link_to_the_current_generated_document_is_not_broken() {
        for kind in [DocumentKind::Directory, DocumentKind::Results] {
            let open = generated(kind, "#L3");
            let document = open.current().unwrap();
            let link = document.links().next().unwrap();
            assert!(resolve_link(open.sight(), link, open.written(document)).exists);
        }
    }
}
