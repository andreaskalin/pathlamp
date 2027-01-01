//! `dir.*`: directories as documents. A directory document is built from
//! `fs.list` (see `pathlamp_nav::directory_document`) and held by the
//! session like any other; `dir.sort` and `dir.toggle_hidden` change how
//! the open one is listed.

use std::io;
use std::path::Path;
use std::sync::Arc;

use pathlamp_command::{
    Bus, CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_fs::{EntryError, ListOptions, SortKey};
use pathlamp_model::{Document, DocumentKind, Location};
use pathlamp_nav::TreeNode;
use pathlamp_platform::fs::special_at;
use pathlamp_platform::paths;
use pathlamp_platform::sight::Sight;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::doc::long_line_threshold;
use super::nav::{Readable, START, readable_file};
use super::open::{DirView, Filter, FilterMode, Open};

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// The directory to open.
    path: String,
}

#[derive(Serialize, JsonSchema)]
struct OpenResult {
    /// The directory document: one `line` block per entry, each with its
    /// `entry` and a link to the entry over its name.
    document: Arc<Document>,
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

#[derive(Deserialize, JsonSchema)]
struct TreeParams {
    /// The entry: absolute, or relative to the open directory. Omitted:
    /// the entry under the cursor.
    #[serde(default)]
    path: Option<String>,
}

/// How `dir.filter` matches.
#[derive(Deserialize, JsonSchema, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Substring,
    Fuzzy,
}

#[derive(Deserialize, JsonSchema)]
struct FilterParams {
    /// What an entry name must contain, ignoring case, or in `fuzzy`
    /// mode the characters it must hold in order. Empty or omitted:
    /// clear the filter.
    #[serde(default)]
    text: String,
    /// `substring` (default), or `fuzzy`: the characters of `text` in
    /// order, smart case.
    #[serde(default)]
    mode: Mode,
}

/// Which way `dir.find` steps.
#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Way {
    Next,
    Prev,
}

#[derive(Deserialize, JsonSchema)]
struct FindParams {
    /// What an entry name must contain, ignoring case.
    text: String,
    /// `next` or `prev`.
    direction: Way,
}

#[derive(Deserialize, JsonSchema)]
struct SiblingParams {
    /// `next` or `prev`.
    direction: Way,
}

fn key(by: By) -> SortKey {
    match by {
        By::Name => SortKey::Name,
        By::Size => SortKey::Size,
        By::Mtime => SortKey::Mtime,
        By::Kind => SortKey::Kind,
    }
}

/// Error 1003 for `dir.enter` on an image entry: reported, not opened.
fn image_refusal(path: &str, width: Option<u32>, height: Option<u32>) -> Error {
    let mut error = Error::not_permitted("fs.image", format!("`{path}` is an image"))
        .with_data("path", path.into());
    if let (Some(width), Some(height)) = (width, height) {
        error = error
            .with_data("width", width.into())
            .with_data("height", height.into());
    }
    error
}

pub(super) fn list_error(path: &str, e: &io::Error) -> Error {
    let message = format!("cannot list `{path}`: {e}");
    let error = if e.kind() == io::ErrorKind::NotFound {
        Error::not_found("dir.not_found", message)
    } else {
        Error::not_permitted("dir.unreadable", message)
    };
    error.with_data("path", path.into())
}

fn list_sorted(sight: &Sight, path: &Path, view: &DirView) -> io::Result<Vec<pathlamp_fs::Entry>> {
    let mut entries = pathlamp_fs::list_in(
        sight,
        path,
        ListOptions {
            hidden: view.hidden,
            ignore: false,
            sort: SortKey::Name,
        },
    )?;
    pathlamp_nav::sort_entries(&mut entries, view.sort, view.reverse);
    Ok(entries)
}

fn entry_error(e: &io::Error) -> EntryError {
    let code = if e.kind() == io::ErrorKind::NotFound {
        1001
    } else {
        1003
    };
    EntryError {
        code,
        message: e.to_string(),
    }
}

