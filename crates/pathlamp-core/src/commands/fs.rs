//! `fs.*`: queries on the filesystem. Only `fs.root` reads session state
//! (the current document).

use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_fs::{Ask, ListOptions, Resolved, target_of};
use pathlamp_model::{Document, Link};
use pathlamp_platform::paths;
use pathlamp_platform::sight::Sight;
use pathlamp_text::sanitise_line;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::open::{Open, Origin, Written};
use crate::jobs::{Handle, Jobs, Worker};
use crate::stream::{STDIN, names_stdin, place_of};

/// The environment variable that names the project root when the
/// document is in no git work tree.
const ROOT_VARIABLE: &str = "PATHLAMP_ROOT";

#[derive(Deserialize, JsonSchema)]
struct ResolveParams {
    /// A link target as written in the document, such as
    /// `architecture.md`, `file.md#usage`, `file.md#L10` or
    /// `file.rs:12:5`. Percent-escapes are decoded, after that suffix
    /// is split off: `%23` is a `#` of the file's name.
    target: String,
    /// The file the target was written in.
    from: String,
}

/// A line and column, 1-based.
#[derive(Serialize, JsonSchema)]
struct LinePos {
    line: usize,
    col: usize,
}

#[derive(Serialize, JsonSchema)]
struct ResolveResult {
    /// The target as resolved, not canonicalised.
    path: String,
    exists: bool,
    /// A heading slug, when the target had `#<slug>`. Whether such a
    /// heading exists is not checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor: Option<String>,
    /// The line, when the target had `#L<n>`, `:<line>` or
    /// `:<line>:<col>`. Never set together with `anchor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pos: Option<LinePos>,
    /// The path is not inside the project root.
    outside_root: bool,
}

/// The project root of the document at `path`, as `fs.resolve` defines it.
pub(super) fn project_root(path: &Path) -> std::path::PathBuf {
    project_root_in(&Sight::default(), path)
}

/// [`project_root`], looked for in `sight`.
pub(super) fn project_root_in(sight: &Sight, path: &Path) -> PathBuf {
    pathlamp_fs::project_root_in(sight, &place_of(path), &fallback_root())
}

/// The project root of the current document, else of the working
/// directory, canonical where it exists.
pub(super) fn default_root(open: &Open) -> PathBuf {
    match open.current() {
        Some(document) => canonical_root_in(open.sight(), Path::new(&document.path)),
        None => canonical_root(&std::env::current_dir().unwrap_or_default()),
    }
}

/// The project root of the file or directory at `path`, canonical where
/// it exists.
pub(super) fn canonical_root(path: &Path) -> PathBuf {
    canonical_root_in(&Sight::default(), path)
}

fn canonical_root_in(sight: &Sight, path: &Path) -> PathBuf {
    let root = project_root_in(sight, path);
    paths::canonicalize(&root).unwrap_or(root)
}

pub(crate) fn fallback_root() -> std::path::PathBuf {
    std::env::var_os(ROOT_VARIABLE)
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default()
}

/// Resolves `target` written in `from` against the project root as
/// `fs.resolve` does: `PATHLAMP_ROOT`, else the working directory, is
/// the root when `from` is in no git work tree. It is looked at in
/// `sight`, and on another server only when the reader asks.
pub(super) fn resolve_target(sight: &Sight, ask: Ask, target: &str, from: &Path) -> Resolved {
    // A place in the document itself has the document's path.
    let place = match target.starts_with('#') {
        true => from.to_owned(),
        false => place_of(from),
    };
    pathlamp_fs::resolve_in(sight, ask, target, &place, &fallback_root())
}

/// The target of `link` in `document` as [`resolve_target`] reads one. A
/// directory listing links to its entries' absolute paths as they are.
pub(super) fn target_in<'a>(document: &Document, link: &'a Link) -> Cow<'a, str> {
    let listed = document.kind == pathlamp_model::DocumentKind::Directory
        && Path::new(&link.target).is_absolute();
    match listed {
        true => Cow::Owned(target_of(&link.target, None)),
        false => Cow::Borrowed(&link.target),
    }
}

