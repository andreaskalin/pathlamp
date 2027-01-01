//! `search.history` and `search.recall`: the project searches of a
//! project, newest first, and one of them run again. The list, its
//! collapse of a repeat and its cap, and its file, are
//! [`pathlamp_search::history`]; this module holds the lists in memory
//! for the session, reads one from the state directory anew each time,
//! so that what other sessions search is in it, and writes it after
//! every change. An index of `search.recall` is one of the list that
//! `search.history` last gave, until the session searches itself.
//! `search.tree` calls [`record`] when it starts a job.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use pathlamp_command::{
    CommandSpec, Context, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_fs::Kept;
use pathlamp_platform::paths;
use pathlamp_search::history::{self, Entry};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::open::Open;
use super::search_tree;
use crate::config_files::ConfigLoad;
use crate::state::StateDir;

/// The histories of the projects used in this session, by project
/// key.
#[derive(Default)]
struct Histories {
    lists: HashMap<String, Held>,
}

/// The history of one project.
#[derive(Default)]
struct Held {
    entries: Vec<Entry>,
    /// The searches of this session that no write has put in the file
    /// yet, newest first.
    unwritten: Vec<Entry>,
    /// The list as `search.history` last gave it, while this session has
    /// not searched since: what another one does moves none of its numbers.
    given: Option<Vec<Entry>>,
}

/// A query as `search.tree` was given it.
pub(super) struct Query<'a> {
    pub pattern: &'a str,
    pub mode: &'a str,
    pub case: &'a str,
    pub word: bool,
    pub scope: &'a str,
    /// The directory searched, canonical; `None`: the project root.
    pub path: Option<&'a Path>,
    pub types: Option<&'a [String]>,
    pub ignore: bool,
}

fn histories<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Histories {
    context
        .other_state::<Histories>()
        .expect("the histories slot is inserted at registration")
}

fn history_size(context: &mut Context<'_, Open>) -> usize {
    context
        .other_state::<ConfigLoad>()
        .map_or(pathlamp_config::DEFAULT_HISTORY_SIZE as usize, |config| {
            config.history_size()
        })
}

/// The history of `root`, as the state directory has it now, with the
/// searches of this session that are not in it. Where that cannot be
/// read or parsed, the session keeps what it has.
fn list<'a>(context: &'a mut Context<'_, Open>, root: &Path) -> &'a mut Held {
    let size = history_size(context);
    let key = pathlamp_fs::project_key(root);
    let state = state(context).dir;
    let held = histories(context).lists.entry(key.clone()).or_default();
    if let Some(dir) = state {
        let kept = match history::load(&dir, &key) {
            Kept::Missing => Some(Vec::new()),
            Kept::Read(kept) => Some(kept),
            Kept::Damaged(_) | Kept::Unreadable(_) => None,
        };
        if let Some(kept) = kept {
            held.entries = history::merge(kept, &held.unwritten, size);
        }
    }
    held
}

fn state(context: &mut Context<'_, Open>) -> StateDir {
    context
        .other_state::<StateDir>()
        .map(|state| state.clone())
        .unwrap_or_default()
}

/// Records the search `query` that is starting, in the history of the
/// project `root` it searches.
pub(super) fn record(context: &mut Context<'_, Open>, root: &Path, query: &Query<'_>) {
    let size = history_size(context);
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let entry = Entry {
        pattern: query.pattern.to_owned(),
        mode: query.mode.to_owned(),
        case: query.case.to_owned(),
        word: query.word,
        scope: query.scope.to_owned(),
        path: query
            .path
            .filter(|path| *path != root)
            .map(|path| relative(root, path)),
        types: query.types.map(<[String]>::to_vec),
        ignore: query.ignore,
        at,
    };
    let StateDir { dir, patience } = state(context);
    // From the reading to the writing no other session writes.
    let _lock = dir.as_deref().and_then(|dir| history::lock(dir, patience));
    let held = list(context, root);
    held.given = None;
    history::push(&mut held.entries, entry.clone(), size);
    let Some(dir) = dir else {
        return;
    };
    // A failure is not the search's: the list stays in memory.
    match history::save(&dir, &pathlamp_fs::project_key(root), &held.entries) {
        Ok(()) => held.unwritten.clear(),
        Err(not_written) => {
            not_written.tell();
            history::push(&mut held.unwritten, entry, size);
        }
    }
}