/// The nodes for `entries`, with the expanded directories listed (lazily:
/// only those in `view.expanded`). A directory that cannot be listed is
/// marked with the error and dropped from the expanded set.
fn grow(sight: &Sight, entries: Vec<pathlamp_fs::Entry>, view: &mut DirView) -> Vec<TreeNode> {
    entries
        .into_iter()
        .map(|entry| {
            let mut node = TreeNode::new(entry);
            if node.entry.is_dir_like && view.expanded.contains(&*node.entry.path.to_string_lossy())
            {
                match list_sorted(sight, &node.entry.path, view) {
                    Ok(children) => {
                        node.children = grow(sight, children, view);
                        node.expanded = true;
                    }
                    Err(e) => {
                        node.entry.error = Some(entry_error(&e));
                        view.expanded.remove(&*node.entry.path.to_string_lossy());
                    }
                }
            }
            node
        })
        .collect()
}

/// Lists `path` as `view` says, in `view`'s order, its expanded
/// directories listed too.
fn build(sight: &Sight, path: &str, view: &mut DirView) -> Result<Document, Error> {
    let entries = list_sorted(sight, Path::new(path), view).map_err(|e| list_error(path, &e))?;
    view.nodes = grow(sight, entries, view);
    Ok(pathlamp_nav::tree_document(path, &view.visible()))
}

/// The current document's path, view state and document, when it is a
/// directory; else `1001 dir.no_directory`.
fn current_directory(open: &Open) -> Result<(&Arc<Document>, &DirView), Error> {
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
    let document = build(open.sight(), &path, &mut view)?;
    let line = open.location().map_or(1, |l| l.pos.line);
    let (old, _) = current_directory(open)?;
    let line = pathlamp_nav::cursor_after_relist(old, &document, line);
    open.replace_directory(document, view, line);
    Ok(Empty {})
}

/// Opens the directory `path` as a jump, its cursor on the entry `left`
/// names when it is listed, else the entry remembered for `path`, else the first, and returns the new location. Its
/// listing keeps the hidden and sort state of an open document of it.
pub(super) fn go(open: &mut Open, path: &str, left: Option<&str>) -> Result<Location, Error> {
    let mut view = open
        .directory_view(path)
        .map_or(DirView::default(), DirView::fresh);
    view.filter = None;
    let document = build(open.sight(), path, &mut view)?;
    let line = left
        .into_iter()
        .chain(open.cursor_memory().recall(path))
        .find_map(|name| pathlamp_nav::entry_line(&view.nodes, name))
        .unwrap_or(1);
    open.jump_directory(document, view, line);
    Ok(open.location().expect("a jump sets the location").clone())
}

/// Opens the directory `path` as the current document, as `dir.open`
/// does, and publishes `doc.opened`.
pub(super) fn open_path(open: &mut Open, bus: &Bus, path: &str) -> Result<Arc<Document>, Error> {
    let resolved = paths::canonicalize(path)
        .map_err(|e| list_error(path, &e))?
        .to_string_lossy()
        .into_owned();
    let mut view = DirView::default();
    let document = build(open.sight(), &resolved, &mut view)?;
    let opened = Arc::clone(open.open_directory(document, view));
    open.take_entered();
    bus.publish("doc.opened", json!({"path": opened.path}));
    Ok(opened)
}

