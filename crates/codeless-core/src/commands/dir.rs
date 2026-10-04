//! `dir.*`: directories as documents. A directory document is built from
//! `fs.list` (see `codeless_nav::directory_document`) and held by the
//! session like any other; `dir.sort` and `dir.toggle_hidden` change how
//! the open one is listed.

use std::io;
use std::path::Path;

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_fs::{ListOptions, SortKey};
use codeless_model::{Document, DocumentKind, Location};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::open::{DirView, Open};

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// The directory to open.
    path: String,
}

#[derive(Serialize, JsonSchema)]
struct OpenResult {
    /// The directory document: one `line` block per entry, each with a
    /// link to the entry.
    document: Document,
}

/// The key `dir.sort` sorts by after directories.
#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum By {
    Name,
    Size,
    Mtime,
    Kind,
}

#[derive(Deserialize, JsonSchema)]
struct SortParams {
    /// The key: `name` (natural, case-insensitive), `size`, `mtime` or
    /// `kind`.
    by: By,
    /// Reverse the whole order. Default false.
    #[serde(default)]
    reverse: bool,
}

#[derive(Deserialize, JsonSchema)]
struct HiddenParams {
    /// Show dotfiles. Omitted: flip the current state.
    #[serde(default)]
    enabled: Option<bool>,
}

/// What `dir.enter` and `dir.up` return.
#[derive(Serialize, JsonSchema)]
struct GoResult {
    /// The new current location, in the directory opened.
    location: Location,
}

/// `dir.enter` and `dir.up` take no parameters.
#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// `dir.sort` and `dir.toggle_hidden` return an empty object.
#[derive(Serialize, JsonSchema)]
struct Empty {}

fn key(by: By) -> SortKey {
    match by {
        By::Name => SortKey::Name,
        By::Size => SortKey::Size,
        By::Mtime => SortKey::Mtime,
        By::Kind => SortKey::Kind,
    }
}

fn list_error(path: &str, e: &io::Error) -> Error {
    let message = format!("cannot list `{path}`: {e}");
    let error = if e.kind() == io::ErrorKind::NotFound {
        Error::not_found("dir.not_found", message)
    } else {
        Error::not_permitted("dir.unreadable", message)
    };
    error.with_data("path", path.into())
}

/// Lists `path` as `view` says, in `view`'s order.
fn build(path: &str, view: &mut DirView) -> Result<Document, Error> {
    let mut entries = codeless_fs::list(
        Path::new(path),
        ListOptions {
            hidden: view.hidden,
            ignore: false,
            sort: SortKey::Name,
        },
    )
    .map_err(|e| list_error(path, &e))?;
    codeless_nav::sort_entries(&mut entries, view.sort, view.reverse);
    view.entries = entries;
    Ok(codeless_nav::directory_document(path, &view.entries))
}

/// The current document's path, view state and document, when it is a
/// directory; else `1001 dir.no_directory`.
fn current_directory(open: &Open) -> Result<(&Document, &DirView), Error> {
    open.current()
        .filter(|d| d.kind == DocumentKind::Directory)
        .and_then(|d| Some((d, open.directory_view(&d.path)?)))
        .ok_or_else(|| {
            Error::not_found(
                "dir.no_directory",
                "the current document is not a directory",
            )
        })
}

/// Replaces the current directory document by a new listing as `view`
/// says, keeping the cursor on its entry.
fn relist(open: &mut Open, mut view: DirView) -> Result<Empty, Error> {
    let (old, _) = current_directory(open)?;
    let path = old.path.clone();
    let document = build(&path, &mut view)?;
    let line = open.location().map_or(1, |l| l.pos.line);
    let (old, _) = current_directory(open)?;
    let line = codeless_nav::cursor_after_relist(old, &document, line);
    open.replace_directory(document, view, line);
    Ok(Empty {})
}