/// [`resolve_target`] of a target from where it is `written`: only the
/// text asks for it, unless the reader named it.
pub(super) fn resolve_written(sight: &Sight, target: &str, written: Written<'_>) -> Resolved {
    let from = Path::new(&written.document.path);
    match written.origin {
        Some(Origin::Reader) => resolve_target(sight, Ask::Reader, target, from),
        Some(Origin::Project(project)) => {
            pathlamp_fs::resolve_for(sight, Ask::Text, target, from, project, &fallback_root())
        }
        None => resolve_target(sight, Ask::Text, target, from),
    }
}

/// The file that exists under `arg`, a name the reader gave, and the
/// `:LINE[:COL]` written after it, empty where the whole of `arg` is the
/// file. The shortest suffix is tried first: `app:8080:3` is line 3 of a
/// file `app:8080`. `None` when no file is named so.
pub fn named_file(arg: &str) -> Option<(&str, &str)> {
    if Path::new(arg).exists() {
        return Some((arg, ""));
    }
    let (path, position) = pathlamp_nav::split_position(arg);
    position
        .rmatch_indices(':')
        .map(|(at, _)| arg.split_at(path.len() + at))
        .find(|(file, _)| Path::new(file).exists())
}

/// The user's home directory, from the process environment (`HOME`;
/// on Windows the profile); `None` when it has none.
pub(crate) fn home_dir() -> Option<PathBuf> {
    std::env::home_dir().filter(|h| !h.as_os_str().is_empty())
}

/// The directory that relative paths typed at a prompt are taken in:
/// the directory of the current file, or, for a directory document, the
/// directory itself. `None` when no file is open (nothing, or standard
/// input, or the pipe of a `<(command)`).
pub(crate) fn document_base(open: &Open) -> Option<PathBuf> {
    let document = open.current()?;
    let path = PathBuf::from(&document.path);
    if document.path == STDIN || place_of(&path) != path {
        return None;
    }
    if document.kind == pathlamp_model::DocumentKind::Directory {
        Some(path)
    } else {
        path.parent().map(Path::to_path_buf)
    }
}

/// The path a user typed at a prompt or in a command's `path`, as it is
/// resolved for opening: `~` and `~/…` under the home directory; an
/// absolute path as it is; a relative one beside the current document,
/// then under its project root, then under the working directory, the
/// first that exists. When none exists the result is the path beside the
/// document, so that an error names a sensible path. With no document
/// open the order is the root (`PATHLAMP_ROOT`, else the working
/// directory), then the working directory, and a path that exists
/// nowhere stays as typed, in the form of [`paths::typed`]. Standard input,
/// by any of its names, is `-`.
///
/// Public to the crate so that every command that takes a typed path
/// (`nav.goto`, bookmarks) resolves it the same way.
pub(crate) fn resolve_path(open: &Open, typed: &str) -> PathBuf {
    if names_stdin(typed) {
        return PathBuf::from(STDIN);
    }
    if typed == "~" || typed.starts_with("~/") {
        return match home_dir() {
            Some(home) => paths::join(&home, typed.trim_start_matches('~').trim_start_matches('/')),
            None => PathBuf::from(typed),
        };
    }
    let path = Path::new(typed);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let here = paths::typed(&std::env::current_dir().unwrap_or_default(), typed);
    let base = document_base(open);
    let beside = base.as_deref().map(|dir| paths::join(dir, typed));
    let root = match &base {
        Some(dir) => project_root(dir),
        None => fallback_root(),
    };
    let candidates = beside
        .iter()
        .cloned()
        .chain([paths::join(&root, typed), here.clone()]);
    for candidate in candidates {
        if candidate.exists() {
            return candidate;
        }
    }
    beside.unwrap_or(here)
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "fs.resolve",
            Layer::Primitive,
            Stability::Unstable,
            "Resolves a link `target` written in the file `from` to a path. \
             A relative target is tried against the directory of `from` \
             first, then against the project root: the nearest ancestor of \
             `from` containing `.git`, else `PATHLAMP_ROOT`, else the \
             directory pathlamp was started in. A `#L<n>`, `:<line>` or \
             `:<line>:<col>` suffix gives `pos`; another `#<slug>` suffix \
             gives `anchor`. `outside_root` is true when the path, with \
             symbolic links followed, is outside the project root; the \
             target is still resolved. A target that matches nothing is \
             not an error: `exists` is false.",
        ),
        |open: &mut Open, p: ResolveParams| {
            let resolved = resolve_target(open.sight(), Ask::Reader, &p.target, Path::new(&p.from));
            Ok::<ResolveResult, Error>(ResolveResult {
                path: resolved.path.to_string_lossy().into_owned(),
                exists: resolved.exists,
                anchor: resolved.anchor,
                pos: resolved.pos.map(|p| LinePos {
                    line: p.line,
                    col: p.col,
                }),
                outside_root: resolved.outside_root,
            })
        },
    )?;
    register_root(registry)?;
    register_listing(registry)?;
    register_classify(registry)
}

