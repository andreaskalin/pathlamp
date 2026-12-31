//! `bookmark.*`: named places of a project, kept between sessions. They
//! are separate from `mark.*`: named, unbounded, and written to the
//! state directory (`<state>/bookmarks/<project key>.json`, one name
//! to path map per project, see [`crate::state`]) when the session has
//! one; without one they live for the session. The project is that of
//! the current document, else of the working directory, and a list is
//! read from the state directory the first time its project is used.
//! `bookmark.jump` opens the target as `dir.enter` would, so it is a
//! jump onto the shared history.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_fs::{Kept, NotWritten};
use pathlamp_model::Location;
use pathlamp_platform::paths;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::dir;
use super::doc::{STDIN, long_line_threshold, not_a_file};
use super::fs::{default_root, document_base, resolve_path};
use super::nav::{Readable, START, readable_file};
use super::open::Open;
use crate::state::{self, StateDir};
use crate::stream::leads_to_pipe;

const KIND: &str = "bookmarks";

/// The bookmarks of one project: name to absolute path.
type Named = BTreeMap<String, String>;

/// The bookmarks of the projects used in this session, by project key.
#[derive(Default)]
struct Bookmarks {
    lists: HashMap<String, Named>,
}

#[derive(Deserialize, JsonSchema)]
struct SetParams {
    /// The name; a bookmark of the same name is replaced.
    name: String,
    /// The directory or file to bookmark. Omitted: the current
    /// directory, or the directory of the current file.
    #[serde(default)]
    path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct NameParams {
    name: String,
}

/// One bookmark, as `bookmark.list` lists it.
#[derive(Serialize, JsonSchema)]
struct Listed {
    name: String,
    path: String,
    /// The path does not exist now.
    stale: bool,
}

#[derive(Serialize, JsonSchema)]
struct List {
    bookmarks: Vec<Listed>,
}

fn state_dir(context: &mut Context<'_, Open>) -> Option<PathBuf> {
    context
        .other_state::<StateDir>()
        .and_then(|state| state.0.clone())
}

/// The bookmarks of the current project.
struct Current {
    named: Named,
    /// The key of the project.
    key: String,
    /// Its file cannot be read: why a command that would write it fails.
    refusal: Option<Error>,
}

/// The bookmarks of the current project, read from the state directory
/// the first time. What could not be read or parsed is not held on to:
/// the reader may mend the file while the session runs.
fn current(context: &mut Context<'_, Open>) -> Current {
    let root = default_root(context.state_mut());
    let key = pathlamp_fs::project_key(&root);
    let dir = state_dir(context);
    let lists = &mut context
        .other_state::<Bookmarks>()
        .expect("the bookmarks slot is inserted at registration")
        .lists;
    let mut refusal = None;
    let named = match lists.get(&key) {
        Some(named) => named.clone(),
        None => match dir.map(|dir| state::read::<Named>(&dir, KIND, &key)) {
            None | Some(Kept::Missing) => Named::new(),
            Some(Kept::Read(named)) => {
                lists.insert(key.clone(), named.clone());
                named
            }
            Some(Kept::Damaged(_)) => Named::new(),
            Some(Kept::Unreadable(error)) => {
                let dir = state_dir(context).unwrap_or_default();
                refusal = Some(unreadable(&state::file(&dir, KIND, &key), &error));
                Named::new()
            }
        },
    };
    Current {
        named,
        key,
        refusal,
    }
}

/// Holds `named` as the bookmarks of the project `key` and writes them if
/// there is a state directory. Over a file that cannot be read nothing is
/// written or held, and that is the command's failure; any other is not:
/// the list stays in memory.
fn save(context: &mut Context<'_, Open>, key: String, named: Named) -> Result<(), Error> {
    if let Some(dir) = state_dir(context)
        && let Err(NotWritten::Unreadable { file, error }) = state::write(&dir, KIND, &key, &named)
    {
        return Err(unreadable(&file, &error));
    }
    if let Some(bookmarks) = context.other_state::<Bookmarks>() {
        bookmarks.lists.insert(key, named);
    }
    Ok(())
}

fn unreadable(file: &Path, error: &std::io::Error) -> Error {
    let path = file.to_string_lossy();
    Error::not_permitted(
        "fs.unreadable",
        format!("`{path}` cannot be read and is not written over: {error}"),
    )
    .with_data("path", path.as_ref().into())
}

fn invalid_name(name: &str) -> Error {
    Error::invalid_params(
        "bookmark.invalid_name",
        format!("{name:?} is not a bookmark name: use a non-empty name with no control characters"),
    )
}

fn not_set(name: &str) -> Error {
    Error::not_found("bookmark.not_set", format!("bookmark `{name}` is not set"))
}

fn target_missing(path: &str) -> Error {
    Error::not_found(
        "bookmark.target_missing",
        format!("`{path}` does not exist"),
    )
    .with_data("path", path.into())
}

/// The absolute, canonical path to bookmark, or an error.
fn target(open: &Open, path: Option<&str>) -> Result<String, Error> {
    let typed = match path {
        Some(path) => resolve_path(open, path),
        None => document_base(open)
            .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?,
    };
    // A later session has no way to open this one's input again.
    if typed == Path::new(STDIN) || leads_to_pipe(&typed) {
        return Err(not_a_file(&typed.to_string_lossy()));
    }
    paths::canonicalize(&typed)
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|_| target_missing(&typed.to_string_lossy()))
}

