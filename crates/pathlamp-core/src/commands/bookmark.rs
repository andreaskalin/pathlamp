//! `bookmark.*`: named places of a project, kept between sessions. They
//! are separate from `mark.*`: named, unbounded, and written to the
//! state directory (`<state>/bookmarks/<project key>.json`, one name
//! to path map per project, see [`crate::state`]) when the session has
//! one; without one they live for the session. The project is that of
//! the current document, else of the working directory, and every
//! command reads the list anew.
//! `bookmark.jump` opens the target as `dir.enter` would, so it is a
//! jump onto the shared history.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_fs::{Kept, Lock, NotWritten};
use pathlamp_model::Location;
use pathlamp_platform::paths;
use pathlamp_platform::regular::Blocked;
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
    lists: HashMap<String, Held>,
}

/// The bookmarks of one project, as the session holds them.
#[derive(Default)]
struct Held {
    named: Named,
    /// The names set or deleted by this session that no write has put
    /// in the file yet.
    unwritten: BTreeMap<String, Unwritten>,
}

/// A change of one name that could not be written. It is given up when
/// the file shows that the name has changed since; where another session
/// set it and deleted it again, or set it to the path it had, that cannot
/// be seen, and the change is still made.
struct Unwritten {
    /// The path it is set to, or nothing for a deletion.
    path: Option<String>,
    /// What the file held for the name when the first write failed.
    was: Option<String>,
}

/// Sets `name` to `path` in `named`, or deletes it.
fn change(named: &mut Named, name: String, path: Option<String>) {
    match path {
        Some(path) => named.insert(name, path),
        None => named.remove(&name),
    };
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
        .and_then(|state| state.dir.clone())
}

/// The lock to hold from [`current`] to [`save`], so that no other
/// session writes between.
fn lock(context: &mut Context<'_, Open>) -> Option<Lock> {
    let state = context.other_state::<StateDir>()?;
    pathlamp_fs::lock_kept(state.dir.as_deref()?, KIND, state.patience)
}

/// The bookmarks of the current project, as the state directory has them
/// now, so that what another session has written is in them, and the key
/// of the project. Over a file that cannot be parsed the session keeps
/// what it has. A file that cannot be read is an error.
fn current(context: &mut Context<'_, Open>) -> Result<(Named, String), Error> {
    let root = default_root(context.state_mut());
    let key = pathlamp_fs::project_key(&root);
    let dir = state_dir(context);
    let lists = &mut context
        .other_state::<Bookmarks>()
        .expect("the bookmarks slot is inserted at registration")
        .lists;
    let held = lists.entry(key.clone()).or_default();
    if let Some(dir) = dir {
        let kept = match state::read::<Named>(&dir, KIND, &key) {
            Kept::Missing => Some(Named::new()),
            Kept::Read(named) => Some(named),
            Kept::Damaged(_) => None,
            Kept::Unreadable(why) => {
                return Err(unreadable(&state::file(&dir, KIND, &key), why));
            }
        };
        if let Some(mut named) = kept {
            held.unwritten
                .retain(|name, unwritten| named.get(name) == unwritten.was.as_ref());
            for (name, unwritten) in &held.unwritten {
                change(&mut named, name.clone(), unwritten.path.clone());
            }
            held.named = named;
        }
    }
    Ok((held.named.clone(), key))
}

/// Sets the bookmark `name` of the project `key` to `path`, or deletes
/// it, after [`current`] has read the list, and writes the list if there
/// is a state directory. Over a file that cannot be read nothing is
/// written or held, and that is the command's failure; a write that
/// fails otherwise is told of, the list stays in memory, and the change
/// is made again in what the next command reads, unless the name has
/// changed there since ([`Unwritten`]).
fn save(
    context: &mut Context<'_, Open>,
    key: String,
    name: String,
    path: Option<String>,
) -> Result<(), Error> {
    let dir = state_dir(context);
    let held = context
        .other_state::<Bookmarks>()
        .expect("the bookmarks slot is inserted at registration")
        .lists
        .entry(key.clone())
        .or_default();
    let mut named = held.named.clone();
    change(&mut named, name.clone(), path.clone());
    if let Some(dir) = dir {
        match state::write(&dir, KIND, &key, &named) {
            Ok(()) => held.unwritten.clear(),
            Err(NotWritten::Unreadable { file, why }) => return Err(unreadable(&file, why)),
            Err(not_written) => {
                not_written.tell();
                // For a name with no change waiting, the list has what
                // the file held.
                let was = held.named.get(&name).cloned();
                held.unwritten
                    .entry(name)
                    .or_insert(Unwritten { path: None, was })
                    .path = path;
            }
        }
    }
    held.named = named;
    Ok(())
}

fn unreadable(file: &Path, why: Blocked) -> Error {
    let path = file.to_string_lossy();
    Error::not_permitted(
        "fs.unreadable",
        format!("`{path}` is not written over: it {why}"),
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
    let _lock = lock(context);
    let (_, key) = current(context)?;
    save(context, key, p.name, Some(path))?;
    Ok(Empty {})
}

fn listing(context: &mut Context<'_, Open>, _: NoParams) -> Result<List, Error> {
    let bookmarks = current(context)?
        .0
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
    let _lock = lock(context);
    let (named, key) = current(context)?;
    if !named.contains_key(&p.name) {
        return Err(not_set(&p.name));
    }
    save(context, key, p.name, None)?;
    Ok(Empty {})
}

fn jump(context: &mut Context<'_, Open>, p: NameParams) -> Result<Location, Error> {
    let threshold = long_line_threshold(context);
    let path = current(context)?
        .0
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
             read is not written over: error 1003, `fs.unreadable`, here \
             and for the other `bookmark.*` commands. Returns an empty \
             object.",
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