#[derive(Deserialize, JsonSchema)]
struct RootParams {
    /// The file or directory whose project root is wanted. Omitted: the
    /// current document, else the working directory.
    path: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct RootResult {
    /// The project root, absolute and canonical where it exists.
    root: String,
}

fn register_root(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "fs.root",
            Layer::Primitive,
            Stability::Unstable,
            "The project root of `path`: the nearest ancestor containing \
             `.git`, else `PATHLAMP_ROOT`, else the directory pathlamp was \
             started in, as `search.tree` and `sym.index` find it. Without \
             `path`, that of the current document, else of the working \
             directory. Returns `root`, absolute and canonical where it \
             exists.",
        ),
        |context: &mut Context<'_, Open>, p: RootParams| {
            let root = match p.path {
                Some(path) => canonical_root(Path::new(&path)),
                None => default_root(context.state_mut()),
            };
            Ok::<RootResult, Error>(RootResult {
                root: root.to_string_lossy().into_owned(),
            })
        },
    )
}

/// The key `fs.list` sorts by after directories.
#[derive(Deserialize, JsonSchema, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
enum Sort {
    #[default]
    Name,
    Size,
    Mtime,
    Kind,
}

#[derive(Deserialize, JsonSchema)]
struct ListParams {
    /// The directory to list.
    path: String,
    /// Include dotfiles.
    #[serde(default)]
    hidden: bool,
    /// Leave out what `.gitignore` rules match. The command is a job then.
    #[serde(default)]
    ignore: bool,
    /// The sort key after directories; natural, case-insensitive name
    /// order by default and as the tie-break.
    #[serde(default)]
    sort: Sort,
}

#[derive(Deserialize, JsonSchema)]
struct StatParams {
    /// The path to describe.
    path: String,
}

/// A file, directory, symbolic link or something else.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

#[derive(Serialize, JsonSchema)]
struct EntryError {
    /// 1001 for a missing target, 1003 otherwise.
    code: i32,
    message: String,
}

#[derive(Serialize, JsonSchema)]
struct Entry {
    name: String,
    path: String,
    kind: Kind,
    /// Bytes; absent for directories and failed entries.
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
    /// Seconds since the Unix epoch; absent for directories and failed
    /// entries.
    #[serde(skip_serializing_if = "Option::is_none")]
    mtime: Option<i64>,
    /// Set when the entry's metadata could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<EntryError>,
}

impl From<pathlamp_fs::Entry> for Entry {
    fn from(e: pathlamp_fs::Entry) -> Self {
        Entry {
            name: e.name,
            path: e.path.to_string_lossy().into_owned(),
            kind: match e.kind {
                pathlamp_fs::Kind::File => Kind::File,
                pathlamp_fs::Kind::Dir => Kind::Dir,
                pathlamp_fs::Kind::Symlink => Kind::Symlink,
                pathlamp_fs::Kind::Other => Kind::Other,
            },
            size: e.size,
            mtime: e.mtime,
            error: e.error.map(|e| EntryError {
                code: e.code,
                message: sanitise_line(&e.message),
            }),
        }
    }
}

#[derive(Serialize, JsonSchema)]
struct ListResult {
    entries: Vec<Entry>,
}

fn io_error(path: &str, e: &io::Error) -> Error {
    let message = format!("cannot list `{path}`: {e}");
    let error = if e.kind() == io::ErrorKind::NotFound {
        Error::not_found("fs.not_found", message)
    } else {
        Error::not_permitted("fs.unreadable", message)
    };
    error.with_data("path", path.into())
}