fn set(context: &mut Context<'_, Open>, p: SetParams) -> Result<Empty, Error> {
    if p.name.is_empty() || p.name.chars().any(char::is_control) {
        return Err(invalid_name(&p.name));
    }
    let path = target(context.state_mut(), p.path.as_deref())?;
    let mut current = current(context);
    current.named.insert(p.name, path);
    save(context, current.key, current.named)?;
    Ok(Empty {})
}

fn listing(context: &mut Context<'_, Open>, _: NoParams) -> Result<List, Error> {
    let bookmarks = current(context)
        .named
        .iter()
        .map(|(name, path)| Listed {
            name: name.clone(),
            path: path.clone(),
            stale: !Path::new(path).exists(),
        })
        .collect();
    Ok(List { bookmarks })
}

fn delete(context: &mut Context<'_, Open>, p: NameParams) -> Result<Empty, Error> {
    let mut current = current(context);
    if current.named.remove(&p.name).is_none() {
        return Err(current.refusal.unwrap_or_else(|| not_set(&p.name)));
    }
    save(context, current.key, current.named)?;
    Ok(Empty {})
}

fn jump(context: &mut Context<'_, Open>, p: NameParams) -> Result<Location, Error> {
    let threshold = long_line_threshold(context);
    let path = current(context)
        .named
        .get(&p.name)
        .cloned()
        .ok_or_else(|| not_set(&p.name))?;
    let open = context.state_mut();
    let file = Path::new(&path);
    if file.is_dir() {
        return dir::go(open, &path, None);
    }
    if !file.exists() {
        return Err(target_missing(&path));
    }
    match readable_file(open, threshold, file, &path)? {
        Readable::Image { width, height } => {
            let mut error = Error::not_permitted("fs.image", format!("`{path}` is an image"))
                .with_data("path", path.as_str().into());
            if let (Some(width), Some(height)) = (width, height) {
                error = error
                    .with_data("width", width.into())
                    .with_data("height", height.into());
            }
            Err(error)
        }
        Readable::Document(document) => Ok(open.jump(document, START).clone()),
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Bookmarks::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "bookmark.set",
            Layer::Session,
            Stability::Unstable,
            "Bookmarks a directory or file of the current project under \
             `name`, replacing a bookmark of that name. `path` is resolved \
             as `nav.goto` resolves a typed path and stored absolute; \
             omitted, it is the current directory, or the directory of the \
             current file (with no document open: error 1001, \
             `nav.no_document`). A path that does not exist: error 1001, \
             `bookmark.target_missing`, and nothing is stored. `-`, \
             standard input, and a pipe cannot be opened by a later session: error \
             1003, `doc.not_a_file` (the file of that name is `./-`). A `name` \
             that is empty or has a control character: error -32602, \
             `bookmark.invalid_name`. The project is that of the current \
             document, else of the working directory. Bookmarks are \
             written to the user's state directory, so a later session on \
             the project has them. A file of them there that cannot be \
             read is not written over, here or by `bookmark.delete`: error \
             1003, `fs.unreadable`. Returns an empty object.",
        ),
        set,
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "bookmark.list",
            Layer::Session,
            Stability::Unstable,
            "Lists the bookmarks of the current project, sorted by name, \
             as `bookmarks`: each its `name`, its absolute `path`, and \
             `stale`, true when the path does not exist now. A stale \
             bookmark is kept until it is deleted.",
        ),
        listing,
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "bookmark.delete",
            Layer::Session,
            Stability::Unstable,
            "Removes the bookmark `name`. A name that is not set: error \
             1001, `bookmark.not_set`. Returns an empty object.",
        ),
        delete,
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "bookmark.jump",
            Layer::Session,
            Stability::Unstable,
            "Opens the bookmark `name`: a directory as a directory \
             document (as `dir.open` does), a file as `dir.enter` opens \
             it, as a jump recorded in the history. Returns the location. \
             A name that is not set: error 1001, `bookmark.not_set`; a \
             path that no longer exists: error 1001, \
             `bookmark.target_missing`. After a jump into another \
             project the bookmarks listed are that project's.",
        ),
        jump,
    )
}