/// The closed directory `path` listed again, as `dir.open` lists it, to
/// go to its entry in the history.
pub(super) fn reopen(open: &mut Open, path: &str) -> Result<Document, Error> {
    let mut view = DirView::default();
    let document = build(open.sight(), path, &mut view)?;
    open.relist_closed(&document.path, view);
    Ok(document)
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
             a directory's with a trailing `/`. Each block carries `entry`: \
             its `role` (`directory`, `symlink` or `file`), `depth`, and \
             `expanded`, `hidden` (a dotfile) and `error` (the message) \
             when they apply. Each line's name (with a directory's `/`) is \
             a link to the entry's path, which `nav.follow` opens; the \
             indent and an error are plain text. A snapshot: \
             opening a directory that is open already lists it afresh. \
             Opening another document than the current one is a jump, as \
             with `doc.open`; opening the current one adds no history \
             entry. A `path` \
             that does not exist is error 1001, one that cannot be listed \
             1003. Publishes `doc.opened` with the path. Returns the \
             `document`.",
        ),
        move |open: &mut Open, p: OpenParams| {
            let document = open_path(open, &bus, &p.path)?;
            Ok::<OpenResult, Error>(OpenResult { document })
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
                sort: key(p.by),
                reverse: p.reverse,
                ..view.fresh()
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
                ..view.fresh()
            };
            relist(open, view)
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "dir.enter",
            Layer::Session,
            Stability::Unstable,
            "Opens the directory entry under the cursor (the entry on the \
             current location's line) as the current document, and records \
             the entry against the directory left, for `dir.up`. A jump: it \
             is pushed onto the history like `nav.goto`. A directory entry \
             opens as a directory, the cursor going to the entry remembered \
             for it, else the first. A file entry opens the file as \
             `nav.follow` does, at its start; a binary file is refused, \
             error 1003 `fs.binary_file`, and an image is not opened, \
             error 1003 with `data.kind` `fs.image` and the `path`, and \
             `width` and `height` in pixels when its header gives them; \
             nothing changes then. A named pipe, a socket or a device \
             is not opened: error 1003 `doc.unreadable`, saying which. \
             The current document is not a \
             directory, or the cursor is on no entry: error 1001. Returns \
             the new `location`.",
        ),
        |context: &mut Context<'_, Open>, _: NoParams| {
            let threshold = long_line_threshold(context);
            let open = context.state_mut();
            let (document, view) = current_directory(open)?;
            let directory = document.path.clone();
            let line = open.location().map_or(1, |l| l.pos.line);
            let visible = view.visible();
            let entry = line
                .checked_sub(1)
                .and_then(|i| pathlamp_nav::rows(&visible).get(i).map(|r| r.1))
                .ok_or_else(|| Error::not_found("dir.no_entry", "the cursor is not on an entry"))?;
            let name = entry.name.clone();
            let target = paths::canonicalize(&entry.path)
                .map_err(|e| list_error(&entry.path.to_string_lossy(), &e))?
                .to_string_lossy()
                .into_owned();
            // The entry of a link that leads away does not say what is there;
            // the reader has asked for it now.
            let location = if entry.is_dir_like || Path::new(&target).is_dir() {
                go(open, &target, None)?
            } else {
                match readable_file(open, threshold, Path::new(&target), &target)? {
                    Readable::Image { width, height } => {
                        return Err(image_refusal(&target, width, height));
                    }
                    Readable::Document(file) => open.jump(file, START).clone(),
                }
            };
            open.cursor_memory_mut().remember(&directory, &name);
            Ok::<GoResult, Error>(GoResult { location })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.up",
            Layer::Session,
            Stability::Unstable,
            "Opens the parent of the current document, a directory or a \
             file, as the current document, a jump pushed onto the history. \
             The cursor goes to the directory or file just left; when that \
             is not listed (hidden, hidden off), the entry `dir.enter` last \
             left the parent through, else the first entry. At the \
             filesystem root: error 1002, `data.kind` `dir.at_root`. With no \
             document open: error 1001. Returns the new `location`.",
        ),
        |open: &mut Open, _: NoParams| {
            let document = open
                .current()
                .ok_or_else(|| Error::not_found("dir.no_directory", "no document is open"))?;
            let parent = parent_directory(&document.path).ok_or_else(|| {
                Error::nothing_to_do("dir.at_root", "the directory is the filesystem root")
            })?;
            let left = std::path::Path::new(&document.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            let location = go(open, &parent, left.as_deref())?;
            Ok::<GoResult, Error>(GoResult { location })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.expand",
            Layer::Session,
            Stability::Unstable,
            "Expands the directory entry at `path` (absolute, or relative to \
             the open directory; default: the entry under the cursor) in \
             place in the open directory document: its listing, in the \
             document's sort and hidden state, is fetched now and only for \
             this directory, and inserted as nested `line` blocks in the \
             entry's block `children`, with the text extended by their \
             names, indented two spaces per level; the entry's `expanded` \
             is true and theirs have `depth` one more. The cursor stays on the \
             same entry. Expanded directories stay expanded when the \
             document is listed afresh by `dir.sort` or `dir.toggle_hidden`. \
             An entry that cannot be listed (removed since the document \
             was opened) is marked with its error in the text, not failed \
             on. Already expanded: nothing changes. The current document \
             is not a directory, or `path` is no visible directory entry: \
             error 1001.",
        ),
        |open: &mut Open, p: TreeParams| resize(open, p.path.as_deref(), true),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.collapse",
            Layer::Session,
            Stability::Unstable,
            "Collapses the expanded directory entry at `path` (default: the \
             entry under the cursor) back to a single line, removing its \
             nested blocks. Directories expanded inside it are restored \
             when it is expanded again. A cursor inside the collapsed \
             entry moves to the entry. Not expanded: nothing changes. The \
             current document is not a directory, or `path` is no visible \
             directory entry: error 1001.",
        ),
        |open: &mut Open, p: TreeParams| resize(open, p.path.as_deref(), false),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.filter",
            Layer::Session,
            Stability::Unstable,
            "Narrows the open directory document to the entries whose name \
             contains `text` (case-insensitive substring), and keeps it \
             narrowed: the document's blocks and text are the visible \
             entries, the listing underneath is unchanged. In an expanded \
             tree an entry stays when it matches or when an entry below it \
             does, so a match inside an expanded directory keeps its \
             parents for context; the filter applies to everything \
             expanded. Calling it again replaces the filter. The cursor \
             stays on its entry when still visible, else on the nearest \
             line. An empty or omitted `text` clears the filter and puts the \
             cursor back on the entry it was on before filtering began, or \
             the nearest line when that is gone. Navigating to another \
             directory with `dir.enter` or `dir.up` lists it unfiltered. \
             `mode` `fuzzy` keeps the entries whose name holds the \
             characters of `text` in order (smart case: insensitive unless \
             `text` has an upper-case letter), in listing order and with \
             the parents of a match kept, as substring does; it carries no \
             match positions. The current document is not a directory: \
             error 1001.",
        ),
        |open: &mut Open, p: FilterParams| filter(open, &p.text, p.mode),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "dir.sibling",
            Layer::Session,
            Stability::Unstable,
            "Opens the next (`direction` `next`) or previous (`prev`) file \
             in the directory of the current document, without a directory \
             document having to be open. The order is that of the parent's \
             open directory document (its sort and hidden state) when it is \
             open, else the default listing: directories first, by name. \
             Directories, images, binary files, named pipes, sockets and \
             devices are stepped over, the last three unopened; there \
             is no wrap-around: past the last file, or before the first, \
             error 1002, `data.kind` `dir.no_sibling`. A jump: the file left \
             is pushed onto the history like `nav.goto`; the neighbour \
             opens as `nav.follow` opens a file, at its start. The current \
             document is not a file on disk (a directory, results, help, \
             stdin or pipe document): error 1003, `dir.not_a_file`. No document: \
             error 1001, `nav.no_document`; the current file no longer \
             listed: error 1001, `dir.no_entry`. Returns the new \
             `location`.",
        ),
        |context: &mut Context<'_, Open>, p: SiblingParams| {
            let threshold = long_line_threshold(context);
            let open = context.state_mut();
            let location = sibling(open, threshold, p.direction)?;
            Ok::<GoResult, Error>(GoResult { location })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "dir.find",
            Layer::Session,
            Stability::Unstable,
            "Moves the cursor to the next (`direction` `next`) or previous \
             (`prev`) visible entry whose name contains `text` \
             (case-insensitive substring), wrapping around from the last \
             match to the first, or the first to the last. Unlike \
             `dir.filter` it leaves the listing alone; with a filter active \
             only the filtered entries are considered, and entries inside \
             expanded directories count. Not a jump: no history entry. \
             Empty `text`: error -32602. No match: error 1002, `data.kind` \
             `dir.no_match`. The current document is not a directory: \
             error 1001. Returns the new `location`.",
        ),
        |open: &mut Open, p: FindParams| {
            if p.text.is_empty() {
                return Err(Error::invalid_params(
                    "dir.empty_text",
                    "`text` must not be empty",
                ));
            }
            let (document, view) = current_directory(open)?;
            let path = document.path.clone();
            let visible = view.visible();
            let names: Vec<&str> = pathlamp_nav::rows(&visible)
                .iter()
                .map(|r| r.1.name.as_str())
                .collect();
            let from = open.location().map_or(0, |l| l.pos.line.saturating_sub(1));
            let direction = match p.direction {
                Way::Next => pathlamp_nav::Direction::Next,
                Way::Prev => pathlamp_nav::Direction::Prev,
            };
            let hit = pathlamp_nav::find(&names, from, &p.text, direction).ok_or_else(|| {
                Error::nothing_to_do("dir.no_match", "no visible entry matches")
                    .with_data("text", p.text.clone().into())
            })?;
            let document = open.get(&path).expect("the directory is open");
            let location = Location::new(path, pathlamp_nav::line_start(document, hit + 1));
            open.move_cursor(location.clone());
            Ok::<GoResult, Error>(GoResult { location })
        },
    )
}