/// What `fs.list` gives: at once without the ignore rules, and as a job
/// with them, since the ignore files of a project may cost much to read
/// and to match.
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
enum Listed {
    Now(ListResult),
    Job(Handle),
}

/// A hook the worker calls at each entry; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// The lists by the ignore rules.
#[derive(Default)]
struct Lists {
    hold: Option<Hold>,
}

fn entries_of(entries: Vec<pathlamp_fs::Entry>) -> ListResult {
    ListResult {
        entries: entries.into_iter().map(Entry::from).collect(),
    }
}

/// The job that lists `path`, which has been looked at.
fn list_by_the_rules(
    worker: &Worker,
    sight: &Sight,
    path: &str,
    options: ListOptions,
    hold: Option<&Hold>,
) -> Result<Value, Error> {
    let keep_going = || {
        if let Some(hold) = hold {
            hold();
        }
        !worker.is_cancelled()
    };
    let entries = pathlamp_fs::list_while(sight, Path::new(path), options, keep_going)
        .map_err(|e| io_error(path, &e))?;
    Ok(serde_json::to_value(entries_of(entries)).expect("a result serialises"))
}

/// See [`crate::Session::hold_list`].
pub(crate) fn hold_list(registry: &mut Registry, hook: impl Fn() + Send + Sync + 'static) {
    registry
        .state_mut::<Lists>()
        .expect("the lists slot is inserted at registration")
        .hold = Some(Arc::new(hook));
}

fn register_listing(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Lists::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "fs.list",
            Layer::Primitive,
            Stability::Unstable,
            "Lists the directory `path`: directories first, then natural \
             case-insensitive name order (`file2` before `file10`), or by \
             `sort` (`name`, `size`, `mtime`, `kind`) after directories. \
             Dotfiles are left out unless `hidden`; `.gitignore` rules are \
             applied only with `ignore`. An entry whose metadata cannot be \
             read, such as a broken symbolic link, is listed with `error` \
             set. A `path` that does not exist is error 1001, one that \
             cannot be read is error 1003, with `ignore` too. With `ignore` \
             it is a job, for any directory, since the ignore files of the \
             directory and of all above it are read: the answer is the \
             job's handle, and the job's result is `entries`.",
        ),
        |context: &mut Context<'_, Lists>, p: ListParams| {
            let options = ListOptions {
                hidden: p.hidden,
                ignore: p.ignore,
                sort: match p.sort {
                    Sort::Name => pathlamp_fs::SortKey::Name,
                    Sort::Size => pathlamp_fs::SortKey::Size,
                    Sort::Mtime => pathlamp_fs::SortKey::Mtime,
                    Sort::Kind => pathlamp_fs::SortKey::Kind,
                },
            };
            let sight = context.other_state::<Open>().map(|o| o.sight().clone());
            let sight = sight.unwrap_or_default();
            if !p.ignore {
                let entries = pathlamp_fs::list_in(&sight, Path::new(&p.path), options)
                    .map_err(|e| io_error(&p.path, &e))?;
                return Ok(Listed::Now(entries_of(entries)));
            }
            // An error of the path is the command's own.
            let dir = paths::literal(Path::new(&p.path));
            std::fs::read_dir(dir).map_err(|e| io_error(&p.path, &e))?;
            let hold = context.state_mut().hold.clone();
            let jobs = context
                .other_state::<Jobs>()
                .expect("the jobs slot is inserted at registration");
            Ok(Listed::Job(jobs.spawn(
                "fs.list",
                Box::new(move |worker: &Worker| {
                    list_by_the_rules(worker, &sight, &p.path, options, hold.as_ref())
                }),
            )))
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "fs.stat",
            Layer::Primitive,
            Stability::Unstable,
            "Describes the single path `path` as one `fs.list` entry. A \
             symbolic link is not followed for `kind`. A path that does \
             not exist is error 1001; a path whose metadata cannot be \
             read is error 1003.",
        ),
        |open: &mut Open, p: StatParams| {
            let entry = pathlamp_fs::stat_in(open.sight(), Path::new(&p.path));
            // Only a path that is not there at all fails; a broken link is
            // an entry with `error`, as in a listing.
            if let Some(err) = &entry.error
                && entry.kind == pathlamp_fs::Kind::Other
            {
                let message = format!("cannot stat `{}`: {}", p.path, err.message);
                let error = if err.code == 1001 {
                    Error::not_found("fs.not_found", message)
                } else {
                    Error::not_permitted("fs.unreadable", message)
                };
                return Err(error.with_data("path", p.path.clone().into()));
            }
            Ok(Entry::from(entry))
        },
    )
}