/// Opens the directory `path` as a jump, its cursor on the entry `left`
/// names when it is listed, else the entry remembered for `path`, else the first, and returns the new location. Its
/// listing keeps the hidden and sort state of an open document of it.
fn go(open: &mut Open, path: &str, left: Option<&str>) -> Result<Location, Error> {
    let mut view = open
        .directory_view(path)
        .map_or(DirView::default(), DirView::fresh);
    let document = build(path, &mut view)?;
    let line = left
        .into_iter()
        .chain(open.cursor_memory().recall(path))
        .find_map(|name| codeless_nav::entry_line(&view.entries, name))
        .unwrap_or(1);
    open.jump_directory(document, view, line);
    Ok(open.location().expect("a jump sets the location").clone())
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let bus = registry.bus().clone();
    registry.register_with_state(
        CommandSpec::new(
            "dir.open",
            Layer::Session,
            Stability::Unstable,
            "Opens the directory `path` as a document and makes it the \
             current document, moving the current location to its first \
             entry. The document has kind `directory` and one `line` block \
             per entry, in `fs.list` order (directories first, natural \
             order; dotfiles left out), over text with one name per line, \
             a directory's with a trailing `/`. Each line carries a link \
             to the entry's path, which `nav.follow` opens. A snapshot: \
             opening a directory that is open already lists it afresh. \
             Opening is not a jump: it adds no history entry, except that \
             an empty history gets the new location as its first. A `path` \
             that does not exist is error 1001, one that cannot be listed \
             1003. Publishes `doc.opened` with the path. Returns the \
             `document`.",
        ),
        move |open: &mut Open, p: OpenParams| {
            let resolved = std::fs::canonicalize(&p.path)
                .map_err(|e| list_error(&p.path, &e))?
                .to_string_lossy()
                .into_owned();
            let mut view = DirView::default();
            let document = build(&resolved, &mut view)?;
            let opened = open.open_directory(document, view).clone();
            open.seed_history();
            bus.publish("doc.opened", json!({"path": opened.path}));
            Ok::<OpenResult, Error>(OpenResult { document: opened })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.sort",
            Layer::Session,
            Stability::Unstable,
            "Re-sorts the open directory document's entries by `by` (`name`, \
             `size`, `mtime` or `kind`) after directories, ascending, or the \
             whole order reversed with `reverse`. This is the document's \
             own state, replacing the order it was opened with; the cursor \
             stays on its entry. The current document is not a directory: \
             error 1001.",
        ),
        |open: &mut Open, p: SortParams| {
            let (_, view) = current_directory(open)?;
            let view = DirView {
                hidden: view.hidden,
                sort: key(p.by),
                reverse: p.reverse,
                entries: Vec::new(),
            };
            relist(open, view)
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.toggle_hidden",
            Layer::Session,
            Stability::Unstable,
            "Shows (`enabled` true) or hides (false) dotfiles in the open \
             directory document; without `enabled`, flips the current \
             state. The directory is listed afresh, in the document's sort \
             order, and the cursor stays on its entry when it is still \
             listed, else on the nearest line. The current document is not \
             a directory: error 1001.",
        ),
        |open: &mut Open, p: HiddenParams| {
            let (_, view) = current_directory(open)?;
            let view = DirView {
                hidden: p.enabled.unwrap_or(!view.hidden),
                sort: view.sort,
                reverse: view.reverse,
                entries: Vec::new(),
            };
            relist(open, view)
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.enter",
            Layer::Session,
            Stability::Unstable,
            "Opens the directory entry under the cursor (the entry on the \
             current location's line) as the current document, and records \
             the entry against the directory left, for `dir.up`. A jump: it \
             is pushed onto the history like `nav.goto`. The cursor goes to \
             the entry remembered for the directory opened, else the first. \
             The current document is not a directory, or the cursor is on \
             no entry or on a file (which `nav.follow` opens): error 1001. \
             Returns the new `location`.",
        ),
        |open: &mut Open, _: NoParams| {
            let (document, view) = current_directory(open)?;
            let directory = document.path.clone();
            let line = open.location().map_or(1, |l| l.pos.line);
            let entry = line
                .checked_sub(1)
                .and_then(|i| view.entries.get(i))
                .filter(|e| e.is_dir_like)
                .ok_or_else(|| {
                    Error::not_found("dir.no_entry", "the cursor is not on a directory entry")
                })?;
            let name = entry.name.clone();
            let target = std::fs::canonicalize(&entry.path)
                .map_err(|e| list_error(&entry.path.to_string_lossy(), &e))?
                .to_string_lossy()
                .into_owned();
            let location = go(open, &target, None)?;
            open.cursor_memory_mut().remember(&directory, &name);
            Ok::<GoResult, Error>(GoResult { location })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.up",
            Layer::Session,
            Stability::Unstable,
            "Opens the parent of the open directory document as the current \
             document, a jump pushed onto the history. The cursor goes to \
             the directory just left; when that is not listed (hidden, \
             hidden off), the entry `dir.enter` last left the parent \
             through, else the first entry. At the filesystem root: error 1002, \
             `data.kind` `dir.at_root`. The current document is not a \
             directory: error 1001. Returns the new `location`.",
        ),
        |open: &mut Open, _: NoParams| {
            let (document, _) = current_directory(open)?;
            let parent = codeless_nav::parent_directory(&document.path).ok_or_else(|| {
                Error::nothing_to_do("dir.at_root", "the directory is the filesystem root")
            })?;
            let left = std::path::Path::new(&document.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            let location = go(open, &parent, left.as_deref())?;
            Ok::<GoResult, Error>(GoResult { location })
        },
    )
}