/// `dir.filter`: applies, replaces or (empty `text`) clears the filter of
/// the open directory document, without listing it afresh.
fn filter(open: &mut Open, text: &str, mode: Mode) -> Result<Empty, Error> {
    let mode = match mode {
        Mode::Substring => FilterMode::Substring,
        Mode::Fuzzy => FilterMode::Fuzzy,
    };
    let (document, view) = current_directory(open)?;
    let directory = document.path.clone();
    let line = open.location().map_or(1, |l| l.pos.line);
    let before_rows = pathlamp_nav::rows(&view.nodes);
    let visible = view.visible();
    let cursor_path = line.checked_sub(1).and_then(|i| {
        pathlamp_nav::rows(&visible)
            .get(i)
            .map(|r| r.1.path.clone())
    });
    let mut view = DirView {
        nodes: view.nodes.clone(),
        ..view.fresh()
    };
    let remembered = view.filter.as_ref().map(|f| f.before.clone());
    let line_in = |nodes: &[TreeNode], path: &Path| {
        pathlamp_nav::rows(nodes)
            .iter()
            .position(|(_, e)| e.path == path)
            .map(|i| i + 1)
    };
    let (shown, line) = if text.is_empty() {
        view.filter = None;
        let shown = view.nodes.clone();
        let before = remembered.flatten();
        let line = before
            .as_ref()
            .and_then(|(path, _)| line_in(&shown, path))
            .or(before.map(|(_, l)| l))
            .unwrap_or(line);
        (shown, line.clamp(1, before_rows.len().max(1)))
    } else {
        let before = remembered.unwrap_or_else(|| cursor_path.clone().map(|p| (p, line)));
        view.filter = Some(Filter {
            text: text.to_owned(),
            mode,
            before,
        });
        let shown = view.visible();
        let line = cursor_path
            .as_deref()
            .and_then(|p| line_in(&shown, p))
            .unwrap_or(line);
        let count = pathlamp_nav::rows(&shown).len();
        (shown, line.clamp(1, count.max(1)))
    };
    let document = pathlamp_nav::tree_document(&directory, &shown);
    open.replace_directory(document, view, line);
    Ok(Empty {})
}