#[derive(Deserialize, JsonSchema)]
struct ClassifyParams {
    /// The file to classify.
    path: String,
}

/// The document kind a file opens as, or `binary`.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum DocumentKind {
    Markdown,
    Source,
    Table,
    Text,
    Binary,
}

#[derive(Serialize, JsonSchema)]
struct ClassifyResult {
    /// False only for `binary`.
    text: bool,
    document_kind: DocumentKind,
}

fn register_classify(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "fs.classify",
            Layer::Primitive,
            Stability::Unstable,
            "Says whether the file `path` is text or binary and which \
             document kind it would open as: `markdown`, `source`, `table`, \
             `text`, or `binary` (a refusal, not a document kind). A known \
             extension decides without the file being read; for any other \
             extension a NUL byte in the first block of the file makes it \
             `binary`, and an empty file is `text`. `source` is reported \
             for recognised source extensions and `table` for `.csv` and \
             `.tsv`. A `path` \
             that has to be read and does not exist is error 1001, one \
             that cannot be read is error 1003; so is one that leads to a \
             named pipe, a socket or a device, whatever its extension: the \
             message says which, and it is not opened.",
        ),
        |p: ClassifyParams| {
            let class = pathlamp_fs::classify(Path::new(&p.path)).map_err(|e| {
                let message = format!("cannot classify `{}`: {e}", p.path);
                let error = if e.kind() == io::ErrorKind::NotFound {
                    Error::not_found("fs.not_found", message)
                } else {
                    Error::not_permitted("fs.unreadable", message)
                };
                error.with_data("path", p.path.clone().into())
            })?;
            Ok::<ClassifyResult, Error>(ClassifyResult {
                text: class.is_text(),
                document_kind: match class {
                    pathlamp_fs::Class::Markdown => DocumentKind::Markdown,
                    pathlamp_fs::Class::Source => DocumentKind::Source,
                    pathlamp_fs::Class::Table => DocumentKind::Table,
                    pathlamp_fs::Class::Text => DocumentKind::Text,
                    pathlamp_fs::Class::Binary => DocumentKind::Binary,
                },
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use pathlamp_text::TextStore;

    use super::*;

    fn open_with(path: &str) -> Open {
        let mut open = Open::default();
        open.open(pathlamp_model::Document::from_text(
            path,
            TextStore::from_bytes(b"x\n"),
        ));
        open
    }

    /// `Path` equality ignores a trailing `.`, so the text is compared.
    fn text(anchor: Option<PathBuf>) -> Option<String> {
        anchor.map(|path| path.to_string_lossy().into_owned())
    }

    #[test]
    fn the_base_of_a_file_is_its_directory_and_of_a_directory_itself() {
        assert_eq!(text(document_base(&Open::default())), None);
        assert_eq!(text(document_base(&open_with("-"))), None);
        assert_eq!(
            text(document_base(&open_with("/p/a.txt"))).as_deref(),
            Some("/p")
        );
        let mut directory = Open::default();
        directory.open(pathlamp_nav::tree_document("/p/dir", &[]));
        assert_eq!(text(document_base(&directory)).as_deref(), Some("/p/dir"));
    }

    #[test]
    fn a_tilde_alone_or_with_a_path_is_under_the_home_directory() {
        let Some(home) = std::env::home_dir().filter(|h| !h.as_os_str().is_empty()) else {
            return;
        };
        let home_found = home_dir().expect("the process has a home directory");
        assert!(home_found.is_absolute(), "{home_found:?}");
        let open = Open::default();
        assert_eq!(resolve_path(&open, "~"), home_found);
        assert_eq!(resolve_path(&open, "~/x/y"), home_found.join("x/y"));
        assert_eq!(home_found, home);
    }
}