/// `path` relative to `root` with `/` between its components; `path`
/// as it is when it lies outside.
fn relative(root: &Path, path: &Path) -> String {
    match paths::below(path, root) {
        Some(under) => under
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        None => path.to_string_lossy().into_owned(),
    }
}

#[derive(Deserialize, JsonSchema)]
struct RecallParams {
    /// The entry to repeat, as `search.history` numbered them: 0 is the
    /// newest.
    index: usize,
}

/// A search of the history.
#[derive(Serialize, JsonSchema)]
struct Listed {
    /// Its place in the list, 0 for the newest.
    index: usize,
    pattern: String,
    mode: String,
    case: String,
    word: bool,
    scope: String,
    /// The directory searched, relative to the project root; absent
    /// when the project root was searched.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    types: Option<Vec<String>>,
    ignore: bool,
    /// When it was started, in seconds since the Unix epoch.
    at: u64,
}

#[derive(Serialize, JsonSchema)]
struct History {
    /// The searches of the project, newest first.
    entries: Vec<Listed>,
}

fn listed(index: usize, entry: Entry) -> Listed {
    Listed {
        index,
        pattern: entry.pattern,
        mode: entry.mode,
        case: entry.case,
        word: entry.word,
        scope: entry.scope,
        path: entry.path,
        types: entry.types,
        ignore: entry.ignore,
        at: entry.at,
    }
}

fn history_of_project(context: &mut Context<'_, Open>, _: NoParams) -> Result<History, Error> {
    let root = search_tree::current_project(context);
    let held = list(context, &root);
    held.given = Some(held.entries.clone());
    let entries = held
        .entries
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, entry)| listed(index, entry))
        .collect();
    Ok(History { entries })
}

fn recall(context: &mut Context<'_, Open>, p: RecallParams) -> Result<Value, Error> {
    let root = search_tree::current_project(context);
    let held = list(context, &root);
    let entries = held.given.as_ref().unwrap_or(&held.entries);
    let Some(entry) = entries.get(p.index).cloned() else {
        return Err(Error::not_found(
            "search.no_history_entry",
            format!(
                "the history has {} searches, none at index {}",
                entries.len(),
                p.index
            ),
        )
        .with_data("index", p.index.into()));
    };
    let mut params = json!({
        "pattern": entry.pattern,
        "mode": entry.mode,
        "case": entry.case,
        "word": entry.word,
        "scope": entry.scope,
    });
    if entry.scope != "visited" {
        let searched = entry
            .path
            .map_or_else(|| root.clone(), |path| paths::join(&root, &path));
        params["path"] = searched.to_string_lossy().into_owned().into();
    }
    if let Some(types) = entry.types {
        params["types"] = types.into();
    }
    if !entry.ignore {
        params["ignore"] = false.into();
    }
    context.dispatch("search.tree", params)
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Histories::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "search.history",
            Layer::Session,
            Stability::Unstable,
            "Lists the project searches (`search.tree`) of the current \
             project, newest first, as `entries`: each its `index`, the \
             `pattern`, `mode`, `case`, `word`, `scope`, the `path` \
             searched when it was not the project root (relative to \
             it), the `types` when given, `ignore`, and \
             `at`, when it was started, in seconds since the Unix epoch. \
             The project is that of the current document, else of the \
             working directory; the history is kept in the user's state \
             directory, so a later session on the project has it. A query \
             that repeats the newest is one entry with the later `at`. \
             The option `search.history_size` (default 200) caps the list. \
             Starts no job.",
        ),
        history_of_project,
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "search.recall",
            Layer::Session,
            Stability::Unstable,
            "Runs the search at `index` of `search.history` again: of the \
             list that this session was last given, whatever other sessions \
             have searched since, or of the list as it is now when it was \
             given none or has searched itself since. It runs with \
             its stored parameters, as `search.tree` would if they were \
             typed again, and returns the job's handle as it does. The \
             search is recorded: it collapses into the newest entry when \
             it is that one, else it becomes the newest. An `index` \
             beyond the list is 1001 `search.no_history_entry`.",
        ),
        recall,
    )
}