/// `dir.expand` (`expand`) and `dir.collapse` of the entry `path` names
/// or, without, the one under the cursor.
fn resize(open: &mut Open, path: Option<&str>, expand: bool) -> Result<Empty, Error> {
    let no_entry = || {
        Error::not_found(
            "dir.no_entry",
            "no visible directory entry there to expand or collapse",
        )
    };
    let (document, view) = current_directory(open)?;
    let line = open.location().map_or(1, |l| l.pos.line);
    let visible = view.visible();
    let rows = pathlamp_nav::rows(&visible);
    let entry = match path {
        Some(p) => {
            let named = paths::join(Path::new(&document.path), p);
            rows.iter().find(|(_, e)| e.path == named)
        }
        None => line.checked_sub(1).and_then(|i| rows.get(i)),
    };
    // Its path as it is listed: `sub/` names `sub` too, but `grow` looks
    // for the text.
    let target = entry
        .filter(|(_, e)| e.is_dir_like)
        .map(|(_, e)| e.path.clone())
        .ok_or_else(no_entry)?;
    let cursor_path = line
        .checked_sub(1)
        .and_then(|i| rows.get(i))
        .map(|r| r.1.path.clone());
    let key = target.to_string_lossy().into_owned();
    let mut view = DirView {
        nodes: view.nodes.clone(),
        ..view.fresh()
    };
    let directory = document.path.clone();
    let mut nodes = std::mem::take(&mut view.nodes);
    let node = pathlamp_nav::find_node_mut(&mut nodes, &target).ok_or_else(no_entry)?;
    if expand {
        // The listing may be older than a link in the entry's place.
        let away = open.sight().leads(&target, Path::new(&directory)).away();
        if let Some(why) = away {
            node.entry.error = Some(EntryError {
                code: 1003,
                message: pathlamp_fs::link_away(&target, why),
            });
        } else if !view.expanded.contains(&key) {
            match list_sorted(open.sight(), &target, &view) {
                Ok(children) => {
                    node.children = grow(open.sight(), children, &mut view);
                    node.expanded = true;
                    view.expanded.insert(key);
                }
                Err(e) => node.entry.error = Some(entry_error(&e)),
            }
        }
    } else {
        node.children.clear();
        node.expanded = false;
        view.expanded.remove(&key);
    }
    view.nodes = nodes;
    let visible = view.visible();
    let document = pathlamp_nav::tree_document(&directory, &visible);
    let line_of = |p: &Path| {
        pathlamp_nav::rows(&visible)
            .iter()
            .position(|(_, e)| e.path == p)
            .map(|i| i + 1)
    };
    let line = cursor_path
        .as_deref()
        .and_then(line_of)
        .or_else(|| line_of(&target))
        .unwrap_or(1);
    open.replace_directory(document, view, line);
    Ok(Empty {})
}

