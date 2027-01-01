//! `nav.visited`: the distinct files visited in the project, newest
//! first. [`Open`] queues the file documents that become current; the
//! session [`record`]s them, stamped with the time, onto the list of
//! the project the file is in, which is read from
//! `<state>/visited/<project key>.json` anew each time and written after
//! each change (see [`crate::state`]), so that what other sessions visit
//! is in it. Without a state directory the lists live for the session. `nav.visited`
//! answers for the project of the current document, else of the working
//! directory.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use pathlamp_command::{
    CommandSpec, Context, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_fs::Kept;
use pathlamp_nav::{Visit, Visited};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::fs::{canonical_root, default_root};
use super::open::Open;
use crate::state::{self, StateDir};

const KIND: &str = "visited";

/// The visited lists of the projects touched in this session, by
/// project key.
#[derive(Default)]
pub(crate) struct Lists {
    lists: HashMap<String, Held>,
}

/// The visited list of one project.
#[derive(Default)]
struct Held {
    visited: Visited,
    /// The visits of this session that no write has put in the file yet.
    unwritten: Visited,
}

/// One entry as kept in the state file.
#[derive(Serialize, Deserialize, JsonSchema)]
struct Entry {
    path: String,
    last_visited_at: u64,
}

#[derive(Serialize, JsonSchema)]
struct Listed {
    /// Most recently visited first, each file once.
    entries: Vec<Entry>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The list of project `key`, as the state directory has it now, with
/// the visits of this session that are not in it. Where that cannot be
/// read or parsed, the session keeps what it has.
fn list<'a>(lists: &'a mut Lists, dir: Option<&Path>, key: &str) -> &'a mut Held {
    let held = lists.lists.entry(key.to_owned()).or_default();
    if let Some(dir) = dir {
        let kept: Option<Vec<Entry>> = match state::read(dir, KIND, key) {
            Kept::Missing => Some(Vec::new()),
            Kept::Read(kept) => Some(kept),
            Kept::Damaged(_) | Kept::Unreadable(_) => None,
        };
        if let Some(kept) = kept {
            held.visited = merged(kept, &held.unwritten);
        }
    }
    held
}

/// The list in the file, `kept`, with the visits of `unwritten` put in
/// at their times.
fn merged(kept: Vec<Entry>, unwritten: &Visited) -> Visited {
    let kept = kept.into_iter().map(|entry| Visit {
        path: entry.path,
        at: entry.last_visited_at,
    });
    if unwritten.entries().is_empty() {
        return Visited::from_entries(kept);
    }
    let mut all: Vec<Visit> = unwritten.entries().iter().cloned().chain(kept).collect();
    // Stable: of two visits in one second the session's own stays first.
    all.sort_by_key(|visit| Reverse(visit.at));
    Visited::from_entries(all)
}

fn entries(list: &Visited) -> Vec<Entry> {
    list.entries()
        .iter()
        .map(|visit| Entry {
            path: visit.path.clone(),
            last_visited_at: visit.at,
        })
        .collect()
}

/// Puts the `paths` visited, oldest first, onto the list of each one's
/// project, and writes each list changed.
fn apply(paths: Vec<String>, lists: &mut Lists, state: &StateDir) {
    if paths.is_empty() {
        return;
    }
    let dir = state.dir.as_deref();
    let at = now();
    let visits: Vec<(String, String)> = paths
        .into_iter()
        .map(|path| {
            let key = pathlamp_fs::project_key(&canonical_root(Path::new(&path)));
            (key, path)
        })
        .collect();
    // From the reading to the writing no other session writes.
    let _lock = dir.and_then(|dir| pathlamp_fs::lock_kept(dir, KIND, state.patience));
    for (key, path) in visits {
        let held = list(lists, dir, &key);
        held.visited.push(&path, at);
        let Some(dir) = dir else {
            continue;
        };
        match state::write(dir, KIND, &key, &entries(&held.visited)) {
            Ok(()) => held.unwritten = Visited::new(),
            Err(not_written) => {
                not_written.tell();
                held.unwritten.push(&path, at);
            }
        }
    }
}

/// Takes what the session's [`Open`] queued and records it. The session
/// calls this after every command.
pub(crate) fn record(registry: &mut Registry) {
    let Some(paths) = registry.state_mut::<Open>().map(Open::take_visits) else {
        return;
    };
    if paths.is_empty() {
        return;
    }
    let state = registry.state::<StateDir>().cloned().unwrap_or_default();
    if let Some(lists) = registry.state_mut::<Lists>() {
        apply(paths, lists, &state);
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Lists::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "nav.visited",
            Layer::Session,
            Stability::Unstable,
            "Lists the distinct files visited in this project, most recently \
             visited first: `entries`, each with its `path` and \
             `last_visited_at` (Unix seconds). A file counts when it becomes \
             the current document by any command; directories, results and \
             moving within a file do not. Kept between sessions per project \
             when there is a state directory; a file deleted since is still \
             listed.",
        ),
        |context: &mut Context<'_, Open>, _: NoParams| {
            let paths = context.state_mut().take_visits();
            let root = default_root(context.state_mut());
            let key = pathlamp_fs::project_key(&root);
            let state = context
                .other_state::<StateDir>()
                .map(|state| state.clone())
                .unwrap_or_default();
            let lists = context
                .other_state::<Lists>()
                .expect("the visited slot is inserted at registration");
            apply(paths, lists, &state);
            Ok::<Listed, Error>(Listed {
                entries: entries(&list(lists, state.dir.as_deref(), &key).visited),
            })
        },
    )
}