/// The parent directory of `path`, in the form the directory has as a
/// document; `None` at the filesystem root.
fn parent_directory(path: &str) -> Option<String> {
    let parent = pathlamp_nav::parent_directory(path)?;
    Some(paths::plain(parent.into()).to_string_lossy().into_owned())
}

/// Whether `entry` opens as a document: a file that is neither an image
/// nor binary (an unreadable one is tried, and reports itself), and no
/// named pipe, socket or device, which is not opened to find that out.
fn opens(entry: &pathlamp_fs::Entry) -> bool {
    !entry.is_dir_like
        && !pathlamp_fs::is_image(&entry.path)
        && special_at(&entry.path).is_none()
        && pathlamp_fs::classify(&entry.path).is_ok_and(|class| class.is_text())
}

/// The entry after (`Way::Next`) or before (`Way::Prev`) the one named
/// `name` among `entries`, skipping those `opens` rejects. `name` not
/// among them: 1001 `dir.no_entry`; no such neighbour: 1002
/// `dir.no_sibling`.
fn sibling_of<'a>(
    entries: &'a [pathlamp_fs::Entry],
    name: &str,
    way: Way,
    opens: impl Fn(&pathlamp_fs::Entry) -> bool,
) -> Result<&'a pathlamp_fs::Entry, Error> {
    let at = entries
        .iter()
        .position(|e| e.name == name)
        .ok_or_else(|| Error::not_found("dir.no_entry", format!("`{name}` is not listed")))?;
    let found = match way {
        Way::Next => entries[at + 1..].iter().find(|e| opens(e)),
        Way::Prev => entries[..at].iter().rev().find(|e| opens(e)),
    };
    found.ok_or_else(|| Error::nothing_to_do("dir.no_sibling", "no more files in this direction"))
}

/// `dir.sibling`: opens the neighbouring file of the current one as a
/// jump and returns its location.
fn sibling(open: &mut Open, threshold: usize, way: Way) -> Result<Location, Error> {
    let document = open
        .current()
        .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?;
    let not_a_file = || {
        Error::not_permitted("dir.not_a_file", "the current document is not a file")
            .with_data("path", document.path.clone().into())
    };
    if matches!(
        document.kind,
        DocumentKind::Directory
            | DocumentKind::Results
            | DocumentKind::Help
            | DocumentKind::Blame
            | DocumentKind::Diff
    ) || open.is_pipe(&document.path)
    {
        return Err(not_a_file());
    }
    let (Some(parent), Some(name)) = (
        parent_directory(&document.path),
        Path::new(&document.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned()),
    ) else {
        return Err(not_a_file());
    };
    let mut view = open
        .directory_view(&parent)
        .map_or(DirView::default(), DirView::fresh);
    view.hidden |= name.starts_with('.');
    let entries = list_sorted(open.sight(), Path::new(&parent), &view)
        .map_err(|e| list_error(&parent, &e))?;
    // One that leads away is passed over, as nobody chose it.
    let next = sibling_of(&entries, &name, way, |entry| {
        open.sight().entry_leads(&entry.path).away().is_none() && opens(entry)
    })?;
    let target = paths::canonicalize(&next.path)
        .map_err(|e| list_error(&next.path.to_string_lossy(), &e))?
        .to_string_lossy()
        .into_owned();
    match readable_file(open, threshold, Path::new(&target), &target)? {
        Readable::Image { width, height } => Err(image_refusal(&target, width, height)),
        Readable::Document(file) => Ok(open.jump(file, START).clone()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pathlamp_fs::{Entry, Kind};

    use super::*;

    fn entry(name: &str, dir: bool) -> Entry {
        Entry {
            name: name.to_owned(),
            path: PathBuf::from(name),
            kind: if dir { Kind::Dir } else { Kind::File },
            size: None,
            mtime: None,
            error: None,
            is_dir_like: dir,
        }
    }

    fn names() -> Vec<Entry> {
        vec![
            entry("sub", true),
            entry("a.md", false),
            entry("b.png", false),
            entry("c.md", false),
        ]
    }

    fn opens_md(e: &Entry) -> bool {
        e.name.ends_with(".md")
    }

    #[test]
    fn next_skips_what_does_not_open() {
        let entries = names();
        let found = sibling_of(&entries, "a.md", Way::Next, opens_md).unwrap();
        assert_eq!(found.name, "c.md");
    }

    #[test]
    fn prev_skips_directories_and_stops_at_the_first() {
        let entries = names();
        let found = sibling_of(&entries, "c.md", Way::Prev, opens_md).unwrap();
        assert_eq!(found.name, "a.md");
        let err = sibling_of(&entries, "a.md", Way::Prev, opens_md).unwrap_err();
        assert_eq!((err.code(), err.kind()), (1002, "dir.no_sibling"));
    }

    #[test]
    fn an_unlisted_name_is_no_entry() {
        let entries = names();
        let err = sibling_of(&entries, "z.md", Way::Next, opens_md).unwrap_err();
        assert_eq!((err.code(), err.kind()), (1001, "dir.no_entry"));
    }
}
